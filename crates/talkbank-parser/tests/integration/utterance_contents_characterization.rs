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

//! PERMANENT regression tests, not migration scaffolding.
//!
//! The visitor-driven parser migration these were written during is COMPLETE
//! (shipped 0.3.x). What they pin is the parser's CURRENT observable contract
//! at the real boundary, and every expected value here was captured by RUNNING
//! the parser rather than guessed. Historical "migration" wording below refers
//! to that finished work; these files are not leftovers and must not be deleted
//! as such.
//!
//! Characterization tests for the within-utterance CONTENTS iteration as it is
//! migrated onto the generated `GrammarTraversal::extract_contents` visitor
//! (Task 3c of the visitor-driven parser migration).
//!
//! These tests pin the OBSERVABLE behavior of `parse_main_tier_contents` at the
//! real parser boundary (`parse_chat_file_streaming` -> `ChatFile` + collected
//! diagnostics). Task 3c replaces the hand-walked `for idx in 0..child_count`
//! loop + `match child.kind()` string dispatch with `extract_contents` +
//! exhaustive `NodeSlot<ContentsItemChoice>` dispatch, but it is
//! behavior-preserving: the `Vec<UtteranceContent>` model and the recovery
//! diagnostics (especially the `analyze_word_error` path for a parser `ERROR`
//! fragment that lands directly under `contents`) must not change for any
//! reachable input. The migration stops at the `content_item` level: each
//! concrete choice is still handed to the existing `parse_content_item` (whose
//! internals are Task 5).
//!
//! Every expectation below was captured by RUNNING the pre-migration parser
//! (HEAD `033463c`), not guessed:
//!
//! - A valid CA overlap utterance (`corpus/reference/ca/overlaps.cha`) parses to
//!   the expected interleaving of `OverlapPoint` and `Word` content items with
//!   zero diagnostics. This exercises the `Present(ContentItem)` and
//!   `Present(OverlapPoint)` arms in document order.
//! - A valid CA intonation utterance (`corpus/reference/ca/intonation.cha`)
//!   carries a trailing standalone `Separator` content item after its words.
//!   This exercises the `Present(Separator)` arm.
//! - A malformed utterance with a stray `[` fragment in the middle of the words
//!   (`one [x foo two .`) produces a parser `ERROR` node directly under
//!   `contents`; the contents walk routes it through `analyze_word_error`,
//!   emitting exactly one `E375` "Could not parse bracket annotation" at the
//!   fragment span. This exercises the `Error(node)` arm.

use talkbank_model::model::{Utterance, UtteranceContent};

use crate::common::SourceObservation;

/// A `*CHI:` utterance whose `[x` repetition-count annotation is malformed (a
/// space sits between the word and the bracket, and the count is non-numeric).
/// Tree-sitter recovers by emitting an `ERROR` node holding the whitespace plus
/// the `left_bracket` as a DIRECT child of the `contents` node, so it reaches
/// `parse_main_tier_contents`'s error branch (`analyze_word_error`). Inline
/// input (not a new `.cha`), matching the established migration-test shape.
const MALFORMED_BRACKET: &str = "@UTF8\n@Begin\n*CHI:\tone [x foo two .\n@End\n";

/// Tag one content item by its `UtteranceContent` variant for sequence
/// assertions. `Word` carries its raw text so the ordering is meaningful; the
/// labeled fallback surfaces (rather than silently drops) any variant the
/// fixtures are not expected to produce.
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "an unexpected item is surfaced by its Debug form, as the comment above says"
)]
fn content_tag(item: &UtteranceContent) -> String {
    match item {
        UtteranceContent::Word(word) => format!("Word({})", word.raw_text()),
        UtteranceContent::OverlapPoint(_) => "OverlapPoint".to_string(),
        UtteranceContent::Separator(_) => "Separator".to_string(),
        other => format!("other:{other:?}"),
    }
}

/// The tagged content sequence of an utterance's main tier.
fn content_tags(utt: &Utterance) -> Vec<String> {
    utt.main.content.content.iter().map(content_tag).collect()
}

