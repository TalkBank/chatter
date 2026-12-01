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

//! Tests to ensure error messages are user-friendly and don't expose parser internals
//!
//! **CRITICAL**: No error message should contain "node 'ERROR'" or expose tree-sitter internals.

use crate::common::{parse_and_collect_errors, parse_validate_and_collect_diagnostics};
use talkbank_model::model::TranscriptName;

// Test state malformed-chat-observations: native parser instances and collectors observe declared
// immutable malformed CHAT encodings. Where model validation is required, the source-associated
// completed SourceObservation<ModelReview> retains its computations and findings.

// Test concurrency malformed-chat-isolation: tests own their parsers trees models and diagnostic
// batches. A matrix reuses its own parser across independent source cases.

/// Tests no error node keyword in messages.
/// Guards: Malformed source diagnostics retain readable wording and bounded coordinates.
/// Kind: boundary
/// Not a type: Source-bound native recovery retains actual CST ranges and explicit model recovery
///   variants. ParseHealth withdraws the affected alignment domains before validation can consume
///   uncertain content. Five literal lone-marker and unclosed-bracket documents must emit nonempty
///   findings without ERROR-node terminology and stay within original source bytes.
/// State: [malformed-chat-observations]
/// Concurrency: [malformed-chat-isolation]
#[test]
fn test_no_error_node_keyword_in_messages() {
    // Test that error messages don't contain "node 'ERROR'"
    // This validates the unexpected_node_error() function works correctly

    // Use various inputs (may or may not produce errors, but if they do, messages must be clean)
    let test_inputs = [
        "@UTF8\n@Begin\n*CHI:\thello @ world .\n@End\n", // Lone @
        "@UTF8\n@Begin\n*CHI:\thello & world .\n@End\n", // Lone &
        "@UTF8\n@Begin\n*CHI:\thello [: world .\n@End\n", // Unclosed bracket
        "@UTF8\n@Begin\n*CHI:\thello @ .\n@End\n",
        "@UTF8\n@Begin\n*CHI:\thello & .\n@End\n",
    ];

    for input in test_inputs {
        let errors = parse_and_collect_errors(input);
        assert!(
            !errors.is_empty(),
            "malformed wording control must report findings"
        );

        // Check all errors (whether parse or validation)
        for error in &errors {
            // CRITICAL: No error message should expose "ERROR" node type
            assert!(!error.message.contains("ERROR"));
            assert!(!error.message.contains("node '"));
            assert!(!error.message.is_empty());
            let span = &error.location.span().expect("located diagnostic");
            assert!(
                input.get(span.to_range()).is_some(),
                "diagnostic range must select original UTF8 source"
            );
        }
    }
}

/// Tests error spans point to problem locations.
/// Guards: Recovery diagnostics retain ranges from the exact native producer.
/// Kind: boundary
/// Not a type: Source-bound native recovery retains actual CST ranges and explicit model recovery
///   variants. ParseHealth withdraws the affected alignment domains before validation can consume
///   uncertain content. Two raw marker and bracket documents must yield an E316 range containing
///   byte twenty-five and matching an actual ERROR from the same single parse.
/// State: [malformed-chat-observations]
/// Concurrency: [malformed-chat-isolation]
#[test]
fn test_error_spans_point_to_problem_locations() {
    // Precision comes from actual CST recovery nodes, not a second text scan
    // narrowing an ERROR to the visually suspicious character inside it.
    for input in [
        "@UTF8\n@Begin\n*CHI:\thello @ world .\n@End\n",
        "@UTF8\n@Begin\n*CHI:\thello [: world .\n@End\n",
    ] {
        let parser = talkbank_parser::TreeSitterParser::new().unwrap();
        let findings = talkbank_model::ErrorCollector::new();
        let (_file, parsed) = parser.parse_chat_file_with_source(input, &findings);
        let parsed = parsed.expect("actual lowering retains its native source");
        let errors = findings.into_vec();
        let mut pending = vec![parsed.root_node().node()];
        let mut recovery = Vec::new();
        while let Some(node) = pending.pop() {
            if node.is_error() {
                recovery.push(node.byte_range());
            }
            let mut cursor = node.walk();
            pending.extend(node.children(&mut cursor));
        }
        assert!(!errors.is_empty(), "malformed input must not pass silently");
        assert!(
            errors.iter().any(|error| {
                let range = error.location.span().expect("located diagnostic").start()
                    ..error.location.span().expect("located diagnostic").end();
                error.code == talkbank_model::ErrorCode::UnparsableContent
                    && range.contains(&25)
                    && recovery.contains(&range)
            }),
            "diagnostic must retain the producer's recovery span: {errors:?}"
        );
        for error in errors {
            let span = error.location.span().expect("located diagnostic");
            assert!(
                input.get(span.start()..span.end()).is_some(),
                "diagnostic must stay within readable source coordinates"
            );
        }
    }
}

