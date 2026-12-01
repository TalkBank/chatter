//! Numeric admission must govern recovered model values, not only diagnostics.

use talkbank_model::model::WriteChat;
use talkbank_model::{ChatParser, ErrorCode, ErrorCollector};
use talkbank_parser_re2c::Re2cParser;

const OVERFLOW: &str =
    include_str!("../../../../spec/rules/E360/timestamps-too-large-to-be-timestamps.cha");
const ZERO_START: &str = include_str!("../../../../spec/rules/E748/bare-zero-control.cha");

// Test concurrency talkbank-parser-re2c-bullet-admission-isolation: no shared mutable state;
// separate APIs/backends/origins deliberately require independent observations.

// Test state talkbank-parser-re2c-bullet-admission-state: compiled-in authored overflow controls
// and read-only loaded specification examples; native parsers and sinks are local.

/// Guards: overflow document/main routes retain raw bullet and neighboring words with E360
/// Kind: boundary
/// Not a type: `BulletState` explicitly separates admitted numeric timing from retained rejected
///   source; each public route must pass the shared numeric admission before it can issue timing
///   values. Actual oversized decimal bytes must refuse numeric admission without fabricated
///   timing; the recovered main-tier fragment is refused, and the file keeps the content.
/// State: [talkbank-parser-re2c-bullet-admission-state]
/// Concurrency: [talkbank-parser-re2c-bullet-admission-isolation]
#[test]
fn overflow_is_diagnosed_without_inventing_model_timing() {
    let parser = Re2cParser::new();
    let main = OVERFLOW.lines().find(|line| line.starts_with('*')).unwrap();
    let offset = OVERFLOW.find(main).unwrap();
    // The main-tier fragment needed recovery, so it is refused with the
    // diagnostic; the recovered content is read from the whole-file parse.
    let fragment_errors = ErrorCollector::new();
    assert!(
        parser
            .parse_main_tier(main, offset, &fragment_errors)
            .is_rejected()
    );
    let errors = ErrorCollector::new();
    let output = parser
        .parse_chat_file(OVERFLOW, 0, &errors)
        .into_option()
        .unwrap()
        .unvalidated_text()
        .into_unvalidated_string();
    for errors in [errors, fragment_errors] {
        assert!(
            errors
                .into_vec()
                .iter()
                .any(|error| error.code == ErrorCode::InvalidMediaBullet)
        );
    }
    assert!(
        output.contains("the dog"),
        "surrounding content lost: {output:?}"
    );
    assert!(
        output.contains("\u{15}99999999999999999999_99999999999999999999\u{15}"),
        "overflow source was lost: {output:?}"
    );
}

/// Guards: zero-start bullet retains valid numeric timing
/// Kind: boundary
/// Not a type: `BulletState` explicitly separates admitted numeric timing from retained rejected
///   source; each public route must pass the shared numeric admission before it can issue timing
///   values. Zero is an admitted endpoint and must not be confused with absence.
/// State: [talkbank-parser-re2c-bullet-admission-state]
/// Concurrency: [talkbank-parser-re2c-bullet-admission-isolation]
#[test]
fn legal_zero_start_is_not_rejected_by_numeric_admission() {
    let errors = ErrorCollector::new();
    let model = Re2cParser::new()
        .parse_chat_file(ZERO_START, 0, &errors)
        .into_option()
        .unwrap();
    assert!(errors.is_empty());
    assert!(
        model
            .unvalidated_text()
            .into_unvalidated_string()
            .contains("\u{15}0_200\u{15}")
    );
}

fn assert_overflow(errors: ErrorCollector, origin: usize, input: &str) {
    let diagnostics = errors.into_vec();
    let errors: Vec<_> = diagnostics
        .iter()
        .filter(|error| error.code == ErrorCode::InvalidMediaBullet)
        .collect();
    assert!(
        !errors.is_empty(),
        "missing overflow diagnostic: {diagnostics:?}"
    );
    for error in errors {
        let span = error.location.span().expect("located diagnostic");
        assert!(span.start() >= origin);
        assert!(span.end() <= origin + input.len());
        let slice = &input[span.start() - origin..span.end() - origin];
        assert!(
            slice.contains("18446744073709551616"),
            "wrong region: {slice:?}"
        );
    }
}

