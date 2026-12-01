//! MOR mismatch previews keep lexical positions separate from terminators.

use talkbank_model::model::TranscriptName;
use talkbank_model::{ChatParser, ErrorCode, ErrorCollector};
use talkbank_parser_tests::repo_paths::spec_example;

#[derive(Clone, Copy, Debug)]
enum PreviewCase {
    TooFew,
    TooMany,
    MatchedCount,
}

impl PreviewCase {
    fn specimen(self) -> (&'static str, &'static str, Vec<ErrorCode>) {
        match self {
            Self::TooFew => (
                "rules/E716/question-mark-and-mor-item-missing.cha",
                "Alignment (index: main | mor)\n  0: I | pro|I\n  1: want | v|want\n  2: cookie | <none>\nend: ? | .\n",
                vec![
                    ErrorCode::MorTerminatorValueMismatch,
                    ErrorCode::MorCountMismatchTooFew,
                ],
            ),
            Self::TooMany => (
                "rules/E716/question-mark-and-extra-mor-item.cha",
                "Alignment (index: main | mor)\n  0: want | pro|I\n  1: cookie | v|want\n  2: <none> | n|cookie\nend: ? | .\n",
                vec![
                    ErrorCode::MorTerminatorValueMismatch,
                    ErrorCode::MorCountMismatchTooMany,
                ],
            ),
            Self::MatchedCount => (
                "rules/E716/question-mark-and-period.cha",
                "Alignment (index: main | mor)\n  0: huh | co|huh\nend: ? | .\n",
                vec![ErrorCode::MorTerminatorValueMismatch],
            ),
        }
    }
}

/// Guards: MOR preview preserves exact lexical gaps and independent terminator mismatch
/// Kind: policy
/// Not a type: PreviewCase owns the actual authored title complete expected preview and exact
///   diagnostic-code sequence. Existing parse-validation admission retains complete model outcomes
///   and diagnostics; raw caller values cannot mint a successful validation record.  Three named
///   authored E716 cases require exact diagnostic order and exact preview bytes through both real
///   parser backends. Domain-indexed alignments cannot determine the external question-mark/period
///   spelling or human-readable missing-cell formatting.
/// State: [spec-registry-inputs]
/// Concurrency: [spec-registry-inputs-isolation]
#[test]
fn mor_previews_separate_lexical_mismatches_from_terminators() {
    let tree = talkbank_parser::TreeSitterParser::new().expect("parser");
    let native = talkbank_parser_re2c::Re2cParser::new();
    for case in [
        PreviewCase::TooFew,
        PreviewCase::TooMany,
        PreviewCase::MatchedCount,
    ] {
        let (title, expected, codes) = case.specimen();
        let example = spec_example(title);
        fn check(parser: &impl ChatParser, source: &str, codes: &[ErrorCode], expected: &str) {
            let findings = ErrorCollector::new();
            let admission = talkbank_transform::parse_validated_with_parser(
                parser,
                source,
                talkbank_model::RuleSelection::new(),
                TranscriptName::Anonymous,
                &findings,
            );
            let talkbank_transform::ValidatedParseError::Validation(refusal) =
                admission.expect_err("authored MOR mismatch refuses model admission")
            else {
                panic!("MOR controls must reach model validation");
            };
            let findings = refusal.diagnostics();
            assert_eq!(
                findings.iter().map(|error| error.code).collect::<Vec<_>>(),
                codes,
                "{}",
                parser.parser_name()
            );
            let mismatch = findings
                .iter()
                .find(|error| error.code == ErrorCode::MorTerminatorValueMismatch)
                .expect("terminator mismatch");
            let preview = mismatch
                .suggestion
                .as_deref()
                .expect("suggestion")
                .split_once("Alignment preview:\n")
                .expect("preview")
                .1;
            assert_eq!(preview, expected, "{}", parser.parser_name());
        }
        check(&tree, &example, &codes, expected);
        check(&native, &example, &codes, expected);
    }
}
