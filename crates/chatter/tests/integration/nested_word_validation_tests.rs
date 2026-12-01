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

//! Word-level validation must reach words nested inside groups, end to end
//! through native source admission, with a representative CLI contract.
//!
//! # The defect these pin
//!
//! Main-tier word validation iterated the utterance's content items FLATLY
//! and matched only `Word`, `AnnotatedWord`, and `ReplacedWord`, with a
//! `_ => {}` catch-all swallowing every container. So a word inside a
//! retrace, a reformulation, or an angle group was never validated at all:
//! not for digits, not for illegal characters, not for anything.
//!
//! The identical token was therefore rejected outside a group and accepted
//! inside one. `hello3 dog .` was invalid (E220); `hello3 [/] hello dog .`
//! was valid. That held on every chatter release up to this fix, so E220 had
//! the hole for as long as the rule has existed.
//!
//! This is exactly the failure mode the repository's own design rules name:
//! exhaustive matches over `UtteranceContent` with no `_ =>` catch-all that
//! discards content, and traversal through the shared recursive `walk_words`
//! walker rather than flat index iteration.
//!
//! # What these tests are worth
//!
//! Digits (`E220`) are used as the probe because that rule is old, simple,
//! and independent of anything added recently: if a nested word is validated
//! at all, E220 fires. The prefix-marker rule is probed too, so the same
//! guarantee is pinned for a language-gated check added later.

use talkbank_parser_tests::test_error::TestError;

/// Build a one-utterance English file with the given main-tier content.
fn chat_file(words: &str) -> String {
    format!(
        "@UTF8\n\
         @Begin\n\
         @Languages:\teng\n\
         @Participants:\tCHI Target_Child\n\
         @ID:\teng|corpus|CHI|3;00.00|male|||Target_Child|||\n\
         *CHI:\t{words} .\n\
         @End\n",
    )
}

// Test concurrency chatter-nested-word-validation-tests-isolation: models and collectors are
// local; the CLI control uses its isolated command environment.

// Test state chatter-nested-word-validation-tests-state: six cases are in-memory; the flat control
// alone owns a temporary source and actual CLI process.

/// Baseline: the defect is about NESTING, so the un-nested case must already
/// be rejected. If this ever fails, the probe rule itself has changed and the
/// rest of the file proves nothing.
/// Guards: CLI rejects a digit-bearing lexical control with E220
/// Kind: journey
/// Not a type: CompletedDiagnostics carries one native parse/review and the closed Verdict requires
///   the intended error code; exhaustive recursive content traversal is shared. The actual process
///   must render the semantic finding and failed-file count.
/// State: [chatter-nested-word-validation-tests-state]
/// Concurrency: [chatter-nested-word-validation-tests-isolation]
#[test]
fn a_digit_bearing_word_is_rejected_when_it_stands_alone() -> Result<(), TestError> {
    crate::common::assert_validation(
        "flat.cha",
        &chat_file("hello3 dog"),
        crate::common::Verdict::Rejected(talkbank_model::ErrorCode::IllegalDigits),
    )
}

/// Guards: retrace nesting preserves E220 on its contained word
/// Kind: boundary
/// Not a type: CompletedDiagnostics carries one native parse/review and the closed Verdict requires
///   the intended error code; exhaustive recursive content traversal is shared. Raw retrace syntax
///   must reach the recursive word checker.
/// State: [chatter-nested-word-validation-tests-state]
/// Concurrency: [chatter-nested-word-validation-tests-isolation]
#[test]
fn a_digit_bearing_word_is_rejected_inside_a_retrace() -> Result<(), TestError> {
    crate::common::assert_source_validation(
        "retrace.cha",
        &chat_file("hello3 [/] hello dog"),
        crate::common::Verdict::Rejected(talkbank_model::ErrorCode::IllegalDigits),
    )
}

