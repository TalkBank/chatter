// Test code: the panic-family clippy lints are relaxed by policy
// (assertions and fixture unwraps are the testing idiom); the
// workspace [lints] table holds production code to deny.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo,
    clippy::unimplemented
)]

//! Tests for `ChatFile::validate_headers_only`, the header-only entry point
//! (public API; the LSP validates through `validate_with_alignment` today,
//! checked 2026-09-08).
//!
//! This path existed with NO test coverage, which is how E767 shipped
//! invisible in the editor for a day: it was implemented as a file-level sweep
//! that `validate_headers_only` never runs, so a rule that fired correctly in
//! `chatter validate` produced nothing in a VS Code buffer, and no gate said
//! so. Header-payload rules now live on `check_header`, which both entry
//! points call, and these tests hold that.
//!
//! The property is deliberately stated as "a header-payload rule fires from
//! BOTH entry points", not "E767 fires", so the next header rule that gets
//! written as a file-level sweep fails here rather than in an editor. E767
//! was retired on 2026-11-18 (extra whitespace is trimmed), so the probe is
//! now E536, an unsupported `@Media` status, a rule on the same arm.

use talkbank_model::model::TranscriptName;
use talkbank_model::{ErrorCode, ErrorCollector};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::test_error::ParseProductTestExt;
use talkbank_parser_tests::test_error::TestError;

/// `@Media` with a status CHAT does not define: invalid, and E536 names it.
const UNSUPPORTED_MEDIA_STATUS: &str = "@UTF8\n@Begin\n@Languages:\teng\n\
    @Participants:\tCHI Target_Child\n\
    @ID:\teng|corpus|CHI|||||Target_Child|||\n\
    @Media:\trecording, audio, bogus\n\
    *CHI:\thello .\n@End\n";

/// Parses, keeping the model regardless of diagnostics.
fn parse(source: &str) -> Result<talkbank_model::model::LenientChatFile, TestError> {
    Ok(TreeSitterParser::new()?
        .parse_chat_file(source)
        .expect_built())
}

/// Collects the codes a validation closure reports.
fn codes_from(run: impl FnOnce(&ErrorCollector)) -> Vec<ErrorCode> {
    let errors = ErrorCollector::new();
    run(&errors);
    errors.into_vec().into_iter().map(|e| e.code).collect()
}

/// A header-payload rule must fire from the headers-only entry point, which is
/// what the LSP calls, and not only from full file validation. Since
/// 2026-09-08 both entry points run one `run_header_checks`, so the test
/// that held them equal is gone; this one pins that the shared body is the
/// one the rule lives in.
/// Guards: headers-only validation reports a header-payload rule (E536 on @Media)
/// Kind: boundary
/// Not a type: The parsed source retains recovery provenance; both validation entry points dispatch
///   the shared typed header body. Actual header bytes must route to the shared payload checker
///   rather than only a file sweep.
/// State: none
/// Concurrency: none
#[test]
fn header_payload_rules_fire_from_validate_headers_only() -> Result<(), TestError> {
    let file = parse(UNSUPPORTED_MEDIA_STATUS)?;

    let headers_only = codes_from(|errors| {
        // The findings are the observation; the returned context is not.
        let _context = file.validate_headers_only(errors, TranscriptName::Anonymous);
    });
    assert!(
        headers_only.contains(&ErrorCode::UnsupportedMediaStatus),
        "E536 must reach the editor: validate_headers_only reported {headers_only:?}"
    );
    Ok(())
}

