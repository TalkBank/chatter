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

//! Where a retrace marker sits among its sibling annotations, end to end
//! through the CLI.
//!
//! A content item followed by a run of scoped markers is a LEFT-ASSOCIATIVE
//! CHAIN: each marker scopes over everything to its left. So
//!
//! ```text
//! dog [* p:w] [/] dog     the error is on the abandoned attempt
//! dog [/] [* p:w] dog     the error is on the retrace
//! ```
//!
//! are different claims, and a writer that turns the first into the second has
//! changed what the transcriber said.
//!
//! **Why these are CLI tests and not unit tests.** The defect is invisible at
//! every level below the byte stream: `chatter validate` calls both lines
//! valid, `validate --roundtrip` reports zero failures because roundtrip tests
//! idempotence of `serialize(parse(·))` rather than fidelity to the input, and
//! `SemanticEq` holds because the two orderings produce the IDENTICAL model.
//! Only comparing written bytes against source bytes can see it, so that is
//! what these tests do.
//!
//! Grounding: 12,226 places in the corpora write an annotation immediately
//! before a retrace marker, dominated by `[* code]` error codes. Design note:
//! `docs/design/2026-08-07-retrace-model-and-the-lost-marker-position.md`.

use crate::common::Verdict;
use std::fs;
use talkbank_model::ErrorCode;
use talkbank_parser_tests::test_error::TestError;
use tempfile::tempdir;

/// Build a one-utterance English file whose main tier is exactly `words`.
fn chat_file(words: &str) -> String {
    format!(
        "@UTF8\n\
         @Begin\n\
         @Languages:\teng\n\
         @Participants:\tCHI Target_Child\n\
         @ID:\teng|corpus|CHI|3;00.00|male|||Target_Child|||\n\
         *CHI:\t{words}\n\
         @End\n",
    )
}

/// Assert that `chatter normalize` writes the main tier back unchanged.
///
/// Byte comparison of the ONE line under test rather than of the whole file,
/// because normalize legitimately touches headers and a whole-file diff would
/// fail for reasons that have nothing to do with marker order.
fn assert_main_tier_preserved(name: &str, words: &str) -> Result<(), TestError> {
    let dir = tempdir()?;
    let path = dir.path().join(name);
    fs::write(&path, chat_file(words))?;

    let output = crate::common::chatter_cmd()
        .arg("format")
        .arg(&path)
        .output()?;
    crate::common::assert_success(&output, "format source with retrace marker");
    let written = std::str::from_utf8(&output.stdout).expect("formatter emits UTF-8");
    let main_tier = written
        .lines()
        .find(|line| line.starts_with("*CHI:"))
        .map(|line| line.trim_start_matches("*CHI:\t").to_owned());

    assert_eq!(
        main_tier.as_deref(),
        Some(words),
        "normalize rewrote the main tier of {name}"
    );
    Ok(())
}

/// Assert the source policy verdict on a one-utterance file of `words`.
///
/// Source-only policies consume one completed parser/validator observation.
/// The separate formatting journeys retain actual saved-byte contracts.
fn assert_validation(name: &str, words: &str, expected: Verdict) -> Result<(), TestError> {
    crate::common::assert_source_validation(name, &chat_file(words), expected)
}

// ---------------------------------------------------------------------------
// Order across the marker must survive a write
// ---------------------------------------------------------------------------

// Test concurrency chatter-retrace-marker-order-tests-isolation: every invocation has a unique
// temporary file path and local child output. The shared helper retains one admitted program and
// distinct cache path keys.

// Test state chatter-retrace-marker-order-tests-state: each journey needs one temporary CHAT
// source and a real formatting child to compare the actual user-facing output bytes with authored
// marker order.

/// The dominant attested shape: an error code on the retraced material.
/// Guards: Formatting preserves an error annotation before its retrace marker.
/// Kind: journey
/// Not a type: Parsed annotation order is carried in the model through serialization. Semantic
///   equality cannot establish byte fidelity between distinct authored marker positions. Actual
///   formatter stdout must retain dog error-code retrace dog ordering.
/// State: [chatter-retrace-marker-order-tests-state]
/// Concurrency: [chatter-retrace-marker-order-tests-isolation]
#[test]
fn an_error_code_before_the_marker_stays_before_it() -> Result<(), TestError> {
    assert_main_tier_preserved("error_before.cha", "dog [* p:w] [/] dog .")
}

