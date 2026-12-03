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

//! L4 tests for the adjudication core.
//!
//! These tests exercise `run_adjudication` directly, with a
//! `ScriptedPrompter` standing in for human operator input. This
//! is the testability seam described in
//! `book/src/architecture/adjudication-workflow.md`, every
//! operator-decision path is exercisable without subprocess PTY
//! hackery.

use std::collections::BTreeMap;

use super::{
    AdjudicationError, AdjudicationOutcome, OperatorDecision, PendingAdjudications, PendingEntry,
    PendingKindData, Prompter, ScriptedPrompter, SuggestedSpeakerIdMapping, run_with_clock,
};
use crate::recorded_time::RecordedTime;
use crate::speaker_id::{
    DecisionEngine, InsertedRoleSpec, OverrideFile, OverrideMode, SpeakerAction,
};

/// Shared typed effect double for the clock boundary.
fn run_adjudication(
    pending: &mut PendingAdjudications,
    overrides: &mut OverrideFile,
    prompter: impl Prompter,
    operator: String,
) -> Result<AdjudicationOutcome, AdjudicationError> {
    let instant: RecordedTime = "2026-01-15T17:30:00Z".parse().expect("fixed instant");
    run_with_clock(pending, overrides, prompter, operator, || instant)
}

// Test concurrency talkbank-transform-adjudication-scenarios-isolation: none. Each scenario owns
// its queue documents decision script and fixed recorded instant without terminal filesystem clock
// or process access.

// Test state talkbank-transform-adjudication-scenarios-state: none. ScriptedPrompter and the
// fixed-clock function are shared typed effect doubles over owned in-memory pending/override
// documents.

/// `AcceptSuggested` on a speaker-id-low-confidence entry: the
/// operator looks at the suggested mapping (the algorithm's choice
/// had the threshold been lower) and signs off on it. The
/// adjudication core records an `Explicit`-mode entry in the
/// override file carrying the suggested mapping verbatim, and
/// removes the pending entry.
/// Guards: Accepting a suggestion records its role mapping operator and decision instant then
///   consumes the pending item.
/// Kind: policy
/// Not a type: PendingRun owns the uncommitted queue through each operator decision and restores
///   its untouched suffix on exit. ScriptedPrompter supplies admitted operator choices, and the
///   private engine consumes timestamps from a shared fixed-clock double instead of reading wall
///   time in policy scenarios. The supplied low-confidence suggestion must record Explicit mode
///   exact INV role the fixed instant and no remaining queue entry.
/// State: [talkbank-transform-adjudication-scenarios-state]
/// Concurrency: [talkbank-transform-adjudication-scenarios-isolation]
#[test]
fn adjudicate_speaker_id_accepts_suggested() {
    // Build a pending entry: one speaker-id-low-confidence case
    // where the algorithm picked PAR0=drop, PAR1=rename(INV,
    // Investigator) but the margin fell below threshold.
    let suggested_mapping: BTreeMap<String, SpeakerAction> = [
        ("PAR0".to_string(), SpeakerAction::Drop),
        ("PAR1".to_string(), SpeakerAction::Rename),
    ]
    .into_iter()
    .collect();

    let mut pending = PendingAdjudications {
        entries: vec![PendingEntry {
            session_id: "session-102-t1".to_string(),
            created_at: "2026-05-27T11:00:00Z".parse::<RecordedTime>().unwrap(),
            data: PendingKindData::SpeakerIdLowConfidence {
                suggested: SuggestedSpeakerIdMapping {
                    mapping: suggested_mapping.clone(),
                    adult_roles: BTreeMap::from([(
                        "PAR1".to_string(),
                        InsertedRoleSpec {
                            code: "INV".to_string(),
                            tag: talkbank_model::StandardRole::Investigator,
                            specific_role: None,
                        },
                    )]),
                },
            },
            scores: BTreeMap::from([("PAR0".to_string(), 0.6286), ("PAR1".to_string(), 0.3457)]),
            margin: Some(1.82),
            threshold_used: Some(2.0),
            engine: DecisionEngine::Deterministic,
            judgment: None,
        }],
    };
    let mut overrides = OverrideFile::default();

    // ScriptedPrompter answers AcceptSuggested for this session.
    let prompter = ScriptedPrompter::from_decisions(vec![(
        "session-102-t1".to_string(),
        OperatorDecision::AcceptSuggested { note: None },
    )]);

    let outcome = run_adjudication(
        &mut pending,
        &mut overrides,
        prompter,
        "test-operator".to_string(),
    )
    .expect("run_adjudication should succeed on a single AcceptSuggested decision");

    // The outcome reports one resolved decision.
    assert_eq!(
        outcome.resolved_count(),
        1,
        "one decision should have been resolved; outcome: {outcome:?}"
    );

    // The override file has the session's decision: mode=Explicit,
    // mapping matches the suggested mapping, inserted_role matches.
    let entry = overrides
        .get("session-102-t1")
        .expect("override file should contain the session's entry");
    assert_eq!(
        entry.mode,
        OverrideMode::Explicit,
        "AcceptSuggested decision should record as Explicit mode (operator signed off)"
    );
    assert_eq!(
        entry.mapping, suggested_mapping,
        "mapping should match the suggested mapping verbatim"
    );
    assert_eq!(entry.decided_at, "2026-01-15T17:30:00Z".parse().unwrap());
    let par1_role = entry
        .adult_roles
        .get("PAR1")
        .expect("PAR1 (the renamed speaker) should have a role entry");
    assert_eq!(
        par1_role.code, "INV",
        "adult_roles[PAR1].code should match the suggested INV"
    );
    assert_eq!(
        par1_role.tag,
        talkbank_model::StandardRole::Investigator,
        "adult_roles[PAR1].tag should match the suggested Investigator"
    );
    assert_eq!(
        entry.operator, "test-operator",
        "operator field should be the one supplied to run_adjudication"
    );

    // The pending file has no entries left.
    assert!(
        pending.entries.is_empty(),
        "pending entries should be empty after resolution; got: {:?}",
        pending.entries
    );
}

