//! Failure-adapter boundary contracts, not canonical CHAT coverage.

use std::path::Path;
use talkbank_model::model::{SemanticEq, TranscriptName};
use talkbank_model::{ErrorCode, ErrorCollector, NullErrorSink, ParseRefusal, RuleSelection};
use talkbank_parser::{ParseProduct, TreeSitterParser};
use talkbank_transform::{PipelineError, ValidatedParseError, parse_validated_with_parser};

const REFERENCE: &str = include_str!("../../../../corpus/reference/core/basic-conversation.cha");
const PARSE_ERROR: &str =
    include_str!("../../../../tests/error_corpus/parse_errors/E316_invalid_main_tier_syntax.cha");
const INVALID: &str = include_str!("../../../../spec/rules/E552/bullet-on-wor-tier.cha");

fn policy() -> RuleSelection {
    RuleSelection::new()
}

/// Guards: Parse rejection conversion retains its entire emitted and owned diagnostic batch.
/// Kind: contract
/// Not a type: ParseProduct and ValidatedParseError retain producer-owned findings and refusal
///   phase. Source-bound admission carries exact bytes/model while NullErrorSink controls
///   presentation alone, without granting validity. The supplied malformed source must produce
///   ParseErrors whose sink batch and PipelineError Parse payload remain exactly equal.
/// State: none
/// Concurrency: none
#[test]
fn parse_rejection_preserves_every_diagnostic() {
    let sink = ErrorCollector::new();
    let error = parse_validated_with_parser(
        &TreeSitterParser::new().expect("grammar"),
        PARSE_ERROR,
        policy(),
        TranscriptName::Anonymous,
        &sink,
    )
    .expect_err("authored parse rejection");
    let ValidatedParseError::Refused(refusal @ ParseRefusal::ParseErrors(_)) = error else {
        panic!("fixture must witness parse rejection, not another failure phase");
    };
    let expected = refusal.diagnostics().to_vec();
    assert!(!expected.is_empty());
    assert_eq!(sink.into_vec(), expected);
    let converted = PipelineError::from(ValidatedParseError::Refused(refusal));
    assert_eq!(converted.diagnostics(), Some(expected.as_slice()));
    let PipelineError::Parse(errors) = converted else {
        panic!("parse rejection must keep its phase");
    };
    assert_eq!(errors.errors, expected);
}

// Test concurrency test-owns-parser-input-isolation: each test owns its parser, input models and sinks, with
// no shared mutable external resources.

/// Guards: a parse that needed recovery is refused editing access, and the refusal retains the
///   same read-only model and names the main tier that did not parse, so no recovered model can
///   reach construction admission as an owned file
/// Kind: boundary
/// Not a type: the original malformed CHAT bytes determine which line remains
///   unreadable. The refusal must name that line and keep the model it refused.
/// State: Embedded malformed CHAT is lowered by a local parser.
/// Concurrency: [test-owns-parser-input-isolation]
#[test]
fn recovered_parse_refuses_editing_and_retains_its_model() {
    use talkbank_parser_tests::test_error::ParseProductTestExt;
    // A raw parse that needed recovery: it has no editable form, so
    // construction admission is never reached with it.
    let original = TreeSitterParser::new()
        .expect("grammar")
        .parse_chat_file(PARSE_ERROR)
        .expect_built();
    let refused = original
        .clone()
        .into_editable()
        .expect_err("a recovered parse has no editable model");
    assert_eq!(refused.recovered().label(), "*CHI");
    assert!(refused.file().semantic_eq(&original));
}

