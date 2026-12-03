//! Native sanity-scan admission, alias protection and typed review publication.

use crate::common::CliHarness;
use std::collections::BTreeMap;
use talkbank_parser_tests::test_error::TestError;
use talkbank_transform::adjudication::PendingKindData;
use talkbank_transform::speaker_id::{DecisionEngine, InsertedRoleSpec, SpeakerAction};
#[path = "sanity_scan_fixture.rs"]
mod fixture;
use fixture::{Alias, Missing, ProtectedInput, missing, ready};

// Test concurrency chatter-sanity-scan-tests-isolation: each test owns mutable files native
// children and observations. Alias attempts consume and return the same admitted refusal world
// before another attempt. The immutable source bytes initialize once. Native completion precedes
// all readback.

/// Guards: Native scan refuses each missing required source without claiming completion or changing
///   review bytes
/// Kind: contract
/// Not a type: PreparedScan owns actual written input bytes their directory and the isolated
///   adapter. Consuming native execution retains that same input phase in ObservedScan. Only a
///   complete Ready observation can admit typed PublishedReview after exact status and current-file
///   decoding. Alias observations retain their actual protected inputs across consuming refusal and
///   restoration.  Missing merged directory decisions file and selected transcript are three
///   distinct real filesystem admission failures. Actual status one empty stdout and complete
///   protected-file readback retain each native effect obligation.
/// State: One isolated CliHarness and one owned directory per missing-input case hold actual
///   decision and pending files. The expected missing directory decisions or transcript remain
///   outside fixture admission. Complete written snapshots are read after each child. No CHAT
///   parsing network clock or process-wide environment mutation is needed to establish these early
///   filesystem refusals.
/// Concurrency: [chatter-sanity-scan-tests-isolation]
#[test]
fn scan_missing_inputs_never_claim_complete_or_change_pending() {
    let harness = CliHarness::new().unwrap();
    for input in [Missing::Directory, Missing::Decisions, Missing::Transcript] {
        missing(&harness, input).run().missing_refusal();
    }
}
/// Guards: Actual pending destinations cannot alias either decision or transcript inputs
/// Kind: contract
/// Not a type: PreparedScan owns actual written input bytes their directory and the isolated
///   adapter. Consuming native execution retains that same input phase in ObservedScan. Only a
///   complete Ready observation can admit typed PublishedReview after exact status and current-file
///   decoding. Alias observations retain their actual protected inputs across consuming refusal and
///   restoration.  Direct and hardlink spellings for both source roles must fail native alias
///   identity admission with status one empty stdout and full input preservation after every
///   command. Filesystem inode observations remain external to the request graph.
/// State: One isolated CliHarness and owned directory retain a complete public reference transcript
///   and the exact decision source. Direct paths and two real hardlinks exercise native inode
///   identity. Both complete inputs are read after every refusal. The same world is consumed and
///   restored between attempts. No network or clock assertion is required.
/// Concurrency: [chatter-sanity-scan-tests-isolation]
#[test]
fn scan_pending_aliases_cannot_replace_decisions_or_transcripts() {
    let harness = CliHarness::new().unwrap();
    let mut request = ready(&harness);
    for input in [ProtectedInput::Decisions, ProtectedInput::Transcript] {
        // Both real spellings share one completed world without rewriting its sources.
        request = request.alias(input, Alias::Direct).run().alias_refusal();
    }
    for input in [ProtectedInput::Decisions, ProtectedInput::Transcript] {
        request = request.alias(input, Alias::Hardlink).run().alias_refusal();
    }
}
/// Guards: Raw NaN fails native argument admission before any scan or review effect
/// Kind: boundary
/// Not a type: PreparedScan owns actual written input bytes their directory and the isolated
///   adapter. Consuming native execution retains that same input phase in ObservedScan. Only a
///   complete Ready observation can admit typed PublishedReview after exact status and current-file
///   decoding. Alias observations retain their actual protected inputs across consuming refusal and
///   restoration.  The existing pure constructor and FromStr matrix covers infinities signed zeros
///   negative one and malformed text. One actual NaN CLI spelling must route to status two
///   threshold diagnostics empty stdout unchanged pending bytes and still-absent required inputs.
/// State: One isolated CliHarness and owned directory hold actual protected pending bytes while
///   required inputs are absent. The real CLI parser must reject raw NaN before scan admission.
///   Complete pending readback and both still-missing input paths are observed after the child. No
///   CHAT parser provider network clock or process-wide environment mutation is required.
/// Concurrency: [chatter-sanity-scan-tests-isolation]
#[test]
fn sanity_scan_rejects_invalid_threshold_before_io() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    fixture::invalid_threshold(&harness)
        .run()
        .threshold_refusal();
    Ok(())
}
/// Guards: Native scan publishes the exact source-derived advisory swap and role assignment
/// Kind: journey
/// Not a type: PreparedScan owns actual written input bytes their directory and the isolated
///   adapter. Consuming native execution retains that same input phase in ObservedScan. Only a
///   complete Ready observation can admit typed PublishedReview after exact status and current-file
///   decoding. Alias observations retain their actual protected inputs across consuming refusal and
///   restoration.  The complete phonological-group reference yields authored means five and three.
///   Actual default threshold routing status four summary and strict pending-file readback must
///   preserve both exact swap actions the full adult-role map reason means engine and absent
///   unrelated score or judgment fields.
/// State: One isolated CliHarness and owned directory hold exact decision bytes and a complete
///   public phonological-group reference copied without content changes. Native parsing counting
///   report publication and strict pending TOML decoding qualify the actual command. Production
///   review creation records its real clock through RecordedTime without asserting a wall-clock
///   value. Source snapshots remain unchanged. No network provider or process-wide environment
///   mutation is required.
/// Concurrency: [chatter-sanity-scan-tests-isolation]
#[test]
fn sanity_scan_flags_inverted_mlu() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let review = ready(&harness).run().published();
    let entry = review.entry();
    assert_eq!(entry.session_id, "session-misclass");
    assert_eq!(entry.engine, DecisionEngine::Deterministic);
    assert_eq!(entry.threshold_used, Some(1.5));
    assert!(entry.scores.is_empty());
    assert!(entry.margin.is_none() && entry.judgment.is_none());
    let PendingKindData::SanityScanMisclassification { suggested, reason } = &entry.data else {
        panic!("native scan must publish its own review kind");
    };
    assert_eq!(
        suggested.mapping,
        BTreeMap::from([
            ("CHI".to_owned(), SpeakerAction::Rename),
            ("MOT".to_owned(), SpeakerAction::Drop)
        ])
    );
    assert_eq!(
        suggested.adult_roles,
        BTreeMap::from([(
            "CHI".to_owned(),
            InsertedRoleSpec {
                code: "MOT".to_owned(),
                tag: talkbank_model::StandardRole::Mother,
                specific_role: None
            }
        )])
    );
    assert!(
        reason.contains("5.00") && reason.contains("3.00"),
        "{reason}"
    );
    Ok(())
}