/// The mirror image, which happens to be the form the writer already emits.
/// Present so a fix that simply swapped the two orderings could not pass.
/// Guards: Formatting preserves an error annotation after its retrace marker.
/// Kind: journey
/// Not a type: Parsed annotation order is carried in the model through serialization. Semantic
///   equality cannot establish byte fidelity between distinct authored marker positions. Actual
///   formatter stdout must retain dog retrace error-code dog ordering as the opposite control.
/// State: [chatter-retrace-marker-order-tests-state]
/// Concurrency: [chatter-retrace-marker-order-tests-isolation]
#[test]
fn an_error_code_after_the_marker_stays_after_it() -> Result<(), TestError> {
    assert_main_tier_preserved("error_after.cha", "dog [/] [* p:w] dog .")
}

/// A rare shape that does occur in real transcripts, kept as a fixture so
/// real data has a named regression guard.
/// Guards: Formatting preserves a percent comment before reformulation.
/// Kind: journey
/// Not a type: Parsed annotation order is carried in the model through serialization. Semantic
///   equality cannot establish byte fidelity between distinct authored marker positions. Actual
///   formatter stdout must retain the pause-comment marker order on the then and line.
/// State: [chatter-retrace-marker-order-tests-state]
/// Concurrency: [chatter-retrace-marker-order-tests-isolation]
#[test]
fn a_percent_comment_before_the_marker_stays_before_it() -> Result<(), TestError> {
    assert_main_tier_preserved("percent_before.cha", "then [% pause] [//] and .")
}

/// An overlap marker is a claim about WHICH stretch overlapped, so moving it
/// across the retrace marker changes a timing assertion rather than a label.
/// Guards: Formatting preserves overlap scope before reformulation.
/// Kind: journey
/// Not a type: Parsed annotation order is carried in the model through serialization. Semantic
///   equality cannot establish byte fidelity between distinct authored marker positions. Actual
///   formatter stdout must retain the overlap annotation before the retrace marker.
/// State: [chatter-retrace-marker-order-tests-state]
/// Concurrency: [chatter-retrace-marker-order-tests-isolation]
#[test]
fn an_overlap_marker_before_the_marker_stays_before_it() -> Result<(), TestError> {
    assert_main_tier_preserved("overlap_before.cha", "then [<] [//] and .")
}

/// Group form, to pin that the rule is about the marker sequence and not about
/// whether the retraced material was bracketed.
/// Guards: Formatting preserves a group error annotation before retrace.
/// Kind: journey
/// Not a type: Parsed annotation order is carried in the model through serialization. Semantic
///   equality cannot establish byte fidelity between distinct authored marker positions. Actual
///   formatter stdout must retain the grouped dog error-code and retrace sequence.
/// State: [chatter-retrace-marker-order-tests-state]
/// Concurrency: [chatter-retrace-marker-order-tests-isolation]
#[test]
fn an_error_code_before_a_group_marker_stays_before_it() -> Result<(), TestError> {
    assert_main_tier_preserved("group_before.cha", "<the dog> [* s:r] [/] the dog .")
}

// ---------------------------------------------------------------------------
// The two shapes that are errors
// ---------------------------------------------------------------------------

/// Adjacent markers do not create new material for a second retrace.
/// Guards: Adjacent retraces cannot supply lexical material to each other.
/// Kind: policy
/// Not a type: CompletedDiagnostics retains the native parse and model review. The separate
///   markers in `a [//] [/] a .` can both parse, but the second must produce RetraceWithNoMaterial.
/// State: none
/// Concurrency: none
#[test]
fn validate_rejects_two_adjacent_retrace_markers() -> Result<(), TestError> {
    assert_validation(
        "adjacent.cha",
        "a [//] [/] a .",
        Verdict::Rejected(ErrorCode::RetraceWithNoMaterial),
    )
}

/// A group containing only a retrace supplies no new material.
/// Guards: The outer marker refuses a group containing only retrace structure.
/// Kind: policy
/// Not a type: The grouped parse retains the inner retrace. The validator must distinguish its
///   previously selected `a` from words of the outer group and report RetraceWithNoMaterial.
/// State: none
/// Concurrency: none
#[test]
fn validate_rejects_a_retrace_wrapping_only_a_retrace() -> Result<(), TestError> {
    assert_validation(
        "wordless_wrapper.cha",
        "<<a> [/]> [//] b .",
        Verdict::Rejected(ErrorCode::RetraceWithNoMaterial),
    )
}

