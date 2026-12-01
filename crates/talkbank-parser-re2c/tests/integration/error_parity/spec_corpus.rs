//! Load every authored example through the specification's one owner,
//! [`talkbank_parser_tests::example_claims::every_committed_example`].
//!
//! All rows provide fragments. Only a row claimed invalid can enter the
//! whole-file rejection run; its valid siblings are qualified by complete
//! model and JSON equivalence.

use std::sync::{Arc, OnceLock};
use talkbank_model::LenientChatFile;
use talkbank_model::model::OwnedTranscriptName;
use talkbank_model::{ErrorCode, ErrorCollector};

use super::model::{BackendReport, ParsingFindings, SpecLabel, ValidationFindings};

use crate::fixture_utils::LineEnding;

/// One authored example. The actual tree-sitter outcome issues its obligation.
pub(super) struct SpecCase {
    pub(super) label: SpecLabel,
    pub(super) input: SpecInput,
    disposition: ExpectedDisposition,
}

enum ExpectedDisposition {
    Valid,
    Invalid,
}

/// A row whose authored claim requires an invalidity.
pub(super) struct RejectionCase<'a>(&'a SpecCase);

impl<'a> RejectionCase<'a> {
    pub(super) fn example(self) -> &'a SpecCase {
        self.0
    }
}

/// Carry the transcript name and rule selection alongside the original CHAT
/// bytes.
pub(super) struct SpecInput {
    text: Arc<str>,
    name: OwnedTranscriptName,
    rules: talkbank_spec_vocabulary::rule_profile::RuleProfile,
}

impl SpecInput {
    /// A specification example: its bytes, the transcript name it is
    /// validated as, and the rule profile its page runs under.
    pub(super) const fn from_example(
        text: Arc<str>,
        name: OwnedTranscriptName,
        rules: talkbank_spec_vocabulary::rule_profile::RuleProfile,
    ) -> Self {
        Self { text, name, rules }
    }

    pub(super) fn text(&self) -> &str {
        &self.text
    }

    /// Change only transport newlines, keeping the declared name and policy.
    pub(super) fn with_line_ending(&self, ending: LineEnding) -> Self {
        // An unchanged text shares the original bytes; only a rewritten
        // ending allocates.
        let text = match ending.apply(&self.text) {
            std::borrow::Cow::Borrowed(_) => Arc::clone(&self.text),
            std::borrow::Cow::Owned(rewritten) => rewritten.into(),
        };
        Self {
            text,
            name: self.name.clone(),
            rules: self.rules,
        }
    }

    /// Capture parser findings before entering shared, named model validation.
    pub(super) fn measure_with(
        &self,
        lower: impl FnOnce(&str, &ErrorCollector) -> talkbank_model::ParseOutcome<LenientChatFile>,
    ) -> Result<BackendReport, UnbuiltMeasurement> {
        let parse_sink = ErrorCollector::new();
        let parsed = lower(&self.text, &parse_sink);
        let parsing = ParsingFindings::from_sink(parse_sink);
        let talkbank_model::ParseOutcome::Parsed(mut file) = parsed else {
            return Err(UnbuiltMeasurement { parsing });
        };
        let validation_sink = ErrorCollector::new();
        let name = self.name.borrow();
        file.report(
            talkbank_model::validation::ReportCoverage::new(
                self.rules.selection(),
                talkbank_model::validation::AlignmentValidation::IncludeTierAlignment,
            ),
            &validation_sink,
            name,
        );
        Ok(BackendReport::new(
            parsing,
            ValidationFindings::from_sink(validation_sink),
        ))
    }
}

/// Rejected model construction cannot produce a validation observation.
#[derive(Debug)]
pub(super) struct UnbuiltMeasurement {
    parsing: ParsingFindings,
}

impl std::fmt::Display for UnbuiltMeasurement {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "model construction rejected before validation: {:?}",
            self.parsing
        )
    }
}

/// All examples, including those claimed `nothing` and those of codes the
/// registry calls not implemented.
pub(super) struct SpecCorpus {
    cases: Vec<SpecCase>,
}