/// Guards: reformulation nesting preserves E220 on its contained word
/// Kind: boundary
/// Not a type: CompletedDiagnostics carries one native parse/review and the closed Verdict requires
///   the intended error code; exhaustive recursive content traversal is shared. Distinct
///   reformulation bytes must lower into the recursive traversal.
/// State: [chatter-nested-word-validation-tests-state]
/// Concurrency: [chatter-nested-word-validation-tests-isolation]
#[test]
fn a_digit_bearing_word_is_rejected_inside_a_reformulation() -> Result<(), TestError> {
    crate::common::assert_source_validation(
        "reformulation.cha",
        &chat_file("hello3 [//] hello dog"),
        crate::common::Verdict::Rejected(talkbank_model::ErrorCode::IllegalDigits),
    )
}

/// Guards: angle-group nesting preserves E220 on its contained word
/// Kind: boundary
/// Not a type: CompletedDiagnostics carries one native parse/review and the closed Verdict requires
///   the intended error code; exhaustive recursive content traversal is shared. Grouping bytes must
///   not hide illegal lexical digits.
/// State: [chatter-nested-word-validation-tests-state]
/// Concurrency: [chatter-nested-word-validation-tests-isolation]
#[test]
fn a_digit_bearing_word_is_rejected_inside_an_angle_group() -> Result<(), TestError> {
    crate::common::assert_source_validation(
        "group.cha",
        &chat_file("<hello3 there> [/] hello there dog"),
        crate::common::Verdict::Rejected(talkbank_model::ErrorCode::IllegalDigits),
    )
}

/// The prefix-marker rule gets the same guarantee, so a language-gated check
/// added after the walker fix cannot regress back to flat iteration.
/// Guards: nested prefix-marker word retains its language restriction
/// Kind: boundary
/// Not a type: CompletedDiagnostics carries one native parse/review and the closed Verdict requires
///   the intended error code; exhaustive recursive content traversal is shared. Raw sun# syntax in
///   an English retrace must still select E762.
/// State: [chatter-nested-word-validation-tests-state]
/// Concurrency: [chatter-nested-word-validation-tests-isolation]
#[test]
fn a_prefix_marker_word_is_rejected_inside_a_retrace() -> Result<(), TestError> {
    crate::common::assert_source_validation(
        "marker_retrace.cha",
        &chat_file("sun# [/] sun dog"),
        crate::common::Verdict::Rejected(talkbank_model::ErrorCode::PrefixMarkerLanguageNotAllowed),
    )
}

/// Control: nesting must not make a LEGAL word illegal.
///
/// Without this, "validate everything nested" could be satisfied by a rule
/// that simply rejects nested content, and the suite would not notice.
/// Guards: a legal retraced word stays accepted
/// Kind: boundary
/// Not a type: CompletedDiagnostics carries one native parse/review and the closed Verdict requires
///   the intended error code; exhaustive recursive content traversal is shared. The checker must
///   distinguish valid recursive content from the rejected control.
/// State: [chatter-nested-word-validation-tests-state]
/// Concurrency: [chatter-nested-word-validation-tests-isolation]
#[test]
fn a_legal_word_stays_legal_inside_a_retrace() -> Result<(), TestError> {
    crate::common::assert_source_validation(
        "legal_retrace.cha",
        &chat_file("hello [/] hello dog"),
        crate::common::Verdict::Valid,
    )
}

/// Control: a legal word inside an angle group stays legal.
/// Guards: legal grouped words stay accepted
/// Kind: boundary
/// Not a type: CompletedDiagnostics carries one native parse/review and the closed Verdict requires
///   the intended error code; exhaustive recursive content traversal is shared. Legal group bytes
///   must not be rejected merely for nesting.
/// State: [chatter-nested-word-validation-tests-state]
/// Concurrency: [chatter-nested-word-validation-tests-isolation]
#[test]
fn a_legal_word_stays_legal_inside_an_angle_group() -> Result<(), TestError> {
    crate::common::assert_source_validation(
        "legal_group.cha",
        &chat_file("<hello there> [/] hello there dog"),
        crate::common::Verdict::Valid,
    )
}