/// `OverrideMapping` on a speaker-id-low-confidence entry: the
/// operator looked at the algorithm's suggestion, listened to the
/// audio, and decided the OPPOSITE, PAR1 (not PAR0) is the
/// anchor-match, and PAR0 is the inserted speaker. The override
/// file records the operator's choice (not the algorithm's
/// suggestion) and ignores the suggested mapping entirely.
/// Guards: An operator replacement overrides the suggestion while retaining lexical evidence.
/// Kind: policy
/// Not a type: PendingRun owns the uncommitted queue through each operator decision and restores
///   its untouched suffix on exit. ScriptedPrompter supplies admitted operator choices, and the
///   private engine consumes timestamps from a shared fixed-clock double instead of reading wall
///   time in policy scenarios. The supplied reversed operator mapping must record MOT/Mother its
///   note support scores margin and fixed instant while consuming the pending item.
/// State: [talkbank-transform-adjudication-scenarios-state]
/// Concurrency: [talkbank-transform-adjudication-scenarios-isolation]
#[test]
fn adjudicate_speaker_id_override_mapping() {
    // Algorithm suggested PAR0=drop, PAR1=rename, but suppose the
    // operator listened to the recording and concluded the algorithm
    // got it backwards.
    let suggested_mapping: BTreeMap<String, SpeakerAction> = [
        ("PAR0".to_string(), SpeakerAction::Drop),
        ("PAR1".to_string(), SpeakerAction::Rename),
    ]
    .into_iter()
    .collect();
    // Operator's actual decision: PAR1=drop, PAR0=rename.
    let operator_mapping: BTreeMap<String, SpeakerAction> = [
        ("PAR0".to_string(), SpeakerAction::Rename),
        ("PAR1".to_string(), SpeakerAction::Drop),
    ]
    .into_iter()
    .collect();

    let mut pending = PendingAdjudications {
        entries: vec![PendingEntry {
            session_id: "session-204-t1".to_string(),
            created_at: "2026-05-27T11:00:00Z".parse::<RecordedTime>().unwrap(),
            data: PendingKindData::SpeakerIdLowConfidence {
                suggested: SuggestedSpeakerIdMapping {
                    mapping: suggested_mapping,
                    adult_roles: BTreeMap::from([(
                        "PAR1".to_string(),
                        InsertedRoleSpec {
                            code: "INV".to_string(),
                            tag: talkbank_model::StandardRole::Investigator,
                            specific_role: None,
                        },
                    )]),
                },
            },
            scores: BTreeMap::from([("PAR0".to_string(), 0.5500), ("PAR1".to_string(), 0.4700)]),
            margin: Some(1.17),
            threshold_used: Some(2.0),
            engine: DecisionEngine::Deterministic,
            judgment: None,
        }],
    };
    let mut overrides = OverrideFile::default();

    let prompter = ScriptedPrompter::from_decisions(vec![(
        "session-204-t1".to_string(),
        OperatorDecision::OverrideMapping {
            mapping: operator_mapping.clone(),
            adult_roles: BTreeMap::from([(
                "PAR0".to_string(),
                InsertedRoleSpec {
                    code: "MOT".to_string(),
                    tag: talkbank_model::StandardRole::Mother,
                    specific_role: None,
                },
            )]),
            note: Some("audio review: PAR1 voice matches the child".to_string()),
        },
    )]);

    let outcome = run_adjudication(
        &mut pending,
        &mut overrides,
        prompter,
        "test-operator".to_string(),
    )
    .expect("run_adjudication should succeed on a single OverrideMapping decision");

    assert_eq!(outcome.resolved_count(), 1);

    let entry = overrides
        .get("session-204-t1")
        .expect("override file should contain the session's entry");
    // The recorded mapping is the operator's, NOT the algorithm's
    // suggestion. This is the whole point of OverrideMapping.
    assert_eq!(
        entry.mapping, operator_mapping,
        "OverrideMapping should write the operator's mapping verbatim, not the suggestion"
    );
    // Inserted role also comes from the operator, not from the
    // pending entry's suggestion (the operator may pick a totally
    // different role).
    assert_eq!(entry.decided_at, "2026-01-15T17:30:00Z".parse().unwrap());
    let par0_role = entry
        .adult_roles
        .get("PAR0")
        .expect("PAR0 (the operator's renamed speaker) should have a role entry");
    assert_eq!(
        par0_role.code, "MOT",
        "adult_roles[PAR0].code should be the operator-supplied MOT"
    );
    assert_eq!(
        par0_role.tag,
        talkbank_model::StandardRole::Mother,
        "adult_roles[PAR0].tag should be the operator-supplied Mother"
    );
    // OverrideMapping is recorded as Explicit mode (operator-made).
    assert_eq!(entry.mode, OverrideMode::Explicit);
    // The note rides through.
    assert!(
        entry
            .note
            .as_deref()
            .is_some_and(|s| s.contains("audio review")),
        "operator note should be recorded; got: {:?}",
        entry.note
    );
    // Scores and margin from the pending entry are preserved (audit
    // trail of WHY the operator was asked).
    assert!(
        !entry.scores.is_empty(),
        "scores from the pending entry should ride through to the override entry"
    );
    assert_eq!(entry.margin, Some(1.17));

    assert!(pending.entries.is_empty());
}