/// Guards: nested/internal overflow retains both surrounding words and exact raw pair
/// Kind: wire
/// Not a type: `BulletState` explicitly separates admitted numeric timing from retained rejected
///   source; each public route must pass the shared numeric admission before it can issue timing
///   values. Native container recovery and serialization must preserve rejected source geometry.
/// State: [talkbank-parser-re2c-bullet-admission-state]
/// Concurrency: [talkbank-parser-re2c-bullet-admission-isolation]
#[test]
fn nested_routes_preserve_content_and_rejected_bullets() {
    let parser = Re2cParser::new();
    for source in [
        include_str!(
            "../../../../spec/rules/E360/nested-overflow-retains-surrounding-content-without-invented.cha"
        ),
        include_str!(
            "../../../../spec/rules/E360/internal-overflow-retains-words-on-both-sides.cha"
        ),
    ] {
        let line = source
            .lines()
            .find(|line| line.starts_with("*CHI:\t"))
            .unwrap();
        let file_errors = ErrorCollector::new();
        let file = parser
            .parse_chat_file(source, 0, &file_errors)
            .into_option()
            .unwrap()
            .unvalidated_text()
            .into_unvalidated_string();
        // The recovered main-tier fragment is refused, its diagnostic
        // still located at the caller's origin.
        let fragment_errors = ErrorCollector::new();
        assert!(
            parser
                .parse_main_tier(line, 173, &fragment_errors)
                .is_rejected()
        );
        assert_overflow(fragment_errors, 173, line);
        assert_overflow(file_errors, 0, source);
        assert!(
            file.contains("before") && file.contains("after"),
            "{file:?}"
        );
        assert!(file.contains("18446744073709551616"), "{file:?}");
        let main = file.lines().find(|line| line.starts_with("*CHI:")).unwrap();
        assert_eq!(main.matches('\u{15}').count(), 2);
    }
}

/// Guards: rejected terminal timing cannot promote an earlier internal bullet
/// Kind: boundary
/// Not a type: `BulletState` explicitly separates admitted numeric timing from retained rejected
///   source; each public route must pass the shared numeric admission before it can issue timing
///   values. Actual source role/order must survive timing refusal.
/// State: [talkbank-parser-re2c-bullet-admission-state]
/// Concurrency: [talkbank-parser-re2c-bullet-admission-isolation]
#[test]
fn rejected_tail_cannot_promote_the_preceding_inline_bullet() {
    for source in [
        include_str!(
            "../../../../spec/rules/E360/rejected-final-timing-does-not-promote-an-earlier-inline-bul.cha"
        ),
        include_str!(
            "../../../../spec/rules/E360/rejected-explicit-terminal-slot-does-not-absorb-an-inline-bu.cha"
        ),
    ] {
        let input = source.lines().find(|line| line.starts_with('*')).unwrap();
        // The fragment is refused; the main tier is read, read-only, from
        // the whole-file parse.
        let fragment_errors = ErrorCollector::new();
        assert!(
            Re2cParser::new()
                .parse_main_tier(input, 0, &fragment_errors)
                .is_rejected()
        );
        assert_overflow(fragment_errors, 0, input);
        let errors = ErrorCollector::new();
        let file = Re2cParser::new()
            .parse_chat_file(source, 0, &errors)
            .into_option()
            .unwrap();
        assert_overflow(errors, 0, source);
        let main = file
            .lines()
            .iter()
            .find_map(|line| match line {
                talkbank_model::Line::Utterance(utterance) => Some(&utterance.main),
                talkbank_model::Line::Header(_)
                | talkbank_model::Line::Unreadable(_)
                | talkbank_model::Line::Record(_) => None,
            })
            .unwrap();
        assert!(matches!(
            main.content.bullet,
            Some(talkbank_model::BulletState::Unparsed { .. })
        ));
        assert!(
            main.content
                .content
                .iter()
                .any(|item| matches!(item, talkbank_model::UtteranceContent::InternalBullet(_)))
        );
        assert_eq!(main.to_chat_string().matches('\u{15}').count(), 4);
    }
}