/// Moving the rules onto the per-header dispatcher must not make full
/// validation report them twice: `run_validation_checks` loops `check_header`
/// AND used to run its own media sweep.
/// Guards: full validation reports a header-payload rule exactly once
/// Kind: boundary
/// Not a type: The parsed source retains recovery provenance; both validation entry points dispatch
///   the shared typed header body. Shared dispatch must avoid duplicate semantic reporting.
/// State: none
/// Concurrency: none
#[test]
fn full_validation_reports_the_rule_exactly_once() -> Result<(), TestError> {
    let mut file = parse(UNSUPPORTED_MEDIA_STATUS)?;
    let full = codes_from(|errors| {
        file.report(
            talkbank_model::validation::ReportCoverage::new(
                talkbank_model::RuleSelection::new(),
                talkbank_model::validation::AlignmentValidation::Structure,
            ),
            errors,
            TranscriptName::Anonymous,
        );
    });

    let count = full
        .iter()
        .filter(|c| **c == ErrorCode::UnsupportedMediaStatus)
        .count();
    assert_eq!(count, 1, "expected exactly one E536, got {full:?}");
    Ok(())
}

/// Guards: Both backends preserve authored header order through parsing and
///   validation sees the first utterance as the end of the preamble.
/// Kind: contract
/// Not a type: ErrorFreeChatFile admits syntax before alignment and semantic
///   validation. Authored bytes still decide whether an interrupting comment,
///   swapped required headers and Media after the first utterance produce
///   errors on the authored lines. The controls accept constant headers between
///   utterances, Media after a comment and a date, and a body Date.
///   Beyond the example harness, it holds re2c to the code itself (the harness
///   asks only for an error on the claimed line until each code's stage is
///   recorded) and E543 to exactly one report.
/// State: The committed `spec/rules/E543` and `spec/rules/E547` examples and local parses
///   and findings.
/// Concurrency: Each backend owns its parser and outcomes.
#[test]
fn authored_preamble_order_reaches_semantic_validation() {
    use talkbank_model::model::TranscriptName;
    use talkbank_model::{ChatParser, ErrorCode, ErrorFreeChatFile, NullErrorSink, ParseProduct};

    fn exercise(parser: &impl ChatParser) {
        let controls = [
            (
                include_str!("../../../../spec/rules/E543/participants-before-languages.cha"),
                Some((ErrorCode::HeaderOutOfOrder, "@Participants:")),
            ),
            (
                include_str!("../../../../spec/rules/E543/headers-between-utterances.cha"),
                None,
            ),
            (
                include_str!("../../../../spec/rules/E543/media-after-first-utterance.cha"),
                Some((ErrorCode::HeaderOutOfOrder, "@Media:")),
            ),
            (
                include_str!("../../../../spec/rules/E543/media-after-other-opening-headers.cha"),
                None,
            ),
            (
                include_str!("../../../../spec/rules/E547/media-between-id-and-l1.cha"),
                Some((ErrorCode::ConstantHeaderOutOfOrder, "@L1 of")),
            ),
            (
                include_str!("../../../../spec/rules/E543/participant-headers-before-media.cha"),
                None,
            ),
            (
                include_str!("../../../../spec/rules/E543/comment-before-languages.cha"),
                Some((ErrorCode::HeaderOutOfOrder, "@Comment:")),
            ),
        ];
        for (source, expected) in controls {
            let parsed = ErrorFreeChatFile::admit(ParseProduct::parse(parser, source))
                .expect("well-formed headers parse before order validation");
            let result = parsed
                .align()
                .observe_validation(
                    Default::default(),
                    &NullErrorSink,
                    TranscriptName::Anonymous,
                )
                .into_validation_result();
            match expected {
                Some((code, header)) => {
                    let rejected = result.expect_err("invalid placement");
                    let mut matching = rejected
                        .validation_failure()
                        .diagnostics()
                        .iter()
                        .filter(|diagnostic| diagnostic.code == code);
                    let finding = matching.next().expect("placement finding");
                    assert!(matching.next().is_none(), "duplicate {code} for {source}");
                    let offset = source.find(header).expect("authored header");
                    assert_eq!(
                        finding.location.span().expect("located finding").start(),
                        offset
                    );
                }
                None => {
                    result.expect("the control's header placement is valid");
                }
            }
        }
    }

    exercise(&talkbank_parser::TreeSitterParser::new().expect("native parser"));
    exercise(&talkbank_parser_re2c::Re2cParser::new());
}
