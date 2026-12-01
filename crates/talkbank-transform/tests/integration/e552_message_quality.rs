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

//! E552 diagnostic quality: the message must name WHERE the timing evidence
//! was found and offer the remedy that matches it.
//!
//! Field report (2026-07-07): a transcript with `@Media: ..., unlinked` and an
//! erroneously present `%wor` tier produced "the transcript has timing
//! bullets; remove `unlinked` ... (the media is in fact linked)". The user
//! could see no bullets (they were invisible control characters inside %wor),
//! and the advice was wrong for the actual problem (the stale %wor tier should
//! go, not the `unlinked` qualifier). Real CLAN CHECK 124 does not fire on
//! %wor-only timing (grounded 2026-07-07), so this case is chatter-stricter
//! modernization and its message must carry the explanation on its own.
//!
//! Run with: `cargo test -p talkbank-transform --test e552_message_quality`

use std::fs;
use std::path::PathBuf;

use talkbank_model::{ParseError, ParseValidateOptions};
use talkbank_transform::{PipelineError, parse_and_validate};

/// The admitted runtime checkout.
fn workspace_root() -> PathBuf {
    talkbank_repo::root()
        .expect("runtime chatter checkout")
        .as_path()
        .to_owned()
}

/// Validation errors for CHAT content, raw from `parse_and_validate`.
fn errors_for_content(content: &str) -> Vec<ParseError> {
    // `%wor` timing evidence is read from the typed tier itself. Alignment is
    // deliberately disabled here so this command-boundary test pins that the
    // E552 verdict cannot depend on optional correspondence metadata.
    let options = ParseValidateOptions::default().with_validation();
    match parse_and_validate(content, options) {
        Err(PipelineError::Validation(errors)) => errors,
        Err(PipelineError::Parse(parse_errors)) => parse_errors.errors,
        other => panic!("expected validation errors, got {other:?}"),
    }
}

/// Validation errors for a committed fixture, raw from `parse_and_validate`.
fn errors_for(rel_fixture: &str) -> Vec<ParseError> {
    let fixture = workspace_root().join(rel_fixture);
    let content = fs::read_to_string(&fixture)
        .unwrap_or_else(|e| panic!("read fixture {}: {e}", fixture.display()));
    errors_for_content(&content)
}

fn only_e552_message(errors: &[ParseError], source: &str) -> String {
    let e552: Vec<_> = errors
        .iter()
        .filter(|e| e.code.as_str() == "E552")
        .collect();
    assert_eq!(
        e552.len(),
        1,
        "expected exactly one E552 from {source}, got: {:?}",
        errors.iter().map(|e| e.code.as_str()).collect::<Vec<_>>()
    );
    e552[0].message.clone()
}

fn e552_message(rel_fixture: &str) -> String {
    let errors = errors_for(rel_fixture);
    only_e552_message(&errors, rel_fixture)
}

// Test concurrency talkbank-transform-e552-message-quality-isolation: fixture reads and finding
// batches are local and immutable without environment edits or GUI resources.

// Test state talkbank-transform-e552-message-quality-state: each control reads one committed
// diagnostic fixture through the existing checkout-root helper and observes its actual
// parsed/validated message.

/// %wor-only timing: the message must say the evidence lives in the %wor tier
/// and offer BOTH remedies (the stale-%wor one first, since a user who sees no
/// bullets needs to be told where they are).
/// Guards: WOR-only timing advice names its actual evidence and both remedies.
/// Kind: policy
/// Not a type: The parsed/validated diagnostic carries the actual timing evidence before
///   user-facing remedy selection. A timing proof does not establish acoustic linkage or select
///   advice wording by itself. The supplied E552 WOR fixture must name the WOR tier and removal
///   options without asserting definitive media linkage.
/// State: [talkbank-transform-e552-message-quality-state]
/// Concurrency: [talkbank-transform-e552-message-quality-isolation]
#[test]
fn wor_only_timing_message_names_the_wor_tier_and_both_remedies() {
    let msg = e552_message("spec/rules/E552/bullet-on-wor-tier.cha");
    assert!(
        msg.contains("%wor"),
        "message must name the %wor tier as the timing evidence, got: {msg}"
    );
    assert!(
        msg.contains("remove `unlinked`") && msg.contains("%wor tier"),
        "message must offer both remedies (remove `unlinked` OR remove the stale %wor tier), got: {msg}"
    );
    assert!(
        !msg.contains("the media is in fact linked"),
        "must not assert the media is definitely linked when only %wor carries timing, got: {msg}"
    );
}

/// Main-tier bullets: the classic CHECK-124 case keeps its direct advice.
/// Guards: Main-tier timing retains the remove-unlinked remedy.
/// Kind: policy
/// Not a type: The parsed/validated diagnostic carries the actual timing evidence before
///   user-facing remedy selection. A timing proof does not establish acoustic linkage or select
///   advice wording by itself. The supplied main-bullet parity fixture's E552 message must retain
///   the explicit remove-unlinked advice.
/// State: [talkbank-transform-e552-message-quality-state]
/// Concurrency: [talkbank-transform-e552-message-quality-isolation]
#[test]
fn main_bullet_timing_message_keeps_remove_unlinked_advice() {
    let msg = e552_message(
        "crates/talkbank-parser-tests/tests/check_parity/fixtures/CHECK_124_media_unlinked_with_bullet.cha",
    );
    assert!(
        msg.contains("remove `unlinked`"),
        "main-bullet case keeps the remove-unlinked advice, got: {msg}"
    );
}
