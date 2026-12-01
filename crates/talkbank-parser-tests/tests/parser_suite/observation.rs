//! Source-owned fragment admission shared by the tree-sitter contracts.

use talkbank_model::{CompletedDiagnostics, ErrorCollector, ParseOutcome};
use talkbank_parser_tests::test_error::TestError;

pub(super) const SAMPLE_WORD_COUNT: usize = 3;
pub(super) const MOR_TIER_INPUT: &str = "pro|I v|want n|cookie-PL .";
pub(super) const UTTERANCE_INPUT: &str =
    "*CHI:\tI want cookie .\n%mor:\tpro|I v|want n|cookie-PL .";

/// Private fields associate the exact operation input with its clean model.
pub(super) struct CleanFragment<'source, T> {
    source: &'source str,
    value: T,
}

impl<'source, T> CleanFragment<'source, T> {
    pub(super) fn observe(
        source: &'source str,
        produce: impl FnOnce(&'source str, &ErrorCollector) -> ParseOutcome<T>,
    ) -> Result<Self, TestError> {
        let errors = ErrorCollector::new();
        let outcome = produce(source, &errors);
        let completed = CompletedDiagnostics::admit(errors.into_vec())
            .map_err(|failure| TestError::Failure(format!("{source:?}: {failure:?}")))?;
        if !completed.diagnostics().is_empty() {
            return Err(TestError::Failure(format!(
                "{source:?}: {:?}",
                completed.diagnostics()
            )));
        }
        let value = outcome
            .into_option()
            .ok_or_else(|| TestError::Failure(format!("fragment refused: {source:?}")))?;
        Ok(Self { source, value })
    }

    pub(super) fn source(&self) -> &'source str {
        self.source
    }

    pub(super) fn value(&self) -> &T {
        &self.value
    }
}

/// An admitted complete golden population cannot be empty at its consumers.
pub(super) struct GoldenInputs {
    values: Vec<&'static str>,
}

impl GoldenInputs {
    pub(super) fn admit(values: Vec<&'static str>) -> Result<Self, TestError> {
        if values.is_empty() {
            return Err(TestError::Failure("golden population is empty".to_owned()));
        }
        Ok(Self { values })
    }

    pub(super) fn entries(&self) -> &[&'static str] {
        &self.values
    }
}

pub(super) fn roundtrip<T>(
    inputs: GoldenInputs,
    parse: impl Fn(&str, &ErrorCollector) -> ParseOutcome<T>,
    render: impl Fn(&T) -> String,
) -> Result<(), TestError> {
    let mut failures = Vec::new();
    for source in inputs.entries() {
        match CleanFragment::observe(source, &parse) {
            Ok(observed) => {
                let rendered = render(observed.value());
                if rendered != observed.source() {
                    failures.push(format!("{source:?} rendered as {rendered:?}"));
                }
            }
            Err(failure) => failures.push(failure.to_string()),
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(TestError::Failure(failures.join("\n")))
    }
}