/// Guards: Overlap source retains word and marker interleaving.
/// Kind: boundary
/// Not a type: Source-bound extraction retains tree identity and lexical ranges before closed model
///   variants represent the decoded alternatives. The CA overlaps reference must decode the exact
///   four overlap points around the original two words.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [parser-findings-owned]
#[test]
fn valid_overlap_contents_parse_to_interleaved_overlap_and_word_items() {
    let input = include_str!("../../../../corpus/reference/ca/overlaps.cha");

    let observed = SourceObservation::capture(input);
    let diags = observed.parse_diagnostics();

    assert!(
        diags.is_empty(),
        "valid overlaps file must produce zero diagnostics, got: {diags:?}"
    );

    // First utterance is `*SPK:\t⌈ one ⌉ ⌈2 two ⌉2 .`: the contents are the
    // interleaved overlap points and words (the trailing `.` is the terminator,
    // which lives in `utterance_end`, not in `contents`).
    let first = observed
        .model()
        .utterances()
        .next()
        .expect("first utterance");
    assert_eq!(first.main.speaker.as_str(), "SPK");
    assert_eq!(
        content_tags(first),
        vec![
            "OverlapPoint",
            "Word(one)",
            "OverlapPoint",
            "OverlapPoint",
            "Word(two)",
            "OverlapPoint",
        ],
        "overlap utterance must interleave OverlapPoint and Word content items"
    );
}

/// Guards: Intonation source retains its standalone trailing separator.
/// Kind: boundary
/// Not a type: Source-bound extraction retains tree identity and lexical ranges before closed model
///   variants represent the decoded alternatives. The first SPK utterance in the CA intonation
///   reference must retain three original words followed by a separator.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [parser-findings-owned]
#[test]
fn valid_intonation_contents_carry_trailing_separator_item() {
    let input = include_str!("../../../../corpus/reference/ca/intonation.cha");

    let observed = SourceObservation::capture(input);
    let diags = observed.parse_diagnostics();

    assert!(
        diags.is_empty(),
        "valid intonation file must produce zero diagnostics, got: {diags:?}"
    );

    // First utterance is `*SPK:\trising to high ⇗`: three words followed by a
    // standalone `rising_to_high` CA marker, which the grammar wraps in a
    // `separator` node -> a `Separator` content item.
    let first = observed
        .model()
        .utterances()
        .next()
        .expect("first utterance");
    assert_eq!(first.main.speaker.as_str(), "SPK");
    assert_eq!(
        content_tags(first),
        vec!["Word(rising)", "Word(to)", "Word(high)", "Separator"],
        "intonation utterance must end with a standalone Separator content item"
    );
}

/// Guards: Bracket recovery retains surrounding words and the diagnostic extent.
/// Kind: boundary
/// Not a type: Source-bound extraction retains tree identity and lexical ranges before closed model
///   variants represent the decoded alternatives. The raw stray opening bracket must report one
///   E316 at bytes twenty-two through twenty-four while preserving all four surrounding words.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [parser-findings-owned]
#[test]
fn malformed_bracket_fragment_preserves_the_structural_recovery_span() {
    let observed = SourceObservation::capture(MALFORMED_BRACKET);
    let diags = observed.diagnostic_records();

    // Exactly one diagnostic at the actual ERROR span. A bracket-like prefix
    // cannot establish a typed annotation or require text-based classification.
    assert_eq!(
        diags,
        vec![(
            "E316".to_string(),
            22,
            24,
            "Unparsable content: '['".to_string(),
        )],
        "malformed bracket fragment must emit exactly one E316 at span (22..24)"
    );

    // The surrounding words still parse into the model: the ERROR fragment does
    // not abort the contents walk, and is itself kept as written, as the
    // model's unreadable item.
    let first = observed.single_utterance();
    assert_eq!(first.main.speaker.as_str(), "CHI");
    assert_eq!(
        content_tags(first),
        vec![
            "Word(one)",
            "other:Unreadable(UnreadableContent { text: \"[\", location: Located(Span { start: 23, end: 24 }) })",
            "Word(x)",
            "Word(foo)",
            "Word(two)"
        ],
        "the four words around the stray bracket fragment must all parse, and the fragment is kept"
    );
}

/// Guards: A stretch Tree-sitter's recovery leaves beside the tier body's contents, not in a
///   content position (`@ three` after `two`), is kept as the model's unreadable item after the
///   contents, so writing the model back keeps the author's bytes; it was reported as
///   E316 and dropped from the model until 2026-11-26.
/// Kind: boundary
/// Not a type: where the native recovery places the ERROR (a displaced tier-body child) is the
///   pinned grammar's behavior on these bytes; the content-carrier split already makes a dropped
///   stretch unrepresentable once it arrives, and this pins that it arrives there.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [parser-findings-owned]
#[test]
fn a_stretch_beside_the_tier_contents_is_kept_after_them() {
    let observed = SourceObservation::capture("@UTF8\n@Begin\n*CHI:\tone two@ three .\n@End\n");
    assert_eq!(
        content_tags(observed.single_utterance()),
        vec![
            "Word(one)",
            "Word(two)",
            "other:Unreadable(UnreadableContent { text: \"@ three\", location: Located(Span { start: 26, end: 33 }) })",
        ],
    );
}