/// Guards: largest representable endpoint pair passes numeric admission
/// Kind: boundary
/// Not a type: `BulletState` explicitly separates admitted numeric timing from retained rejected
///   source; each public route must pass the shared numeric admission before it can issue timing
///   values. Finite integer boundary bytes must remain accepted without truncation.
/// State: [talkbank-parser-re2c-bullet-admission-state]
/// Concurrency: [talkbank-parser-re2c-bullet-admission-isolation]
#[test]
fn largest_numeric_pair_remains_representable() {
    // The overflow example with its counts lowered to the largest pair `u64`
    // holds: numeric admission must accept it without truncation.
    let source = OVERFLOW.replace(
        "99999999999999999999_99999999999999999999",
        "18446744073709551614_18446744073709551615",
    );
    let errors = ErrorCollector::new();
    let output = Re2cParser::new()
        .parse_chat_file(&source, 0, &errors)
        .into_option()
        .unwrap()
        .unvalidated_text()
        .into_unvalidated_string();
    assert!(
        !errors
            .into_vec()
            .iter()
            .any(|error| error.code == ErrorCode::InvalidMediaBullet)
    );
    assert!(output.contains("\u{15}18446744073709551614_18446744073709551615\u{15}"));
}

/// Guards: either overflowing COM coordinate refuses the fragment
/// Kind: boundary
/// Not a type: `BulletState` explicitly separates admitted numeric timing from retained rejected
///   source; each public route must pass the shared numeric admission before it can issue timing
///   values. Independent endpoint text can overflow before the typed pair exists.
/// State: [talkbank-parser-re2c-bullet-admission-state]
/// Concurrency: [talkbank-parser-re2c-bullet-admission-isolation]
#[test]
fn both_text_tier_coordinates_are_independently_admitted() {
    for source in [
        include_str!("../../../../spec/rules/E360/overflow-only-the-inline-start-timestamp.cha"),
        include_str!("../../../../spec/rules/E360/overflow-only-the-inline-end-timestamp.cha"),
    ] {
        let input = source
            .lines()
            .find_map(|line| line.strip_prefix("%com:\t"))
            .unwrap();
        let errors = ErrorCollector::new();
        let tier = Re2cParser::new().parse_com_tier(input, 67, &errors);
        assert_overflow(errors, 67, input);
        // Standalone text fragments propagate diagnostic rejection even though
        // full-file recovery can now retain an explicit unparsed segment.
        assert!(tier.is_rejected());
    }
}

/// Guards: WOR overflow refuses typed fragment while full-file recovery retains raw source
/// Kind: contract
/// Not a type: `BulletState` explicitly separates admitted numeric timing from retained rejected
///   source; each public route must pass the shared numeric admission before it can issue timing
///   values. Distinct public API recovery contracts must preserve the same rejected numeric
///   evidence.
/// State: [talkbank-parser-re2c-bullet-admission-state]
/// Concurrency: [talkbank-parser-re2c-bullet-admission-isolation]
#[test]
fn wor_numeric_rejection_is_reported_by_both_supported_apis() {
    fn check(parser: &impl ChatParser, source: &str) {
        let errors = ErrorCollector::new();
        let file = parser
            .parse_chat_file(source, 0, &errors)
            .into_option()
            .unwrap();
        assert_overflow(errors, 0, source);
        let input = source
            .lines()
            .find_map(|line| line.strip_prefix("%wor:\t"))
            .unwrap();
        let errors = ErrorCollector::new();
        let tier = parser.parse_wor_tier(input, 61, &errors).into_option();
        assert_overflow(errors, 61, input);
        assert!(
            tier.is_none(),
            "invalid timing must not yield a partial tier"
        );
        let raw = file
            .utterances()
            .flat_map(|u| &u.dependent_tiers)
            .find_map(|e| {
                let talkbank_model::DependentTier::UnparsedWor(raw) = &e.tier else {
                    return None;
                };
                Some(raw)
            })
            .expect("rejected WOR source retained");
        assert!(raw.source().contains(input));
        assert!(
            file.unvalidated_text()
                .into_unvalidated_string()
                .contains(input)
        );
    }
    let source = include_str!(
        "../../../../spec/rules/E360/wor-overflow-retains-source-without-invented-timing.cha"
    );
    check(&Re2cParser::new(), source);
    check(&talkbank_parser::TreeSitterParser::new().unwrap(), source);
}
