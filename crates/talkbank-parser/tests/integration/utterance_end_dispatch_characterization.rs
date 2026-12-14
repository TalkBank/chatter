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
//! Characterization tests for the utterance-END tail dispatch as it is migrated
//! onto the generated `GrammarTraversal::extract_utterance_end` visitor (Task 3d
//! of the visitor-driven parser migration).
//!
//! Since the lenient main-tier grammar (2026-12-09) the terminator, postcodes
//! and bullet are ordinary items of `contents`, attached and ordered by the
//! typed pass, and `utterance_end` is only the newline. The observable contract
//! these tests pin did not change, which is why they still pass unchanged.
//!
//! These tests pin the OBSERVABLE behavior of the utterance ending at the real
//! parser boundary (`parse_chat_file_streaming` -> `ChatFile` + collected
//! diagnostics). The ending is now read as ordinary items of `contents` by the
//! typed pass (`main_tier/content/attach.rs`) and `utterance_end` is only the
//! newline; the tests are kept unchanged because they pin the model contract,
//! not the tree slots: the terminator, the postcodes, the trailing media bullet,
//! and the ONE reachable recovery diagnostic (E360 `InvalidMediaBullet` on a
//! malformed bullet) must not change for any reachable input.
//!
//! Both expectation sets below were captured by RUNNING the pre-migration parser
//! (HEAD `b0a1735`), not guessed:
//!
//! - A valid `*CHI:` line carrying a period terminator, a `[+ trn]` postcode, and a
//!   valid `·0_1000·` media bullet parses to one utterance with that terminator,
//!   that postcode, and that bullet, with ZERO diagnostics. This exercises the
//!   `Present(TerminatorChoice::Period)` arm, the `final_codes` postcode arm, and
//!   the `bullet` `Some(timestamps)` arm together.
//! - A `*CHI:` line whose trailing bullet is the deprecated `·N_N-·` skip marker
//!   (grammar-rejected on the trailing `-`) still parses the period terminator, but
//!   drops the bullet and emits EXACTLY ONE E360 at the bullet's byte span. This
//!   exercises the `bullet` `None` arm, whose E360 the migration must reproduce
//!   byte-identically. Note there is NO separate whole-tree-backstop diagnostic on
//!   this input: E360 is the single reachable diagnostic.

use talkbank_model::model::Terminator;

use crate::common::SourceObservation;

/// A valid line with all three utterance-end adjuncts: `.` terminator, `[+ trn]`
/// postcode, and a `·0_1000·` media bullet (the `·` is the 0x15 time-bullet
/// delimiter). Header scaffolding keeps the streaming parser happy.
const VALID_END: &str = "@UTF8\n@Begin\n*CHI:\thello . [+ trn] \u{15}0_1000\u{15}\n@End\n";

/// Same shape, but the bullet is the deprecated `·N_N-·` skip marker: the grammar
/// reports an ERROR on the trailing `-`, so `parse_bullet_node_timestamps` returns
/// `Err(BulletRejection::ContainsRecoveryNode)` and the decode emits E360
/// `InvalidMediaBullet`.
const MALFORMED_BULLET: &str = "@UTF8\n@Begin\n*CHI:\thello . \u{15}123_456-\u{15}\n@End\n";

/// Guards: Utterance ending source retains terminator postcode and bullet payloads.
/// Kind: boundary
/// Not a type: Source-bound extraction retains tree identity and lexical ranges before closed model
///   variants represent the decoded alternatives. The raw period trn postcode and
///   zero-to-one-thousand bullet must retain their exact document spans and timing values.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [parser-findings-owned]
#[test]
fn valid_terminator_postcode_bullet_unchanged() {
    let observed = SourceObservation::capture(VALID_END);
    let diags = observed.parse_diagnostics();

    assert!(
        diags.is_empty(),
        "a valid terminator + postcode + bullet line must emit zero diagnostics, got: {diags:?}"
    );
    let content = &observed.single_utterance().main.content;

    // Period terminator at the captured span (25..26).
    match content.ending.terminator() {
        Some(Terminator::Period { location: span }) => {
            assert_eq!(
                (
                    span.span().expect("located").start(),
                    span.span().expect("located").end()
                ),
                (25, 26),
                "period terminator span must be preserved"
            );
        }
        other => panic!("expected a Period terminator, got: {other:?}"),
    }

    // One `[+ trn]` postcode.
    assert_eq!(content.ending.postcodes().len(), 1, "exactly one postcode");
    assert_eq!(
        content.ending.postcodes()[0]
            .text()
            .expect("admitted postcode"),
        "trn",
        "postcode text must be preserved"
    );

    // Valid media bullet `·0_1000·` at the captured span (35..43).
    let bullet = content
        .bullet
        .as_ref()
        .and_then(talkbank_model::BulletState::as_parsed)
        .expect("valid media bullet must be attached");
    assert_eq!(
        (bullet.timing.start_ms, bullet.timing.end_ms),
        (0, 1000),
        "bullet timestamps must be preserved"
    );
    assert_eq!(
        bullet.location.span().expect("located").to_range(),
        35..43,
        "bullet span must be preserved"
    );
}

/// Guards: Malformed ending bullets remain explicit unparsed recovery.
/// Kind: boundary
/// Not a type: Source-bound extraction retains tree identity and lexical ranges before closed model
///   variants represent the decoded alternatives. The bad bullet bytes must report one E360 over
///   bytes twenty-seven through thirty-seven while preserving the preceding period.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [parser-findings-owned]
#[test]
fn malformed_bullet_emits_exact_e360() {
    let observed = SourceObservation::capture(MALFORMED_BULLET);
    let diags = observed.diagnostic_records();

    // EXACTLY one diagnostic: E360 at the bullet's byte span (27..37). There is
    // NO additional whole-tree-backstop diagnostic on this input. The CODE and
    // the SPAN are what this test captured from the pre-migration parser and
    // both are unchanged.
    //
    // THE MESSAGE CHANGED DELIBERATELY on 2026-09-08, and this expectation was
    // updated rather than the behaviour reverted. What it used to say was
    // "grammar rejected '...'. Legal form: ·START_END· with numeric timestamps
    // only", one sentence covering four different reasons the bullet could not
    // be read, and it was FALSE for the reason a second input reaches: a bullet
    // of twenty-digit timestamps is one the grammar ACCEPTED, whose timestamps
    // ARE numeric, and which fails only when the digits are read as a `u64`.
    // `parse_bullet_node_timestamps` now returns a `BulletRejection` saying
    // which route it took, and the message is composed from it, so no single
    // sentence has to be true of four cases. This input takes the
    // `ContainsRecoveryNode` route, whose sentence is the legal form.
    let expected_message = "Invalid media bullet: legal form is \u{b7}START_END\u{b7}, two millisecond integers and nothing else".to_string();
    assert_eq!(
        diags,
        vec![("E360".to_string(), 27, 37, expected_message)],
        "malformed bullet must emit exactly one E360 at span (27..37)"
    );

    let content = &observed.single_utterance().main.content;

    // The period terminator is still parsed (terminator decode is independent of
    // the malformed bullet).
    assert!(
        matches!(content.ending.terminator(), Some(Terminator::Period { .. })),
        "period terminator must still be parsed, got: {:?}",
        content.ending.terminator()
    );

    // The malformed source occupies the terminal slot without numeric timing.
    assert!(
        content.ending.postcodes().is_empty(),
        "no postcodes on this line"
    );
    assert!(
        matches!(
            content.bullet,
            Some(talkbank_model::BulletState::Unparsed { .. })
        ),
        "malformed source must remain explicit recovery"
    );
}
