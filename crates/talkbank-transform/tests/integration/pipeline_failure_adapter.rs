//! Failure-adapter boundary contracts, not canonical CHAT coverage.

use std::path::Path;
use talkbank_model::model::{SemanticEq, TranscriptName};
use talkbank_model::{
    ErrorCode, ErrorCollector, NullErrorSink, ParseRefusal, RuleSelection, SourceBoundParse,
    SourceLine, SourceTranscript,
};
use talkbank_parser::{ParseProduct, TreeSitterParser};
use talkbank_transform::{PipelineError, ValidatedParseError, parse_source_with_parser};

const REFERENCE: &str = include_str!("../../../../corpus/reference/core/basic-conversation.cha");
const DISPLAY_REFERENCE: &str =
    include_str!("../../../../corpus/reference/tiers/dependent-composition.cha");
const PARSE_ERROR: &str =
    include_str!("../../../../tests/error_corpus/parse_errors/E316_invalid_main_tier_syntax.cha");
const INVALID: &str = include_str!("../../../../spec/rules/E552/bullet-on-wor-tier.cha");

fn policy() -> RuleSelection {
    RuleSelection::new()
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
/// Guards: Both parsers lend each authored body from its actual source turn, including custom
///   tier text, and carry the same source and alignment through display review. Parse
///   diagnostics remain identical through refusal and reporting, and semantic refusal retains
///   its own phase. A review that finds E502 retains the actual source EOF and main-tier body.
/// Kind: contract
/// Not a type: ParseProduct and ValidatedParseError retain producer-owned findings and refusal
///   phase. Only the actual parser ranges can establish which body belongs to a repeated
///   speaker and where the three ordered dependent-tier populations begin. The authored
///   parse failure and semantic failure determine which findings admission must preserve.
///   The authored missing end supplies the actual offset for the review's EOF finding.
/// State: The two parsers lower authored reference and rule examples and retain their findings.
/// Concurrency: [test-owns-parser-input-isolation]
#[test]
fn both_backends_share_retained_admission_and_refusal() {
    use talkbank_model::ChatParser;
    use talkbank_parser_re2c::Re2cParser;

    fn check(parser: &impl ChatParser) {
        let parsed = SourceBoundParse::parse(parser, DISPLAY_REFERENCE);
        let reviewed = parsed
            .review_with_policy(policy(), TranscriptName::Anonymous)
            .expect("authored reference review");
        assert_display_ownership(reviewed.source_transcript());
        let model = reviewed.model_review();
        assert!(reviewed.parse_diagnostics().is_empty());
        assert!(model.diagnostics().is_empty());
        let lines = talkbank_model::model::ChatFileRef::from(model.document());
        for turn in lines.utterances() {
            let graph = turn
                .gra_pairing()
                .expect("the review retained GRA alignment")
                .into_table();
            let relations: Vec<_> = graph
                .rows()
                .map(|row| {
                    row.relation()
                        .expect("authored relation")
                        .relation()
                        .as_str()
                })
                .collect();
            assert_eq!(relations, ["ROOT", "PUNCT"]);
        }

        let parse_errors = ErrorCollector::new();
        let malformed = parse_source_with_parser(parser, PARSE_ERROR);
        let observed = malformed.diagnostics().to_vec();
        let refusal = malformed
            .admit(TranscriptName::Anonymous, &parse_errors)
            .expect_err("authored malformed input");
        let ValidatedParseError::Refused(ParseRefusal::ParseErrors(ref product)) = refusal else {
            panic!("malformed source must retain parse failure");
        };
        assert!(product.has_error_diagnostics());
        assert_eq!(product.diagnostics(), observed);
        assert_eq!(parse_errors.into_vec(), observed);
        let PipelineError::Parse(converted) = PipelineError::from(refusal) else {
            panic!("parse rejection must keep its phase");
        };
        assert_eq!(converted.errors, observed);

        let model_errors = ErrorCollector::new();
        let invalid = parse_source_with_parser(parser, INVALID);
        let display = invalid
            .source_transcript()
            .expect("invalid transcript can be read");
        let tier = display
            .lines()
            .find_map(|line| match line {
                SourceLine::Utterance(utterance) => utterance.dependent_tiers().next(),
                SourceLine::Header(_) | SourceLine::Unreadable(_) | SourceLine::Record(_) => None,
            })
            .expect("the authored timing tier belongs to this utterance");
        assert_eq!(tier.entry().kind(), "wor");
        assert_eq!(
            tier.body().expect("timing tier body").text(),
            "hello \u{15}0_500\u{15} ."
        );
        let refusal = invalid
            .admit(TranscriptName::Anonymous, &model_errors)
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
        let review = SourceBoundParse::parse(parser, MISSING_END)
            .review_with_policy(policy(), TranscriptName::Anonymous)
            .expect("a missing @End is a finding on a readable model");
        assert!(review.parse_diagnostics().is_empty());
        let eof = review
            .model_review()
            .diagnostics()
            .iter()
            .find(|finding| finding.code == ErrorCode::MissingEndHeader)
            .and_then(|finding| finding.location.span());
        assert_eq!(
            eof,
            Some(talkbank_model::Span::new(
                MISSING_END.len(),
                MISSING_END.len()
            ))
        );
        let body = review
            .source_transcript()
            .lines()
            .find_map(|line| match line {
                SourceLine::Utterance(turn) => {
                    Some(turn.main_body().expect("the retained main tier"))
                }
                SourceLine::Header(_) | SourceLine::Unreadable(_) | SourceLine::Record(_) => None,
            });
        assert_eq!(body.map(|body| body.text().trim()), Some("hello world ."));
    }
    check(&TreeSitterParser::new().expect("grammar"));
    check(&Re2cParser::new());
}

fn assert_display_ownership(view: SourceTranscript<'_>) {
    let mut turns = Vec::new();
    for line in view.lines() {
        match line {
            SourceLine::Utterance(utterance) => {
                let main = utterance.main_body().expect("main body in original input");
                let notes: Vec<_> = utterance
                    .dependent_tiers()
                    .map(|tier| {
                        let body = tier.body().expect("dependent body in original input");
                        (tier.entry().kind(), body.text())
                    })
                    .collect();
                turns.push((main.text().trim(), notes));
            }
            SourceLine::Header(_) => {}
            SourceLine::Unreadable(_) | SourceLine::Record(_) => {
                panic!("unexpected unreadable model entry on authored valid CHAT")
            }
        }
    }
    assert_eq!(
        turns.iter().map(|(main, _)| *main).collect::<Vec<_>>(),
        ["before .", "middle .", "after ."]
    );
    for ((_, tiers), (comment, note)) in turns.into_iter().zip([
        ("before comment", "before café"),
        ("middle comment", "middle café"),
        ("after comment", "after café"),
    ]) {
        let labels: Vec<_> = tiers.iter().map(|(kind, _)| *kind).collect();
        assert_eq!(labels, ["mor", "gra", "com", "eng", "xnote"]);
        assert_eq!((tiers[2].1, tiers[4].1), (comment, note));
    }
}

/// Optional validation changes admission policy, never backend ownership or
/// diagnostic delivery. Recovery is observable without treating it as validity.
/// Guards: Streaming sinks cannot disable required admission or change source identity.
/// Kind: contract
/// Not a type: ParseProduct and ValidatedParseError retain producer-owned findings and refusal
///   phase. Source-bound admission carries exact bytes/model while NullErrorSink controls
///   presentation alone, without granting validity. The supplied reference recovery invalidity and
///   named media mismatch must retain their policy distinctions and findings. Both parsers'
///   completed source reviews retain E531 and its authored name.
/// State: The two parsers lower authored valid and invalid examples using local diagnostic sinks.
/// Concurrency: [test-owns-parser-input-isolation]
#[test]
fn both_backends_preserve_optional_policy_and_streams() {
    use talkbank_model::{ChatParser, ParseValidateOptions};
    use talkbank_parser_re2c::Re2cParser;
    use talkbank_transform::{
        parse_and_validate_streaming_named, parse_and_validate_streaming_with_parser,
        parse_and_validate_with_parser,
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

        let forwarded = ErrorCollector::new();
        let expected = ParseProduct::parse_streaming(parser, PARSE_ERROR, &forwarded);
        assert_eq!(expected.diagnostics(), forwarded.into_vec());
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
        let reviewed = SourceBoundParse::parse(parser, MEDIA_MISMATCH)
            .review_with_policy(policy(), name)
            .expect("the named invalid file remained readable");
        let errors = ErrorCollector::new();
        let streamed =
            parse_and_validate_streaming_named(parser, MEDIA_MISMATCH, options, &errors, name)
                .expect_err("streaming named validation preserves identity");
        assert!(
            reviewed
                .model_review()
                .diagnostics()
                .iter()
                .any(|d| d.code == ErrorCode::MediaFilenameMismatch)
        );
        assert_eq!(
            Some(reviewed.model_review().diagnostics()),
            streamed.diagnostics()
        );
        assert_eq!(streamed.diagnostics(), Some(errors.into_vec().as_slice()));
    }
    check(&TreeSitterParser::new().expect("grammar"));
    check(&Re2cParser::new());
}
