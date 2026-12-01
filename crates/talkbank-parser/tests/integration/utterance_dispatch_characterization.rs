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
//! Characterization tests for the utterance-level dispatch as it is migrated
//! onto the generated `GrammarTraversal::extract_utterance` visitor (Task 3a of
//! the visitor-driven parser migration).
//!
//! These tests pin the OBSERVABLE behavior of `parse_utterance_node` at the real
//! parser boundary (`parse_chat_file_streaming` -> `ChatFile` + collected
//! diagnostics + per-utterance `ParseHealth`). Task 3a replaces the hand-walked
//! `for utt_child in utt_node.children()` / `match child.kind()` dispatch with
//! `extract_utterance` + exhaustive `NodeSlot` dispatch over the `child_0`
//! (`main_tier`) and `child_1` (`dependent_tier` repeat) slots, but it is
//! behavior-preserving: the model, the recovery diagnostics, and the parse-health
//! taint must not change for any reachable input.
//!
//! Both expectation sets below were captured by RUNNING the pre-migration parser
//! (HEAD `acd466e`), not guessed:
//!
//! - A valid two-speaker file WITH `%mor` + `%gra` dependent tiers parses to two
//!   utterances, each carrying both dependent tiers, with zero diagnostics and a
//!   `Clean` parse-health. This exercises the `Present(main_tier)` arm followed by
//!   the `Present(dependent_tier)` repeat arm in document order.
//!
//!   It no longer pins the BUILD ORDER. `UtteranceUnderConstruction` does:
//!   `build_main_tier_from_node` is its sole producer and
//!   `attach_dependent_tier_child` its sole consumer, so attaching a dependent
//!   tier before the main tier exists has no signature to travel through. What
//!   survives here is the OUTCOME on a real file, which no type reaches.
//! - A `*CHI:` utterance with a structurally well-formed but semantically invalid
//!   `%gra:\t0|0|ROOT` line produces exactly one E709 diagnostic at the exact
//!   span, still attaches the `%gra` tier to the already-built main tier, and
//!   taints ONLY the `Gra` alignment domain (Main stays clean). This exercises
//!   the dependent-tier Present arm's internal error-check + taint.
//!
//!   The `utterance_builder.take()` this used to name is gone: the utterance
//!   travels in and out of the attach by value, so there is no window in which
//!   it exists only inside the call and an early return could drop it.

use talkbank_model::model::{ParseHealthState, ParseHealthTier};

use crate::common::SourceObservation;

/// A `*CHI:` utterance whose `%gra` line is structurally valid but uses the
/// illegal grammatical index `0` (relations are 1-indexed). Tree-sitter parses
/// this as a `Present` `gra_dependent_tier`; `parse_and_attach_dependent_tier`
/// reports E709 and the dependent-tier branch taints the `Gra` domain. Reuses the
/// existing parse-health-recovery suite shape (inline input, not a new `.cha`).
const MALFORMED_GRA: &str = "@UTF8\n@Begin\n*CHI:\thello .\n%gra:\t0|0|ROOT\n@End\n";

/// Guards: Valid utterance dispatch retains attached dependent tiers and clean health.
/// Kind: boundary
/// Not a type: Source-bound extraction retains tree identity and lexical ranges before closed model
///   variants represent the decoded alternatives. The mor-gra reference must produce CHI then MOT
///   each with actual MOR and GRA tiers and clean parser health.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [parser-findings-owned]
#[test]
fn valid_utterances_with_dependent_tiers_parse_to_expected_model() {
    // Read the real reference fixture (no ad-hoc `.cha`): two valid utterances,
    // each with a `%mor` and a `%gra` dependent tier.
    let input = include_str!("../../../../corpus/reference/tiers/mor-gra.cha");

    let observed = SourceObservation::capture(input);
    let diags = observed.parse_diagnostics();

    assert!(
        diags.is_empty(),
        "valid mor/gra file must produce zero diagnostics, got: {diags:?}"
    );

    let mut utterances = observed.model().utterances();
    for speaker in ["CHI", "MOT"] {
        let utt = utterances.next().expect("authored utterance");
        assert_eq!(utt.main.speaker.as_str(), speaker);
        assert_eq!(
            utt.dependent_tiers.len(),
            2,
            "each utterance must carry both dependent tiers (%mor, %gra)"
        );
        assert!(utt.mor_tier().is_some(), "%mor tier must be attached");
        assert!(utt.gra_tier().is_some(), "valid %gra tier must be attached");
        assert!(
            matches!(utt.parse_health(), ParseHealthState::Clean),
            "a valid utterance must have a clean parse-health, got: {:?}",
            utt.parse_health()
        );
    }
    assert!(
        utterances.next().is_none(),
        "exactly two authored utterances"
    );
}

/// Guards: Rejected grammar relations preserve raw source and localized health withdrawal.
/// Kind: boundary
/// Not a type: Source-bound extraction retains tree identity and lexical ranges before closed model
///   variants represent the decoded alternatives. The zero-index GRA input must report one E709
///   over bytes thirty-three through forty-one retain UnparsedGra and leave main-tier trust intact.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [parser-findings-owned]
#[test]
fn malformed_gra_emits_exact_diagnostic_and_taints_only_gra() {
    let observed = SourceObservation::capture(MALFORMED_GRA);
    let diags = observed.diagnostic_records();

    // EXACTLY one diagnostic, captured from the pre-migration parser: E709 at the
    // `0|0|ROOT` span, reported by `parse_and_attach_dependent_tier`.
    assert_eq!(
        diags,
        vec![(
            "E709".to_string(),
            33,
            41,
            "Index cannot be 0 (indices are 1-indexed)".to_string(),
        )],
        "malformed %gra must emit exactly one E709 at span (33..41)"
    );

    let utt = observed.single_utterance();
    assert_eq!(utt.main.speaker.as_str(), "CHI");

    // The %gra tier is attached to the main tier that was built FIRST: this pins
    // the build-order invariant (main tier before dependent-tier attach).
    assert_eq!(
        utt.dependent_tiers.len(),
        1,
        "the malformed %gra tier is still attached to the built main tier"
    );
    assert!(utt.gra_tier().is_none(), "no parsed graph for rejected GRA");
    let talkbank_model::DependentTier::UnparsedGra(raw) = &utt.dependent_tiers[0].tier else {
        panic!("raw grammar recovery required");
    };
    let span = raw.location().span().expect("source range");
    assert_eq!(raw.source(), &MALFORMED_GRA[span.start()..span.end()]);

    // Parse-health: the dependent-tier branch taints ONLY the Gra alignment
    // domain; the main tier stays clean.
    let ParseHealthState::Tainted(health) = &utt.parse_health() else {
        panic!(
            "malformed %gra must taint parse-health, got: {:?}",
            utt.parse_health()
        );
    };
    assert!(
        health.is_tier_clean(ParseHealthTier::Main),
        "main tier must remain clean for a malformed dependent tier"
    );
    assert!(
        health.is_tier_tainted(ParseHealthTier::Gra),
        "malformed %gra must taint the Gra alignment domain"
    );
}