/// A backend choice cannot select a different source/model admission policy.
/// Guards: Both supported parser adapters retain source admission and phase-specific refusals.
/// Kind: contract
/// Not a type: ParseProduct and ValidatedParseError retain producer-owned findings and refusal
///   phase. Source-bound admission carries exact bytes/model while NullErrorSink controls
///   presentation alone, without granting validity. The supplied reference missing-star and
///   model-invalid bytes must preserve source/model agreement and emitted/owned finding equality
///   through both public adapters. E502 uses the real EOF over LF, CRLF and
///   CR even if the retained model ends at the final content line.
/// State: none
/// Concurrency: none
#[test]
fn both_backends_share_retained_admission_and_refusal() {
    use talkbank_model::{ChatParser, ParseValidateOptions, ParsedChatFile};
    use talkbank_parser_re2c::Re2cParser;
    use talkbank_transform::{parse_and_validate_with_parser, parse_source_with_parser};

    fn check(parser: &impl ChatParser) {
        let errors = ErrorCollector::new();
        let admitted = parse_validated_with_parser(
            parser,
            REFERENCE,
            policy(),
            TranscriptName::Anonymous,
            &errors,
        )
        .expect("authored reference admission");
        assert!(!errors.has_errors());
        let preserved = parse_source_with_parser(parser, REFERENCE)
            .admit(TranscriptName::Anonymous, &errors)
            .expect("source admission with full alignment policy");
        assert_eq!(preserved.source(), REFERENCE);
        assert!(preserved.document().semantic_eq(admitted.document()));

        let parse_errors = ErrorCollector::new();
        let refusal = parse_source_with_parser(parser, PARSE_ERROR)
            .admit(TranscriptName::Anonymous, &parse_errors)
            .expect_err("authored malformed input");
        let ValidatedParseError::Refused(ParseRefusal::ParseErrors(product)) = refusal else {
            panic!("malformed source must retain parse failure");
        };
        assert!(product.has_error_diagnostics());
        assert_eq!(product.diagnostics(), parse_errors.into_vec());

        let model_errors = ErrorCollector::new();
        let refusal = parse_validated_with_parser(
            parser,
            INVALID,
            policy(),
            TranscriptName::Anonymous,
            &model_errors,
        )
        .expect_err("authored model invalidity");
        let ValidatedParseError::Validation(failure) = refusal else {
            panic!("authored model failure must reach validation");
        };
        let expected = model_errors.into_vec();
        assert!(
            expected
                .iter()
                .any(|error| error.code == ErrorCode::MediaUnlinkedWithTiming)
        );
        assert_eq!(failure.diagnostics(), expected);
        let PipelineError::Validation(actual) = PipelineError::from(failure) else {
            panic!("a complete invalid model must keep its validation phase");
        };
        assert_eq!(actual, expected);

        const MISSING_END: &str = include_str!("../../../../spec/rules/E502/no-end-header.cha");
        for ending in ["\n", "\r\n", "\r"] {
            let source = MISSING_END.replace('\n', ending);
            let ParsedChatFile::Parsed(parsed) =
                parse_and_validate_with_parser(parser, &source, ParseValidateOptions::default())
                    .expect("a missing @End is a model rule")
            else {
                panic!("parse-only keeps source admission without issuing a validity verdict");
            };
            let refusal = parsed
                .align()
                .validate(policy(), &NullErrorSink, TranscriptName::Anonymous)
                .expect_err("a readable file without @End must fail model validation");
            let eof = refusal
                .diagnostics()
                .iter()
                .find(|finding| finding.code == ErrorCode::MissingEndHeader)
                .and_then(|finding| finding.location.span());
            assert_eq!(
                eof,
                Some(talkbank_model::Span::new(source.len(), source.len()))
            );
        }
    }
    check(&TreeSitterParser::new().expect("grammar"));
    check(&Re2cParser::new());
}