impl SpecCorpus {
    pub(super) fn cases(&self) -> &[SpecCase] {
        &self.cases
    }

    pub(super) fn rejection_cases(&self) -> impl Iterator<Item = RejectionCase<'_>> {
        self.cases.iter().filter_map(|case| match case.disposition {
            ExpectedDisposition::Invalid => Some(RejectionCase(case)),
            ExpectedDisposition::Valid => None,
        })
    }
}

/// Share the immutable admitted measurement plan, including its original failure.
pub(super) fn load_spec_corpus() -> Result<&'static SpecCorpus, String> {
    static CORPUS: OnceLock<Result<SpecCorpus, String>> = OnceLock::new();
    CORPUS
        .get_or_init(read_spec_corpus)
        .as_ref()
        .map_err(Clone::clone)
}

/// Every example of the admitted population, each under its transcript name
/// and its page's rule profile, its bytes shared with the parsed
/// specification corpus. The population refuses to be empty, so the plan is
/// never vacuous.
fn read_spec_corpus() -> Result<SpecCorpus, String> {
    let examples = talkbank_parser_tests::example_claims::every_committed_example()
        .map_err(|error| error.to_string())?;
    let corpus = talkbank_parser_tests::chat_corpus::ChatCorpus::specification()
        .map_err(|error| error.to_string())?;
    let cases = examples
        .iter()
        .map(|example| {
            let fixture = corpus
                .fixture(example.example().path())
                .map_err(|error| error.to_string())?;
            Ok(SpecCase {
                label: SpecLabel::Example(example.name().clone()),
                disposition: if example.example().claim().invalidates() {
                    ExpectedDisposition::Invalid
                } else {
                    ExpectedDisposition::Valid
                },
                input: SpecInput::from_example(
                    fixture.shared_source(),
                    example.example().owned_transcript_name(),
                    example.profile(),
                ),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(SpecCorpus { cases })
}

/// Survives: source identity must reach filename-dependent validation.
/// Guards: Declared source identity selects the filename validation rule
/// Kind: contract
/// Not a type: `SpecInput` carries the declared source name beside the bytes, and native parse
///   findings remain associated with the invocation until completion. The external media basename
///   must be compared against the example's own file name and explicit anonymous or
///   matching-name controls.
/// State: the bytes of the committed E531 example `different-media-name.cha`, read once and
///   re-declared under three source names and three line endings; each parse owns its own
///   collector, and no file is written.
/// Concurrency: none
#[test]
fn declared_source_controls_filename_validation() {
    enum FilenameExpectation {
        Matching,
        Mismatching,
    }
    let named = |stem: &str| {
        OwnedTranscriptName::Named(talkbank_model::model::OwnedFileStem::new(stem).unwrap())
    };
    let source: std::sync::Arc<str> =
        talkbank_parser_tests::repo_paths::spec_example("rules/E531/different-media-name.cha")
            .into();
    let canonical = talkbank_parser::TreeSitterParser::new().unwrap();
    for (name, expected) in [
        (
            OwnedTranscriptName::Anonymous,
            FilenameExpectation::Matching,
        ),
        (named("different"), FilenameExpectation::Matching),
        (
            named("different-media-name"),
            FilenameExpectation::Mismatching,
        ),
    ] {
        let example = SpecInput::from_example(
            std::sync::Arc::clone(&source),
            name,
            talkbank_spec_vocabulary::rule_profile::RuleProfile::Default,
        );
        for ending in LineEnding::ALL {
            let input = example.with_line_ending(ending);
            let reports = [
                input.measure_with(|text, errors| {
                    talkbank_model::ParseOutcome::parsed(
                        canonical.parse_chat_file_streaming(text, errors),
                    )
                }),
                input.measure_with(talkbank_parser_re2c::parser::parse_chat_file_to_model),
            ];
            for reported in reports {
                let reported = reported.expect("source context requires an actual model");
                let mismatch = reported.codes().contains(&ErrorCode::MediaFilenameMismatch);
                assert_eq!(
                    mismatch,
                    matches!(expected, FilenameExpectation::Mismatching),
                    "name {:?}, {ending:?}: {reported}",
                    input.name
                );
            }
        }
    }
}