/// Parent-role-lookup adjudication: the donor file already has a
/// speaker identified as the parent, but the role tag (`MOT` vs
/// `FAT`) is unknown to the pipeline. The operator looks at the
/// contributor data sheet (or listens to the audio) and picks one.
/// No Jaccard work; no `suggested.mapping`, only an `InsertedRoleSpec`
/// gets recorded against the speaker.
/// Guards: Parent-role adjudication preserves its existing speaker action and adds the chosen role.
/// Kind: policy
/// Not a type: PendingRun owns the uncommitted queue through each operator decision and restores
///   its untouched suffix on exit. ScriptedPrompter supplies admitted operator choices, and the
///   private engine consumes timestamps from a shared fixed-clock double instead of reading wall
///   time in policy scenarios. The supplied role lookup must record MOT/Mother unchanged speaker
///   mapping operator note fixed instant and genuine absent scores/margin.
/// State: [talkbank-transform-adjudication-scenarios-state]
/// Concurrency: [talkbank-transform-adjudication-scenarios-isolation]
#[test]
fn adjudicate_parent_role_lookup_chooses_role() {
    let speaker_mapping: BTreeMap<String, crate::speaker_id::SpeakerAction> =
        [("PAR".to_string(), crate::speaker_id::SpeakerAction::Rename)]
            .into_iter()
            .collect();

    let mut pending = PendingAdjudications {
        entries: vec![PendingEntry {
            session_id: "session-307-parent".to_string(),
            created_at: "2026-05-27T12:00:00Z".parse::<RecordedTime>().unwrap(),
            data: PendingKindData::ParentRoleLookup {
                donor_speaker: "PAR".to_string(),
                speaker_mapping: speaker_mapping.clone(),
            },
            scores: BTreeMap::new(),
            margin: None,
            threshold_used: None,
            engine: DecisionEngine::Deterministic,
            judgment: None,
        }],
    };
    let mut overrides = OverrideFile::default();

    // Operator picks MOT (mother).
    let prompter = ScriptedPrompter::from_decisions(vec![(
        "session-307-parent".to_string(),
        OperatorDecision::ChooseRole {
            adult_roles: BTreeMap::from([(
                "PAR".to_string(),
                InsertedRoleSpec {
                    code: "MOT".to_string(),
                    tag: talkbank_model::StandardRole::Mother,
                    specific_role: None,
                },
            )]),
            note: Some("contributor data sheet: mother sample".to_string()),
        },
    )]);

    let outcome = run_adjudication(
        &mut pending,
        &mut overrides,
        prompter,
        "test-operator".to_string(),
    )
    .expect("run_adjudication should succeed on a single ChooseRole decision");

    assert_eq!(outcome.resolved_count(), 1);

    let entry = overrides
        .get("session-307-parent")
        .expect("override file should contain the parent-role decision");
    // The chosen role is recorded against the donor speaker (PAR).
    assert_eq!(entry.decided_at, "2026-01-15T17:30:00Z".parse().unwrap());
    let par_role = entry
        .adult_roles
        .get("PAR")
        .expect("PAR should have the chosen role entry");
    assert_eq!(par_role.code, "MOT");
    assert_eq!(par_role.tag, talkbank_model::StandardRole::Mother);
    // The pre-recorded mapping rides through.
    assert_eq!(entry.mapping, speaker_mapping);
    // Mode is Explicit (operator picked).
    assert_eq!(entry.mode, OverrideMode::Explicit);
    // Note rides through.
    assert!(
        entry
            .note
            .as_deref()
            .is_some_and(|s| s.contains("data sheet")),
        "operator note should be preserved; got: {:?}",
        entry.note
    );
    // No scores/margin/threshold, parent-role-lookup doesn't have them.
    assert!(entry.scores.is_empty());
    assert!(entry.margin.is_none());

    // Kind discriminator is also exposed on PendingEntry.

    assert!(pending.entries.is_empty());
}