/// A retrace selects the words to its left. A bare laugh supplies none.
/// Guards: A bare event cannot supply the words required by a retrace.
/// Kind: policy
/// Not a type: CompletedDiagnostics retains the one native parse and model review. Source-only
///   policy cases consume that observation directly, while representative CLI contracts retain
///   actual exit and stream wiring. The laughs event before reformulation must produce
///   RetraceWithoutWords.
/// State: none
/// Concurrency: none
#[test]
fn validate_rejects_a_retrace_over_a_bare_event() -> Result<(), TestError> {
    assert_validation(
        "bare_event.cha",
        "&=laughs [//] lemonade .",
        Verdict::Rejected(ErrorCode::RetraceWithoutWords),
    )
}

/// Bracketing a vocalization does not make it a word.
/// Guards: Grouping an event does not create lexical retrace material.
/// Kind: policy
/// Not a type: CompletedDiagnostics retains the one native parse and model review. Source-only
///   policy cases consume that observation directly, while representative CLI contracts retain
///   actual exit and stream wiring. The grouped sigh bytes must produce RetraceWithoutWords.
/// State: none
/// Concurrency: none
#[test]
fn validate_rejects_a_retrace_over_a_grouped_event() -> Result<(), TestError> {
    assert_validation(
        "grouped_event.cha",
        "<&=sigh> [/] &=sigh ok .",
        Verdict::Rejected(ErrorCode::RetraceWithoutWords),
    )
}

/// A pause beside a vocalization still supplies no word.
/// Guards: Pause and event grouping remains wordless for retrace policy.
/// Kind: policy
/// Not a type: CompletedDiagnostics retains the one native parse and model review. Source-only
///   policy cases consume that observation directly, while representative CLI contracts retain
///   actual exit and stream wiring. The short pause plus laughs group must produce
///   RetraceWithoutWords.
/// State: none
/// Concurrency: none
#[test]
fn validate_rejects_a_retrace_over_a_pause_and_an_event() -> Result<(), TestError> {
    assert_validation(
        "pause_and_event.cha",
        "<(.) &=laughs> [//] ok .",
        Verdict::Rejected(ErrorCode::RetraceWithoutWords),
    )
}

// ---------------------------------------------------------------------------
// What must NOT be caught, and this is the point of the narrow phrasing
// ---------------------------------------------------------------------------

/// The form the CHAT maintainer proposed INSTEAD, half an hour before ruling
/// the bare event illegal: put the laugh inside material that has words, and
/// retrace that. So the rule cannot be "the retraced material contains an
/// event"; it has to be "the retraced material contains no word".
/// Guards: Actual words admit retracing despite an event inside the group.
/// Kind: policy
/// Not a type: CompletedDiagnostics retains the one native parse and model review. Source-only
///   policy cases consume that observation directly, while representative CLI contracts retain
///   actual exit and stream wiring. The floor water group with laughs preserves lexical retrace
///   material.
/// State: none
/// Concurrency: none
#[test]
fn validate_accepts_a_retrace_over_a_group_of_words_containing_an_event() -> Result<(), TestError> {
    assert_validation(
        "event_among_words.cha",
        "<the floor on the &=laughs water> [//] the floor .",
        Verdict::Valid,
    )
}

/// 205 corpus sites wrap an annotated group or a quotation, which hold their
/// words one level down. A rule testing for a DIRECT word child would reject
/// every one of them.
/// Guards: Nested annotated groups retain their lexical retrace material.
/// Kind: policy
/// Not a type: CompletedDiagnostics retains the one native parse and model review. Source-only
///   policy cases consume that observation directly, while representative CLI contracts retain
///   actual exit and stream wiring. The nested dog group with uncertainty must remain valid retrace
///   input.
/// State: none
/// Concurrency: none
#[test]
fn validate_accepts_a_retrace_whose_words_are_one_level_down() -> Result<(), TestError> {
    assert_validation(
        "words_one_level_down.cha",
        "<<the dog> [?]> [/] the dog .",
        Verdict::Valid,
    )
}

