//! Source-associated results of mandatory native fragment admission.

use proptest::test_runner::TestCaseError;
use talkbank_model::ChatParser;
use talkbank_model::model::{GraTier, MainTier, MorTier, MorWord, Word};
use talkbank_model::{ErrorCollector, ParseOutcome};
use talkbank_parser::TreeSitterParser;

/// The model remains paired with the immutable bytes its parser admitted.
/// Private fields allow construction only through the concrete native entries.
pub(super) struct FragmentObservation<'source, Model> {
    source: &'source str,
    model: Model,
}

impl<Model> FragmentObservation<'_, Model> {
    pub(super) fn source(&self) -> &str {
        self.source
    }
    pub(super) fn model(&self) -> &Model {
        &self.model
    }
}

impl<'source, Model> FragmentObservation<'source, Model> {
    fn admit(
        source: &'source str,
        outcome: ParseOutcome<Model>,
        errors: ErrorCollector,
    ) -> Result<Self, TestCaseError> {
        let findings = errors.into_vec();
        let model = outcome.into_option().ok_or_else(|| {
            TestCaseError::fail(format!(
                "native fragment admission refused {source:?}: {findings:?}"
            ))
        })?;
        if !findings.is_empty() {
            return Err(TestCaseError::fail(format!(
                "native fragment admission reported findings for {source:?}: {findings:?}"
            )));
        }
        Ok(Self { source, model })
    }
}

impl<'source> FragmentObservation<'source, Word> {
    pub(super) fn parse_word(
        parser: &TreeSitterParser,
        source: &'source str,
    ) -> Result<Self, TestCaseError> {
        let model = talkbank_parser_tests::test_error::fragment_result(|errors| {
            parser.parse_word(source, 0, errors)
        })
        .map_err(|error| {
            TestCaseError::fail(format!("native word admission refused {source:?}: {error}"))
        })?;
        Ok(Self { source, model })
    }
}

impl<'source> FragmentObservation<'source, MainTier> {
    pub(super) fn parse_main(
        parser: &TreeSitterParser,
        source: &'source str,
    ) -> Result<Self, TestCaseError> {
        let errors = ErrorCollector::new();
        Self::admit(source, parser.parse_main_tier(source, 0, &errors), errors)
    }
}

impl<'source> FragmentObservation<'source, GraTier> {
    pub(super) fn parse_gra(
        parser: &TreeSitterParser,
        source: &'source str,
    ) -> Result<Self, TestCaseError> {
        let errors = ErrorCollector::new();
        Self::admit(source, parser.parse_gra_tier(source, 0, &errors), errors)
    }
}

impl<'source> FragmentObservation<'source, MorTier> {
    pub(super) fn parse_mor(
        parser: &TreeSitterParser,
        source: &'source str,
    ) -> Result<Self, TestCaseError> {
        let errors = ErrorCollector::new();
        Self::admit(source, parser.parse_mor_tier(source, 0, &errors), errors)
    }
}

impl<'source> FragmentObservation<'source, MorWord> {
    pub(super) fn parse_mor_word(
        parser: &TreeSitterParser,
        source: &'source str,
    ) -> Result<Self, TestCaseError> {
        let errors = ErrorCollector::new();
        Self::admit(source, parser.parse_mor_word(source, 0, &errors), errors)
    }
}