/// Optional validation changes admission policy, never backend ownership or
/// diagnostic delivery. Recovery is observable without treating it as validity.
/// Guards: Streaming sinks cannot disable required admission or change source identity.
/// Kind: contract
/// Not a type: ParseProduct and ValidatedParseError retain producer-owned findings and refusal
///   phase. Source-bound admission carries exact bytes/model while NullErrorSink controls
///   presentation alone, without granting validity. The supplied reference recovery invalidity and
///   named media mismatch must retain ordinary/streaming policy distinctions exact findings and
///   E531 identity under both existing backend adapters.
/// State: none
/// Concurrency: none
#[test]
fn both_backends_preserve_optional_policy_and_streams() {
    use talkbank_model::{ChatParser, ParseValidateOptions};
    use talkbank_parser_re2c::Re2cParser;
    use talkbank_transform::{
        parse_and_validate_named, parse_and_validate_streaming_named,
        parse_and_validate_streaming_with_parser, parse_and_validate_with_parser,
    };
    const MEDIA_MISMATCH: &str =
        include_str!("../../../../spec/rules/E531/different-media-name.cha");
    fn check(parser: &impl ChatParser) {
        let parsed =
            parse_and_validate_with_parser(parser, REFERENCE, ParseValidateOptions::default())
                .expect("reference parse-only");
        let errors = ErrorCollector::new();
        let streamed = parse_and_validate_streaming_with_parser(
            parser,
            REFERENCE,
            ParseValidateOptions::default(),
            &errors,
        )
        .expect("reference streaming");
        assert!(parsed.lines().semantic_eq(streamed.document().lines()));
        assert!(errors.into_vec().is_empty());

        let expected = ParseProduct::parse(parser, PARSE_ERROR);
        let PipelineError::Parse(refused) =
            parse_and_validate_with_parser(parser, PARSE_ERROR, ParseValidateOptions::default())
                .expect_err("ordinary parse-only rejects parse errors")
        else {
            panic!("parse refusal must not become parser creation failure");
        };
        assert_eq!(refused.errors, expected.diagnostics());
        let recovery_errors = ErrorCollector::new();
        parse_and_validate_streaming_with_parser(
            parser,
            PARSE_ERROR,
            ParseValidateOptions::default(),
            &recovery_errors,
        )
        .expect("parse-only streaming retains the backend's recovered model");
        assert_eq!(recovery_errors.into_vec(), expected.diagnostics());

        let forwarded = ErrorCollector::new();
        let product = ParseProduct::parse_streaming(parser, PARSE_ERROR, &forwarded);
        assert_eq!(product.diagnostics(), forwarded.into_vec());
        let discarded = ParseProduct::parse_streaming(parser, PARSE_ERROR, &NullErrorSink);
        assert_eq!(discarded.diagnostics(), expected.diagnostics());
        for source in [PARSE_ERROR, INVALID] {
            assert!(
                parse_and_validate_streaming_with_parser(
                    parser,
                    source,
                    ParseValidateOptions::default().with_alignment(),
                    &NullErrorSink,
                )
                .is_err(),
                "required checks cannot be disabled by the sink"
            );
        }
        parse_and_validate_with_parser(parser, INVALID, ParseValidateOptions::default())
            .expect("parse-only does not claim model validity");

        let name = TranscriptName::for_path(Path::new("different-transcript.cha"));
        let options = ParseValidateOptions::default().with_validation();
        let ordinary = parse_and_validate_named(parser, MEDIA_MISMATCH, options.clone(), name)
            .expect_err("named validation observes the transcript identity");
        let errors = ErrorCollector::new();
        let streamed =
            parse_and_validate_streaming_named(parser, MEDIA_MISMATCH, options, &errors, name)
                .expect_err("streaming named validation preserves identity");
        assert!(
            ordinary
                .diagnostics()
                .expect("diagnostics")
                .iter()
                .any(|d| d.code == ErrorCode::MediaFilenameMismatch)
        );
        assert_eq!(ordinary.diagnostics(), streamed.diagnostics());
        assert_eq!(streamed.diagnostics(), Some(errors.into_vec().as_slice()));
    }
    check(&TreeSitterParser::new().expect("grammar"));
    check(&Re2cParser::new());
}