/// A retrace whose scope covers words that were themselves repeated. Ordinary
/// disfluency, 11,159 occurrences, concentrated in the aphasia and fluency
/// corpora whose subject this is. A rule reading "no `Retrace` inside a
/// `Retrace`" would invalidate every one of them.
/// Guards: An inner repetition retains words for an outer retrace.
/// Kind: policy
/// Not a type: CompletedDiagnostics retains the one native parse and model review. Source-only
///   policy cases consume that observation directly, while representative CLI contracts retain
///   actual exit and stream wiring. The repeated the piece source must remain legal inside the
///   outer reformulation.
/// State: none
/// Concurrency: none
#[test]
fn validate_accepts_a_retrace_over_words_that_were_repeated() -> Result<(), TestError> {
    assert_validation(
        "nested_with_words.cha",
        "<the [/] the piece> [//] the people .",
        Verdict::Valid,
    )
}

/// The long stutter chains that dominate aphasia transcription.
/// Guards: A chain of repeated words retains material for its outer reformulation.
/// Kind: policy
/// Not a type: CompletedDiagnostics retains the one native parse and model review. Source-only
///   policy cases consume that observation directly, while representative CLI contracts retain
///   actual exit and stream wiring. The four we repetitions followed by did exercise recursive
///   retrace counting.
/// State: none
/// Concurrency: none
#[test]
fn validate_accepts_a_long_stutter_chain() -> Result<(), TestError> {
    assert_validation(
        "stutter_chain.cha",
        "<we [/] we [/] we [/] we did> [//] when I needed to .",
        Verdict::Valid,
    )
}

/// Annotations after the marker are legal and common: 8,766 occurrences across
/// ten annotation kinds.
/// Guards: A following explanation annotation preserves legal retrace material.
/// Kind: policy
/// Not a type: CompletedDiagnostics retains the one native parse and model review. Source-only
///   policy cases consume that observation directly, while representative CLI contracts retain
///   actual exit and stream wiring. The a b group followed by retrace and gloss bytes must remain
///   valid.
/// State: none
/// Concurrency: none
#[test]
fn validate_accepts_an_annotation_after_the_marker() -> Result<(), TestError> {
    assert_validation(
        "trailing_annotation.cha",
        "<a b> [/] [= gloss] a b .",
        Verdict::Valid,
    )
}

/// A retrace over an annotated group, the bracketed form of the
/// annotation-before-marker chain. 128 occurrences as `[/] { annotated-group }`.
/// Guards: An annotated inner word group still supplies outer retrace material.
/// Kind: policy
/// Not a type: CompletedDiagnostics retains the one native parse and model review. Source-only
///   policy cases consume that observation directly, while representative CLI contracts retain
///   actual exit and stream wiring. The nested a b uncertainty group must remain a valid retrace
///   target.
/// State: none
/// Concurrency: none
#[test]
fn validate_accepts_a_retrace_over_an_annotated_group() -> Result<(), TestError> {
    assert_validation(
        "annotated_group_inside.cha",
        "<<a b> [?]> [/] a b .",
        Verdict::Valid,
    )
}

/// The rule must reach retraces nested inside phonological and sign groups.
///
/// `marker_on_marker.rs` listed `PhoGroup`/`SinGroup` as leaves ("nothing here
/// can contain a retrace"), while its sibling `detection.rs` recurses into
/// both and `convert_to_group_content` maps both into bracketed content. So a
/// marker-on-marker inside `‹...›` escaped the rule entirely.
///
/// Found by a review agent reading the two leaf-sets against each other, not by
/// any test: the same disagreement-between-twin-walkers that let
/// `AnnotatedRetrace` bypass `detection.rs` when the variant was added.
/// Guards: Phonetic grouping cannot legalize adjacent wordless retraces.
/// Kind: policy
/// Not a type: CompletedDiagnostics retains the one native parse and model review. Source-only
///   policy cases consume that observation directly, while representative CLI contracts retain
///   actual exit and stream wiring. The angle-quote a double-retrace source must report
///   RetraceWithNoMaterial.
/// State: none
/// Concurrency: none
#[test]
fn validate_rejects_a_marker_on_a_marker_inside_a_pho_group() -> Result<(), TestError> {
    assert_validation(
        "pho_group_nested.cha",
        "‹a [//] [/] a› b .",
        Verdict::Rejected(ErrorCode::RetraceWithNoMaterial),
    )
}
