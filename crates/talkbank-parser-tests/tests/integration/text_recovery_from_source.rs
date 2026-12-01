//! Rejected text retains tier identity but cannot escape transform recovery policy.

use super::completed;

use talkbank_model::{ChatParser, ErrorCollector};

/// Guards: An orphan annotation is reported and recorded as a recovery, so even a product
///   assembled with its findings dropped is refused before any transform; its controls sanitize.
/// Kind: policy
/// Not a type: The sanitizer takes only a valid transcript and every taint takes an error
///   finding; what stays dynamic is which authored bodies the re2c parser reads as an
///   orphan (its body check) and that it records the recovery on that route. Six authored E759
///   bodies, nested and leading, with two accepted controls.
/// State: Committed E759 specification is read-only. Parser serde buffer imported owner and
///   sanitizer outcome are local. No external writes processes network or clock are required.
/// Concurrency: All mutable observations and candidates are invocation-local.
#[test]
fn sanitizer_refuses_orphan_annotation_source_at_any_depth() {
    enum Expected {
        OrphanAnnotation,
        Sanitized,
    }
    let parser = talkbank_parser_re2c::Re2cParser::new();
    for (example, expected) in [
        ("rules/E759/leading-retrace.cha", Expected::OrphanAnnotation),
        (
            "rules/E759/leading-overlap-marker.cha",
            Expected::OrphanAnnotation,
        ),
        (
            "rules/E759/leading-replacement.cha",
            Expected::OrphanAnnotation,
        ),
        (
            "rules/E759/leading-freecode-control.cha",
            Expected::Sanitized,
        ),
        (
            "rules/E759/overlap-marker-at-group-start.cha",
            Expected::OrphanAnnotation,
        ),
        (
            "rules/E759/overlap-marker-after-its-word-control.cha",
            Expected::Sanitized,
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(example);
        let errors = ErrorCollector::new();
        let file = parser
            .parse_chat_file(&source, 0, &errors)
            .into_option()
            .unwrap();
        let reported_error = completed(errors)
            .diagnostics()
            .iter()
            .any(talkbank_model::ParseError::is_error);
        // The product a caller could assemble by hand with the findings
        // dropped (`ParseProduct`'s variants are public).
        let admission =
            talkbank_model::ErrorFreeChatFile::admit(talkbank_model::ParseProduct::Built {
                file,
                diagnostics: Vec::new(),
            });
        match expected {
            Expected::OrphanAnnotation => {
                // The parse reported the orphan and recorded its recovery
                //, so the record alone refuses the product.
                assert!(reported_error, "{example}: the orphan is reported");
                assert!(
                    matches!(
                        admission,
                        Err(talkbank_model::ParseRefusal::UnreportedRecovery(_))
                    ),
                    "{example}: the recovery record refuses the product"
                );
            }
            Expected::Sanitized => {
                assert!(!reported_error, "{example}");
                let valid = admission
                    .expect("a control parses clean")
                    .align()
                    .validated(
                        talkbank_model::RuleSelection::new(),
                        &talkbank_model::NullErrorSink,
                        talkbank_model::model::TranscriptName::Anonymous,
                    )
                    .expect("a control is valid");
                assert!(
                    talkbank_transform::redact::sanitize(
                        valid,
                        &talkbank_transform::redact::SanitizationPolicy::strict(),
                        &talkbank_model::NullErrorSink,
                    )
                    .is_ok()
                );
            }
        }
    }
}