/// A diagnostic caused by a defect on one line must be LOCATED on that line.
///
/// Regression for a real-transcript finding: an unparsable main
/// tier (`&- um and .`, the split filler prefix) produced an E305 whose span
/// was `0..line_len`, i.e. fragment-local coordinates never rebased onto the
/// file, so the diagnostic rendered on line 1 over the header block.
/// That historical recovery used a fragment-local span. This public regression
/// checks the diagnostics emitted by the current parser, not that a particular
/// missing-child fallback still runs. Reporter ownership has separate direct
/// boundary controls. Context highlights must also be readable in their own
/// source, independently of the document location.
/// Guards: Recovery diagnostics and snippets remain on their offending source line.
/// Kind: boundary
/// Not a type: Source-bound native recovery retains actual CST ranges and explicit model recovery
///   variants. ParseHealth withdraws the affected alignment domains before validation can consume
///   uncertain content. The raw split filler prefix in the INV utterance must produce located
///   findings bounded by that line and at least one valid displayed context.
/// State: [malformed-chat-observations]
/// Concurrency: [malformed-chat-isolation]
#[test]
fn test_recovery_diagnostics_are_located_on_the_offending_line() {
    let header = "@UTF8
@Begin
@Languages:	eng
@Participants:	INV Investigator
@ID:	eng|test|INV|||||Investigator|||
";
    let bad_line = "*INV:	&- um and .
";
    let input = format!(
        "{header}{bad_line}@End
"
    );
    let line_start = header.len();
    let line_end = header.len() + bad_line.len();

    let errors = parse_and_collect_errors(&input);
    assert!(
        !errors.is_empty(),
        "the split filler prefix must produce diagnostics"
    );
    let mut contexts = 0;
    for error in &errors {
        let span = error.location.span().expect("located diagnostic");
        assert!(
            span.start() >= line_start && span.end() <= line_end,
            "diagnostic located outside the offending line              (span {}..{}, line is {line_start}..{line_end}): {:?}",
            span.start(),
            span.end(),
            error
        );
        if let Some(context) = &error.context {
            let range = context.span.start()..context.span.end();
            assert!(
                context.source_text.get(range).is_some(),
                "context range must belong to its stored UTF-8 source: {error:?}"
            );
            contexts += 1;
        }
    }
    assert!(
        contexts > 0,
        "the regression must exercise a displayed context"
    );
}