/// `AcceptSuggested` on a sanity-scan misclassification entry: the
/// operator looks at the swap the post-merge scan flagged (e.g.,
/// anchor's mean utterance length exceeds INV's, child usually
/// shorter than adult), and signs off on the corrected mapping. The
/// adjudication core records an `Explicit`-mode override entry with
/// the scan's suggested mapping verbatim, ready for pass-2 re-merge.
/// Guards: Accepting a sanity-scan proposal records an explicit operator decision.
/// Kind: policy
/// Not a type: PendingRun owns the uncommitted queue through each operator decision and restores
///   its untouched suffix on exit. ScriptedPrompter supplies admitted operator choices, and the
///   private engine consumes timestamps from a shared fixed-clock double instead of reading wall
///   time in policy scenarios. The supplied swapped mapping must record INV/Investigator its
///   operator note and fixed instant while consuming the pending item.
/// State: [talkbank-transform-adjudication-scenarios-state]
/// Concurrency: [talkbank-transform-adjudication-scenarios-isolation]
#[test]
fn adjudicate_sanity_scan_accept_suggested() {
    // Suppose pass-1 ran reference mode and confidently merged with
    // PAR0=drop, PAR1=rename(INV). A post-merge scan computed mean
    // utterance length per surviving speaker and flagged the result
    //, CHI's mean is higher than INV's, which is the wrong way
    // around for typical child-adult transcripts. The suggested
    // mapping swaps the original.
    let suggested_mapping: BTreeMap<String, SpeakerAction> = [
        ("PAR0".to_string(), SpeakerAction::Rename),
        ("PAR1".to_string(), SpeakerAction::Drop),
    ]
    .into_iter()
    .collect();

    let mut pending = PendingAdjudications {
        entries: vec![PendingEntry {
            session_id: "session-455-t2".to_string(),
            created_at: "2026-05-28T12:00:00Z".parse::<RecordedTime>().unwrap(),
            data: PendingKindData::SanityScanMisclassification {
                suggested: SuggestedSpeakerIdMapping {
                    mapping: suggested_mapping.clone(),
                    adult_roles: BTreeMap::from([(
                        "PAR0".to_string(),
                        InsertedRoleSpec {
                            code: "INV".to_string(),
                            tag: talkbank_model::StandardRole::Investigator,
                            specific_role: None,
                        },
                    )]),
                },
                reason: "anchor CHI mean utterance length 8.4 exceeds INV mean 3.1; \
                         child typically shorter than adult, likely swap"
                    .to_string(),
            },
            scores: BTreeMap::new(),
            margin: None,
            threshold_used: None,
            engine: DecisionEngine::Deterministic,
            judgment: None,
        }],
    };
    let mut overrides = OverrideFile::default();

    let prompter = ScriptedPrompter::from_decisions(vec![(
        "session-455-t2".to_string(),
        OperatorDecision::AcceptSuggested {
            note: Some("audio review confirms scan's swap".to_string()),
        },
    )]);

    let outcome = run_adjudication(
        &mut pending,
        &mut overrides,
        prompter,
        "test-operator".to_string(),
    )
    .expect("run_adjudication should succeed on AcceptSuggested for sanity-scan");

    assert_eq!(outcome.resolved_count(), 1);

    let entry = overrides
        .get("session-455-t2")
        .expect("override file should contain the sanity-scan decision");
    assert_eq!(
        entry.mapping, suggested_mapping,
        "mapping should match the scan's suggested (swapped) mapping verbatim"
    );
    assert_eq!(entry.decided_at, "2026-01-15T17:30:00Z".parse().unwrap());
    let par0_role = entry
        .adult_roles
        .get("PAR0")
        .expect("PAR0 (the scan's renamed speaker) should have a role entry");
    assert_eq!(par0_role.code, "INV");
    assert_eq!(par0_role.tag, talkbank_model::StandardRole::Investigator);
    assert_eq!(
        entry.mode,
        OverrideMode::Explicit,
        "AcceptSuggested on sanity-scan still records as Explicit \
         (operator signed off; not the algorithm's auto-decision)"
    );
    assert!(
        entry
            .note
            .as_deref()
            .is_some_and(|s| s.contains("audio review")),
        "operator note should be preserved; got: {:?}",
        entry.note
    );

    // Kind discriminator is exposed.

    assert!(pending.entries.is_empty());
}
