//! Complete duration admission from an authored malformed header, through both parsers.

use talkbank_model::model::ReadChatFile;
use talkbank_model::model::{Header, SemanticEq, TimeDurationValue, TranscriptName};
use talkbank_model::{ChatParser, ErrorCode, ErrorCollector};

/// Guards: Trailing empty clock segment remains rejected source instead of a partial valid duration
/// Kind: boundary
/// Not a type: Private source capture retains the exact source origin immutable native model and
///   intrinsically completed findings. A consuming replay encodes and decodes that same held model
///   once. Raw replay exposes no writer admission. Accepted replay first consumes completed
///   diagnostics through ParseWarnings and actual recovery admission.  The authored trailing-comma
///   header must retain its exact nonempty text zero accepted segments and one E540 finding in
///   native and raw JSON views from both parsers. The valid zero-duration constructor supplies the
///   independent semantic distinction.
/// State: the committed E540 example `trailing-comma.cha`, read once; each parser's capture
///   and replay own their models and findings, and no file is written.
/// Concurrency: none
#[test]
fn duration_empty_segment_spec_cannot_become_a_partial_clock() {
    let mut source =
        talkbank_parser_tests::repo_paths::spec_example("rules/E540/trailing-comma.cha");
    if !source.ends_with('\n') {
        source.push('\n');
    }

    fn check(parser: &impl ChatParser, source: &str) {
        let captured = crate::source_capture::NativeCapture::observe(parser, source, 0).replay();
        assert!(
            captured.diagnostics().iter().all(|error| !error.is_error()),
            "header recovery belongs to validation"
        );
        for file in [
            talkbank_model::ChatFileRef::from(captured.native()),
            talkbank_model::ChatFileRef::from(captured.rejected().document()),
        ] {
            let mut durations = file.headers().filter_map(|header| {
                let Header::TimeDuration { duration } = header else {
                    return None;
                };
                Some(duration)
            });
            let duration = durations.next().expect("retained duration header");
            assert!(durations.next().is_none());
            assert_eq!(duration.as_str(), "00:00:00,");
            assert!(duration.segments().is_empty());
            assert!(
                !duration.semantic_eq(&TimeDurationValue::try_new("00:00:00").expect("nonempty"))
            );
            assert_eq!(
                file.unvalidated_text().into_unvalidated_string(),
                captured.source()
            );
            let findings = ErrorCollector::new();
            file.validate_headers_only(&findings, TranscriptName::Anonymous);
            let findings = findings.into_vec();
            assert_eq!(findings.len(), 1, "{findings:?}");
            assert_eq!(findings[0].code, ErrorCode::InvalidTimeDuration);
        }
    }

    check(&talkbank_parser::TreeSitterParser::new().unwrap(), &source);
    check(&talkbank_parser_re2c::Re2cParser::new(), &source);
}