/// A parse-recovered main tier must not cascade into structural claims
/// about content the parser never saw.
///
/// Regression for a real-transcript finding:
/// `*INV:\t&- um and .` (the split filler prefix) reported, besides the
/// correct E316, both "Utterance is empty (no content after speaker)"
/// (E306, false: `um and .` is right there) and the model-side E305
/// "Expected terminator not found" (unknowable: the terminator was in
/// the unparsed region). Both are consequences of recovery emptying the
/// content list, so both are gated on the main tier's parse-taint; the
/// E316 alone marks the file invalid.
/// Guards: Main-tier recovery suppresses unsupported semantic cascades.
/// Kind: boundary
/// Not a type: Source-bound native recovery retains actual CST ranges and explicit model recovery
///   variants. ParseHealth withdraws the affected alignment domains before validation can consume
///   uncertain content. The raw split-filler utterance must retain E316 while avoiding
///   empty-utterance E306 and model-side missing-terminator E305.
/// State: [malformed-chat-observations]
/// Concurrency: [malformed-chat-isolation]
#[test]
fn test_recovered_main_tier_does_not_cascade_e306_or_model_e305() {
    let header = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tINV Investigator\n@ID:\teng|test|INV|||||Investigator|||\n";
    let input = format!("{header}*INV:\t&- um and .\n@End\n");

    let diagnostics = parse_validate_and_collect_diagnostics(&input, TranscriptName::Anonymous);
    let codes: Vec<&str> = diagnostics.iter().map(|(code, _)| code.as_str()).collect();
    assert!(
        codes.contains(&"E316"),
        "the unparsable content must stay flagged: {codes:?}"
    );
    assert!(
        !codes.contains(&"E306"),
        "E306 'utterance is empty' is a recovery cascade, content exists: {codes:?}"
    );
    let model_e305 = diagnostics
        .iter()
        .filter(|(code, message)| code == "E305" && message.contains("Expected terminator"))
        .count();
    assert_eq!(
        model_e305, 0,
        "the model-side E305 is unknowable on a recovered tier: {diagnostics:?}"
    );
}

/// E747 "blank lines are not allowed" must fire only on lines that are
/// actually blank.
///
/// Regression for a real-transcript finding: a speaker-less
/// main tier (`*:` alone, or `*:` with a bullet) parses under recovery
/// with a `blank_line` node covering just its trailing newline, so the
/// file was told it contains a blank line it does not have. The real
/// finding on such lines is the empty speaker code (E301), which must
/// keep firing; a genuinely blank line must also keep its E747.
/// Guards: Blank-line diagnostics distinguish malformed tiers from actual blank source.
/// Kind: boundary
/// Not a type: Source-bound native recovery retains actual CST ranges and explicit model recovery
///   variants. ParseHealth withdraws the affected alignment domains before validation can consume
///   uncertain content. The literal speaker-less asterisk-colon line must retain recovery without
///   E747 while the paired actual empty line must report its blank-line finding.
/// State: [malformed-chat-observations]
/// Concurrency: [malformed-chat-isolation]
#[test]
fn test_e747_fires_only_on_genuinely_blank_lines() {
    let header = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tINV Investigator\n@ID:\teng|test|INV|||||Investigator|||\n";

    // A speaker-less tier: NOT a blank line.
    let input = format!("{header}*INV:\thello .\n*:\n@End\n");
    let codes: Vec<talkbank_model::ErrorCode> = parse_and_collect_errors(&input)
        .into_iter()
        .map(|error| error.code)
        .collect();
    assert!(
        codes.contains(&talkbank_model::ErrorCode::UnparsableContent),
        "the malformed tier must stay flagged: {codes:?}"
    );
    assert!(
        !codes.contains(&talkbank_model::ErrorCode::BlankLineNotAllowed),
        "no line here is blank: {codes:?}"
    );

    // A genuinely blank line keeps its E747.
    let blank_input = format!("{header}*INV:\thello .\n\n*INV:\tagain .\n@End\n");
    let blank_codes: Vec<talkbank_model::ErrorCode> = parse_and_collect_errors(&blank_input)
        .into_iter()
        .map(|error| error.code)
        .collect();
    assert!(
        blank_codes.contains(&talkbank_model::ErrorCode::BlankLineNotAllowed),
        "the genuine blank line must keep E747: {blank_codes:?}"
    );
}
