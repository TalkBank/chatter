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

//! Integration tests for `chatter speaker-id`.
//!
//! User contract: `book/src/chatter/user-guide/speaker-id.md`.
//! Each test exercises a real user-observable behavior via
//! `assert_cmd` subprocess.

use predicates::prelude::*;
use std::fs;
use talkbank_parser_tests::test_error::TestError;
use tempfile::tempdir;

use crate::common::CliHarness;

// Test concurrency chatter-speaker-id-tests-isolation: unique home/cache/source roots isolate
// parallel tests. Every child completes before artifact reading or retry. Unix-only symbolic-link
// behavior remains explicitly conditional.

// Test state chatter-speaker-id-tests-state: each native contract owns an isolated harness and
// temporary source/artifact tree. Alias cases require actual filesystem identity. Retry and replay
// deliberately retain generated or authored artifacts across sequential child invocations.
// Provider-option refusal uses absent source paths and no provider.

///
/// Guards: Speaker output preserves same-path hard-link and symbolic-link source aliases
/// Kind: contract
/// Not a type: CliHarness owns the admitted native program and isolated state. ConfidenceMatch
///   binds completed lexical evidence to its accepted/refused threshold state. Real pending and
///   override readers admit generated artifact schemas before typed field inspection, replacing
///   broad TOML substring checks. Alias and publication decisions have pure typed contracts, while
///   these journeys qualify native wiring and actual filesystem identity. The native
///   explicit-mapping adapter must refuse actual file aliases before source replacement and still
///   publish to a separate existing destination. Real inode and symlink identity remains a
///   filesystem boundary.
/// State: [chatter-speaker-id-tests-state]
/// Concurrency: [chatter-speaker-id-tests-isolation]
#[test]
fn speaker_id_chat_output_preserves_input_aliases() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let donor = dir.path().join("donor.cha");
    fs::write(&donor, FIX_ASR_ANON_2SPK)?;
    let hard_link = dir.path().join("hard").join("donor.cha");
    fs::create_dir_all(hard_link.parent().expect("link directory"))?;
    fs::hard_link(&donor, &hard_link)?;
    let destinations = vec![donor.clone(), hard_link];
    let destinations = {
        let mut destinations = destinations;
        let symlink = dir.path().join("symbolic").join("donor.cha");
        fs::create_dir_all(symlink.parent().expect("link directory"))?;
        talkbank_repo::links::to_file(&donor, &symlink)?;
        destinations.push(symlink);
        destinations
    };
    for destination in destinations {
        harness
            .chatter_cmd()
            .args(["experimental", "speakers", "map"])
            .arg(&donor)
            .args(["--mapping", "PAR0=drop,PAR1=INV:Investigator", "-o"])
            .arg(destination)
            .assert()
            .code(1)
            .stderr(predicate::str::contains("output aliases input"));
        assert_eq!(fs::read_to_string(&donor)?, FIX_ASR_ANON_2SPK);
    }
    let unrelated = dir.path().join("unrelated").join("donor.cha");
    fs::create_dir_all(unrelated.parent().expect("output directory"))?;
    fs::write(&unrelated, "old unrelated output")?;
    harness
        .chatter_cmd()
        .args(["experimental", "speakers", "map"])
        .arg(&donor)
        .args(["--mapping", "PAR0=drop,PAR1=INV:Investigator", "-o"])
        .arg(&unrelated)
        .assert()
        .success();
    assert!(fs::read_to_string(unrelated)?.contains("*INV:"));
    assert_eq!(fs::read_to_string(&donor)?, FIX_ASR_ANON_2SPK);
    Ok(())
}

///
/// Guards: Final speaker output preserves reference and replay artifacts
/// Kind: contract
/// Not a type: CliHarness owns the admitted native program and isolated state. ConfidenceMatch
///   binds completed lexical evidence to its accepted/refused threshold state. Real pending and
///   override readers admit generated artifact schemas before typed field inspection, replacing
///   broad TOML substring checks. Alias and publication decisions have pure typed contracts, while
///   these journeys qualify native wiring and actual filesystem identity. Actual match and replay
///   commands must refuse destinations that alias their reference or override inputs and retain
///   donor/reference/replay bytes.
/// State: [chatter-speaker-id-tests-state]
/// Concurrency: [chatter-speaker-id-tests-isolation]
#[test]
fn speaker_id_chat_output_preserves_reference_and_replay() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let donor = dir.path().join("donor.cha");
    let reference = dir.path().join("reference").join("donor.cha");
    fs::create_dir_all(reference.parent().expect("reference directory"))?;
    fs::write(&donor, FIX_DONOR_CLEAN_WINNER)?;
    fs::write(&reference, FIX_REF_CHI_FROG)?;
    harness
        .chatter_cmd()
        .args(["experimental", "speakers", "match"])
        .arg(&donor)
        .arg("--reference")
        .arg(&reference)
        .args([
            "--anchor",
            "CHI",
            "--inserted-role",
            "INV:Investigator",
            "-o",
        ])
        .arg(&reference)
        .assert()
        .code(1)
        .stderr(predicate::str::contains("output aliases input"));
    assert_eq!(fs::read_to_string(reference)?, FIX_REF_CHI_FROG);
    fs::write(&donor, FIX_DONOR_REPLAY)?;
    let replay = dir.path().join("overrides").join("donor.toml");
    fs::create_dir_all(replay.parent().expect("override directory"))?;
    fs::write(&replay, FIX_OVERRIDE_FILE)?;
    harness
        .chatter_cmd()
        .args(["experimental", "speakers", "replay"])
        .arg(&donor)
        .arg("--override-file")
        .arg(&replay)
        .args(["--session-id", "donor", "-o"])
        .arg(&replay)
        .assert()
        .code(1)
        .stderr(predicate::str::contains("output aliases input"));
    assert_eq!(fs::read_to_string(replay)?, FIX_OVERRIDE_FILE);
    assert_eq!(fs::read_to_string(donor)?, FIX_DONOR_REPLAY);
    Ok(())
}

///
/// Guards: Final CHAT publication preserves already recorded speaker artifacts
/// Kind: journey
/// Not a type: CliHarness owns the admitted native program and isolated state. ConfidenceMatch
///   binds completed lexical evidence to its accepted/refused threshold state. Real pending and
///   override readers admit generated artifact schemas before typed field inspection, replacing
///   broad TOML substring checks. Alias and publication decisions have pure typed contracts, while
///   these journeys qualify native wiring and actual filesystem identity. Actual match-report,
///   automatic-override and retained-pending destinations must remain protected when also selected
///   as final CHAT output. The recorded artifacts must retain their admitted outcome or exact
///   original bytes.
/// State: [chatter-speaker-id-tests-state]
/// Concurrency: [chatter-speaker-id-tests-isolation]
#[test]
fn speaker_id_chat_output_preserves_recorded_artifacts() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let donor = dir.path().join("donor.cha");
    let reference = dir.path().join("reference").join("donor.cha");
    fs::create_dir_all(reference.parent().expect("reference directory"))?;
    fs::write(&donor, FIX_DONOR_CLEAN_WINNER)?;
    fs::write(&reference, FIX_REF_CHI_FROG)?;
    enum Artifact {
        MatchReport,
        Override,
        Pending,
    }
    for kind in [Artifact::MatchReport, Artifact::Override, Artifact::Pending] {
        let option = match kind {
            Artifact::MatchReport => "--write-match-report",
            Artifact::Override => "--write-override",
            Artifact::Pending => "--write-pending",
        };
        // The artifact is also the `-o` destination, validated under its own
        // name, so it is named after the transcript's media.
        let artifact = dir.path().join(option).join("donor");
        fs::create_dir_all(artifact.parent().expect("artifact directory"))?;
        if let Artifact::Pending = kind {
            // High-confidence reference matching leaves this existing artifact
            // alone; final CHAT output must preserve it too.
            fs::write(&artifact, "retained pending evidence")?;
        }
        harness
            .chatter_cmd()
            .args(["experimental", "speakers", "match"])
            .arg(&donor)
            .arg("--reference")
            .arg(&reference)
            .args(["--anchor", "CHI", "--inserted-role", "INV:Investigator"])
            .arg(option)
            .arg(&artifact)
            .arg("-o")
            .arg(&artifact)
            .assert()
            .code(1)
            .stderr(predicate::str::contains("output aliases input"));
        let text = fs::read_to_string(&artifact)?;
        match kind {
            Artifact::MatchReport => {
                let report: serde_json::Value = serde_json::from_str(&text)?;
                assert_eq!(report["outcome"], "accepted");
            }
            Artifact::Override => {
                let record =
                    talkbank_transform::speaker_id::OverrideFile::read_or_default(&artifact)
                        .expect("retained valid override");
                assert!(record.get("donor").is_some());
            }
            Artifact::Pending => assert_eq!(text, "retained pending evidence"),
        }
    }
    assert_eq!(fs::read_to_string(donor)?, FIX_DONOR_CLEAN_WINNER);
    assert_eq!(fs::read_to_string(reference)?, FIX_REF_CHI_FROG);
    Ok(())
}

/// Anonymous-2-speaker donor fixture for the explicit-mapping smoke
/// test. ASR systems commonly emit `PAR0`, `PAR1`, ... as
/// placeholder speaker codes; the operator listens to the audio and
/// supplies the role assignment via `--mapping`.
const FIX_ASR_ANON_2SPK: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tPAR0 Participant, PAR1 Participant
@ID:\teng|corpus|PAR0|||||Participant|||
@ID:\teng|corpus|PAR1|||||Participant|||
@Media:\tdonor, audio
*PAR0:\thello there . \u{15}0_1000\u{15}
*PAR1:\twhat did you say . \u{15}1500_2500\u{15}
*PAR0:\tgoodbye . \u{15}3000_4000\u{15}
@End
";

/// `chatter speaker-id` end-to-end smoke test for explicit-mapping
/// mode.
///
/// Given an anonymous-2-speaker donor and `--mapping
/// "PAR0=drop,PAR1=INV:Investigator"`:
///  - exit 0
///  - PAR0 utterances are dropped
///  - PAR1 utterances become *INV:
///  - @Participants reconciles: PAR0 entry gone, PAR1 entry rewritten
///    to INV Investigator
///  - @ID for PAR0 dropped; PAR1 @ID rewritten to INV / Investigator
///
/// Guards: Explicit native mapping reconciles utterances participant and ID headers
/// Kind: journey
/// Not a type: CliHarness owns the admitted native program and isolated state. ConfidenceMatch
///   binds completed lexical evidence to its accepted/refused threshold state. Real pending and
///   override readers admit generated artifact schemas before typed field inspection, replacing
///   broad TOML substring checks. Alias and publication decisions have pure typed contracts, while
///   these journeys qualify native wiring and actual filesystem identity. The real map command must
///   drop PAR0 and rename PAR1 to INV with the authored utterance, role and sole ID row. Typed
///   mapping admission cannot prove executable routing and emitted header bytes.
/// State: [chatter-speaker-id-tests-state]
/// Concurrency: [chatter-speaker-id-tests-isolation]
#[test]
fn speaker_id_explicit_basic() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let input = dir.path().join("donor.cha");
    let out = dir.path().join("out").join("donor.cha");
    fs::create_dir_all(out.parent().expect("output directory"))?;
    fs::write(&input, FIX_ASR_ANON_2SPK)?;

    harness
        .chatter_cmd()
        .args(["experimental", "speakers", "map"])
        .arg(&input)
        .arg("--mapping")
        .arg("PAR0=drop,PAR1=INV:Investigator")
        .arg("-o")
        .arg(&out)
        .assert()
        .success();

    let relabeled = fs::read_to_string(&out)?;

    // PAR0's utterances are dropped (both of them).
    assert!(
        !relabeled.contains("*PAR0:"),
        "relabeled output should contain no *PAR0: lines (PAR0 was dropped):\n{relabeled}"
    );

    // PAR1's utterance is renamed to *INV:.
    assert!(
        !relabeled.contains("*PAR1:"),
        "relabeled output should contain no *PAR1: lines (PAR1 was renamed):\n{relabeled}"
    );
    assert!(
        relabeled.contains("*INV:\twhat did you say ."),
        "relabeled output should contain *INV: (renamed from *PAR1:):\n{relabeled}"
    );

    // @Participants reconciles: no PAR0, no PAR1, has INV.
    let participants_line = relabeled
        .lines()
        .find(|l| l.starts_with("@Participants:"))
        .expect("relabeled output missing @Participants header");
    assert!(
        !participants_line.contains("PAR0"),
        "@Participants should not contain PAR0 (dropped): {participants_line}"
    );
    assert!(
        !participants_line.contains("PAR1"),
        "@Participants should not contain PAR1 (renamed): {participants_line}"
    );
    assert!(
        participants_line.contains("INV"),
        "@Participants should contain INV (PAR1 renamed): {participants_line}"
    );
    assert!(
        participants_line.contains("Investigator"),
        "@Participants should carry INV's role-tag Investigator: {participants_line}"
    );

    // @ID rows: PAR0 dropped, PAR1 rewritten.
    let id_lines: Vec<&str> = relabeled
        .lines()
        .filter(|l| l.starts_with("@ID:"))
        .collect();
    assert_eq!(
        id_lines.len(),
        1,
        "relabeled should have exactly one @ID row (PAR0 dropped). got: {id_lines:?}"
    );
    assert!(
        id_lines[0].contains("|INV|"),
        "remaining @ID row should be INV's. got: {}",
        id_lines[0]
    );
    assert!(
        id_lines[0].contains("|Investigator|"),
        "INV @ID row should carry Investigator role-tag. got: {}",
        id_lines[0]
    );
    Ok(())
}

/// Explicit mapping admits its own arguments before touching source paths.
/// A provider-only option must receive the exact clap usage refusal.
///
/// Guards: Explicit speaker mapping rejects provider-only options before file access
/// Kind: boundary
/// Not a type: CliHarness owns the admitted native program and isolated state. ConfidenceMatch
///   binds completed lexical evidence to its accepted/refused threshold state. Real pending and
///   override readers admit generated artifact schemas before typed field inspection, replacing
///   broad TOML substring checks. Alias and publication decisions have pure typed contracts, while
///   these journeys qualify native wiring and actual filesystem identity. Raw --session-context
///   arguments must receive the exact unexpected-option exit-two refusal and leave output absent.
///   Source and context file writes are removed because clap admission precedes their access.
/// State: [chatter-speaker-id-tests-state]
/// Concurrency: [chatter-speaker-id-tests-isolation]
#[test]
fn speaker_mapping_refuses_irrelevant_provider_options() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let input = dir.path().join("donor.cha");
    let context = dir.path().join("session-context.json");
    let out = dir.path().join("out").join("donor.cha");
    fs::create_dir_all(out.parent().expect("output directory"))?;

    harness
        .chatter_cmd()
        .args(["experimental", "speakers", "map"])
        .arg(&input)
        .arg("--mapping")
        .arg("PAR0=drop,PAR1=INV:Investigator")
        .arg("--session-context")
        .arg(&context)
        .arg("-o")
        .arg(&out)
        .assert()
        .code(2)
        .stderr(
            predicate::str::contains("--session-context")
                .and(predicate::str::contains("unexpected argument")),
        );

    assert!(
        !out.exists(),
        "an irrelevant provider option must be refused before publication"
    );
    Ok(())
}

/// Reference fixture for the CLI reference-mode low-confidence test:
/// CHI describes a "frog jumped in the pond" scene with enough
/// lexical overlap that both donor speakers will partially match.
const FIX_REF_CHI_POND: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child
@ID:\teng|frogstory|CHI|3;06.||||Target_Child|||
@Media:\tdonor, audio
*CHI:\tthe frog jumped in the pond . \u{15}0_2000\u{15}
*CHI:\tthe frog is in the pond . \u{15}2000_4000\u{15}
*CHI:\twhere is the frog . \u{15}4000_5500\u{15}
@End
";

/// Donor fixture where BOTH donor speakers share enough vocabulary
/// with the reference that the Jaccard margin sits below the default
/// 2.0× threshold, mirroring the L2 borderline test in
/// `talkbank-transform/tests/speaker_id_tests.rs`.
const FIX_DONOR_BORDERLINE: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tPAR0 Participant, PAR1 Participant
@ID:\teng|frogstory|PAR0|||||Participant|||
@ID:\teng|frogstory|PAR1|||||Participant|||
@Media:\tdonor, audio
*PAR0:\twhere is the frog now . \u{15}0_1500\u{15}
*PAR1:\tthe frog jumped . \u{15}1500_2500\u{15}
*PAR0:\tyou see the frog . \u{15}2500_3500\u{15}
*PAR1:\tin the pond . \u{15}3500_4500\u{15}
*PAR0:\tthe frog is jumping . \u{15}4500_5500\u{15}
*PAR1:\tthe frog . \u{15}5500_6500\u{15}
@End
";

/// A requested match report covers failures that happen before CHAT parsing,
/// too. This is what makes it an attempt record rather than merely a score
/// dump: an automation run can account for every donor/reference pair without
/// guessing why one pair produced no lexical evidence.
///
/// Guards: Native match report records exact missing donor or reference input
/// Kind: contract
/// Not a type: CliHarness owns the admitted native program and isolated state. ConfidenceMatch
///   binds completed lexical evidence to its accepted/refused threshold state. Real pending and
///   override readers admit generated artifact schemas before typed field inspection, replacing
///   broad TOML substring checks. Alias and publication decisions have pure typed contracts, while
///   these journeys qualify native wiring and actual filesystem identity. Closed MissingInput roles
///   select which real source is absent. The actual I/O failure must publish input_rejected with
///   the exact input tag, io category and empty diagnostic-code list.
/// State: [chatter-speaker-id-tests-state]
/// Concurrency: [chatter-speaker-id-tests-isolation]
#[test]
fn speaker_id_match_report_records_input_read_failures() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;

    enum MissingInput {
        Donor,
        Reference,
    }
    for missing in [MissingInput::Donor, MissingInput::Reference] {
        let missing_input = match missing {
            MissingInput::Donor => "donor",
            MissingInput::Reference => "reference",
        };
        let case_dir = dir.path().join(missing_input);
        fs::create_dir(&case_dir)?;
        let donor = case_dir.join("donor.cha");
        let reference = case_dir.join("reference.cha");
        let report = case_dir.join("attempt.json");
        match missing {
            MissingInput::Donor => fs::write(&reference, FIX_REF_CHI_POND)?,
            MissingInput::Reference => fs::write(&donor, FIX_DONOR_BORDERLINE)?,
        }

        harness
            .chatter_cmd()
            .args(["experimental", "speakers", "match"])
            .arg(&donor)
            .arg("--reference")
            .arg(&reference)
            .arg("--anchor")
            .arg("CHI")
            .arg("--inserted-role")
            .arg("INV:Investigator")
            .arg("--write-match-report")
            .arg(&report)
            .assert()
            .code(1);

        let recorded: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&report)?).expect("typed attempt JSON");
        assert_eq!(recorded["outcome"], "input_rejected");
        assert_eq!(recorded["input"], missing_input);
        assert_eq!(recorded["failure_kind"], "io");
        assert_eq!(recorded["diagnostic_codes"], serde_json::json!([]));
    }

    Ok(())
}

/// Match evidence is complete enough for calibration and immutable once
/// published. A retry must fail rather than replace the observations behind a
/// prior decision.
///
/// Guards: Low-confidence evidence is published once and preserved on retry
/// Kind: journey
/// Not a type: CliHarness owns the admitted native program and isolated state. ConfidenceMatch
///   binds completed lexical evidence to its accepted/refused threshold state. Real pending and
///   override readers admit generated artifact schemas before typed field inspection, replacing
///   broad TOML substring checks. Alias and publication decisions have pure typed contracts, while
///   these journeys qualify native wiring and actual filesystem identity. The actual match-report
///   JSON must carry the refused threshold and counted support, and a second native publication
///   must fail without changing the original bytes.
/// State: [chatter-speaker-id-tests-state]
/// Concurrency: [chatter-speaker-id-tests-isolation]
#[test]
fn speaker_id_match_report_records_support_and_refuses_overwrite() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let donor = dir.path().join("donor.cha");
    let reference = dir.path().join("reference").join("donor.cha");
    fs::create_dir_all(reference.parent().expect("reference directory"))?;
    let report = dir.path().join("attempt.json");
    fs::write(&donor, FIX_DONOR_BORDERLINE)?;
    fs::write(&reference, FIX_REF_CHI_POND)?;

    let command = || {
        let mut command = harness.chatter_cmd();
        command
            .args(["experimental", "speakers", "match"])
            .arg(&donor)
            .arg("--reference")
            .arg(&reference)
            .arg("--anchor")
            .arg("CHI")
            .arg("--inserted-role")
            .arg("INV:Investigator")
            .arg("--write-match-report")
            .arg(&report);
        command
    };

    command().assert().code(4);
    let original = fs::read(&report)?;
    let recorded: serde_json::Value =
        serde_json::from_slice(&original).expect("typed match report JSON");
    assert_eq!(recorded["outcome"], "low_confidence");
    assert_eq!(recorded["threshold"], 2.0);
    assert!(recorded["match_report"]["speakers"]["PAR0"]["reference_tokens"].is_number());
    assert!(recorded["match_report"]["speakers"]["PAR0"]["shared_tokens"].is_number());
    assert!(recorded["match_report"]["speakers"]["PAR1"]["union_tokens"].is_number());

    command()
        .assert()
        .code(1)
        .stderr(predicate::str::contains("Error creating match report"));
    assert_eq!(
        fs::read(&report)?,
        original,
        "retry must not replace evidence"
    );

    Ok(())
}

/// On a low-confidence reference-mode run, `--write-pending` records
/// a `PendingEntry` so the orchestrator can hand it to
/// `chatter adjudicate` in a later step. Exit code is still 4, the
/// pending file is the audit trail of refusals, not a success path.
///
/// Guards: Ordinary refusal and pending publication retain the same confidence outcome
/// Kind: journey
/// Not a type: CliHarness owns the admitted native program and isolated state. ConfidenceMatch
///   binds completed lexical evidence to its accepted/refused threshold state. Real pending and
///   override readers admit generated artifact schemas before typed field inspection, replacing
///   broad TOML substring checks. Alias and publication decisions have pure typed contracts, while
///   these journeys qualify native wiring and actual filesystem identity. Two native invocations
///   must first emit exit four with both speakers and no outputs, then publish exactly one typed
///   pending entry with threshold two, deterministic engine, exact drop/rename mapping and INV role
///   while withholding CHAT. Consolidation removes one harness and duplicated source writes.
/// State: [chatter-speaker-id-tests-state]
/// Concurrency: [chatter-speaker-id-tests-isolation]
#[test]
fn speaker_id_reference_writes_pending_on_low_confidence() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let donor = dir.path().join("donor.cha");
    let reference = dir.path().join("ref.cha");
    let pending = dir.path().join("pending.toml");
    let out = dir.path().join("out").join("donor.cha");
    fs::create_dir_all(out.parent().expect("output directory"))?;
    fs::write(&donor, FIX_DONOR_BORDERLINE)?;
    fs::write(&reference, FIX_REF_CHI_POND)?;

    harness
        .chatter_cmd()
        .args(["experimental", "speakers", "match"])
        .arg(&donor)
        .arg("--reference")
        .arg(&reference)
        .args(["--anchor", "CHI", "--inserted-role", "INV:Investigator"])
        .arg("-o")
        .arg(&out)
        .assert()
        .code(4)
        .stderr(
            predicate::str::contains("PAR0")
                .and(predicate::str::contains("PAR1"))
                .and(
                    predicate::str::contains("confidence")
                        .or(predicate::str::contains("margin"))
                        .or(predicate::str::contains("score")),
                ),
        );
    assert!(
        !out.exists(),
        "ordinary refusal must withhold relabeled output"
    );
    assert!(
        !pending.exists(),
        "ordinary refusal has no pending destination"
    );

    harness
        .chatter_cmd()
        .args(["experimental", "speakers", "match"])
        .arg(&donor)
        .arg("--reference")
        .arg(&reference)
        .arg("--anchor")
        .arg("CHI")
        .arg("--inserted-role")
        .arg("INV:Investigator")
        .arg("--write-pending")
        .arg(&pending)
        .arg("-o")
        .arg(&out)
        .assert()
        .code(4);

    // No relabeled output (low confidence = refused).
    assert!(
        !out.exists(),
        "low-confidence refusal must not produce an output file"
    );
    use talkbank_transform::adjudication::{PendingAdjudications, PendingKindData};
    use talkbank_transform::speaker_id::{DecisionEngine, SpeakerAction};
    let record = PendingAdjudications::read(&pending).expect("admitted native pending artifact");
    let [entry] = record.entries.as_slice() else {
        panic!("exactly one pending decision")
    };
    assert_eq!(entry.session_id, "donor");
    assert_eq!(entry.threshold_used, Some(2.0));
    assert_eq!(entry.engine, DecisionEngine::Deterministic);
    let PendingKindData::SpeakerIdLowConfidence { suggested } = &entry.data else {
        panic!("native low-confidence record")
    };
    // Authored multiset overlap is PAR1 8/16 versus PAR0 9/20.
    assert_eq!(
        suggested.mapping,
        std::collections::BTreeMap::from([
            ("PAR0".to_owned(), SpeakerAction::Rename),
            ("PAR1".to_owned(), SpeakerAction::Drop),
        ])
    );
    assert_eq!(suggested.adult_roles.len(), 1);
    assert_eq!(suggested.adult_roles["PAR0"].code, "INV");
    assert_eq!(
        suggested.adult_roles["PAR0"].tag,
        talkbank_model::StandardRole::Investigator
    );
    Ok(())
}

/// Reference fixture for the clean-winner CLI test: distinct
/// child-frogstory lexicon that one donor speaker will overwhelmingly
/// share and the other will not.
const FIX_REF_CHI_FROG: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child
@ID:\teng|frogstory|CHI|3;06.||||Target_Child|||
@Media:\tdonor, audio
*CHI:\twhere did the frog go . \u{15}0_2000\u{15}
*CHI:\tthe frog fell in the jar . \u{15}2500_4500\u{15}
*CHI:\twhere is my frog . \u{15}5000_6500\u{15}
@End
";

/// Donor fixture where PAR0 matches the child's lexicon
/// overwhelmingly (margin ≥ 3.0×) and PAR1 carries clinician-only
/// content. Mirrors the L2 `identify_mapping_clean_winner` fixture.
const FIX_DONOR_CLEAN_WINNER: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tPAR0 Participant, PAR1 Participant
@ID:\teng|frogstory|PAR0|||||Participant|||
@ID:\teng|frogstory|PAR1|||||Participant|||
@Media:\tdonor, audio
*PAR0:\twhere did the frog go . \u{15}0_2000\u{15}
*PAR1:\ttell me about the picture . \u{15}2000_2500\u{15}
*PAR0:\tthe frog fell in the jar . \u{15}2500_4500\u{15}
*PAR1:\tyes good . \u{15}4500_5000\u{15}
*PAR0:\twhere is my frog . \u{15}5000_6500\u{15}
*PAR1:\tthat is good . \u{15}6500_7000\u{15}
@End
";

/// A clean reference-mode decision can write both the replayable override and
/// the immutable support report in one run. The two artifacts answer different
/// questions: what mapping to replay, and how much lexical evidence supported
/// it.
///
/// Guards: Accepted native matching publishes coherent CHAT report and automatic override
/// Kind: journey
/// Not a type: CliHarness owns the admitted native program and isolated state. ConfidenceMatch
///   binds completed lexical evidence to its accepted/refused threshold state. Real pending and
///   override readers admit generated artifact schemas before typed field inspection, replacing
///   broad TOML substring checks. Alias and publication decisions have pure typed contracts, while
///   these journeys qualify native wiring and actual filesystem identity. The actual accepted
///   result must emit renamed CHAT, complete lexical JSON and one admitted automatic override with
///   the exact mapping and inserted role. Accepted state ownership cannot establish filesystem
///   publication and external serialization agreement.
/// State: [chatter-speaker-id-tests-state]
/// Concurrency: [chatter-speaker-id-tests-isolation]
#[test]
fn speaker_id_reference_writes_override_and_match_report() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let donor = dir.path().join("donor.cha");
    let reference = dir.path().join("ref.cha");
    let overrides = dir.path().join("batch.overrides.toml");
    let report = dir.path().join("attempt.json");
    let out = dir.path().join("out").join("donor.cha");
    fs::create_dir_all(out.parent().expect("output directory"))?;
    fs::write(&donor, FIX_DONOR_CLEAN_WINNER)?;
    fs::write(&reference, FIX_REF_CHI_FROG)?;

    harness
        .chatter_cmd()
        .args(["experimental", "speakers", "match"])
        .arg(&donor)
        .arg("--reference")
        .arg(&reference)
        .arg("--anchor")
        .arg("CHI")
        .arg("--inserted-role")
        .arg("INV:Investigator")
        .arg("--write-override")
        .arg(&overrides)
        .arg("--write-match-report")
        .arg(&report)
        .arg("-o")
        .arg(&out)
        .assert()
        .success();

    // Output file exists with PAR1 renamed to INV (PAR0 dropped).
    let relabeled = fs::read_to_string(&out)?;
    assert!(
        !relabeled.contains("*PAR0:"),
        "PAR0 utterances should be dropped (anchor match):\n{relabeled}"
    );
    assert!(
        !relabeled.contains("*PAR1:"),
        "PAR1 utterances should be renamed (no *PAR1: left):\n{relabeled}"
    );
    assert!(
        relabeled.contains("*INV:"),
        "PAR1 should be renamed to *INV: per --inserted-role:\n{relabeled}"
    );

    let recorded: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&report)?).expect("typed match report JSON");
    assert_eq!(recorded["outcome"], "accepted");
    assert_eq!(recorded["match_report"]["winner"], "PAR0");
    assert_eq!(recorded["match_report"]["margin"]["kind"], "finite");
    assert!(
        recorded["match_report"]["margin"]["ratio"]
            .as_f64()
            .is_some_and(|ratio| ratio >= 2.0)
    );
    assert!(
        recorded["match_report"]["speakers"]["PAR0"]["shared_tokens"]
            .as_u64()
            .is_some_and(|count| count > 0)
    );

    use talkbank_transform::speaker_id::{
        DecisionEngine, OverrideFile, OverrideMode, SpeakerAction,
    };
    let records =
        OverrideFile::read_or_default(&overrides).expect("admitted native override artifact");
    assert_eq!(records.session_ids().collect::<Vec<_>>(), ["donor"]);
    let entry = records.get("donor").expect("persisted automatic decision");
    assert_eq!(entry.mode, OverrideMode::Auto);
    assert_eq!(entry.engine, DecisionEngine::Deterministic);
    assert_eq!(
        entry.mapping,
        std::collections::BTreeMap::from([
            ("PAR0".to_owned(), SpeakerAction::Drop),
            ("PAR1".to_owned(), SpeakerAction::Rename),
        ])
    );
    assert_eq!(entry.adult_roles.len(), 1);
    assert_eq!(entry.adult_roles["PAR1"].code, "INV");
    assert_eq!(
        entry.adult_roles["PAR1"].tag,
        talkbank_model::StandardRole::Investigator
    );
    Ok(())
}

/// Pre-existing override-file fixture for the replay test. Records
/// a prior auto-decision for session `donor`: PAR0 was dropped (the
/// anchor match), PAR1 was renamed to INV. This is the kind of
/// entry that a batch orchestrator writes after a successful
/// reference-mode run; the replay path applies it verbatim without
/// re-running the Jaccard step.
const FIX_OVERRIDE_FILE: &str = r#"schema_version = 3

[donor]
mode = "auto"
adult_roles = { PAR1 = { code = "INV", tag = "Investigator" } }
mapping = { PAR0 = "drop", PAR1 = "rename" }
operator = "fixture"
decided_at = "2026-01-01T00:00:00Z"
engine = "deterministic"
"#;

/// Donor fixture (anonymous 2-speaker ASR output). Reused from the
/// explicit-mode smoke test; replay produces the identical mapping
/// without invoking the Jaccard algorithm.
const FIX_DONOR_REPLAY: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tPAR0 Participant, PAR1 Participant
@ID:\teng|corpus|PAR0|||||Participant|||
@ID:\teng|corpus|PAR1|||||Participant|||
@Media:\tdonor, audio
*PAR0:\tanchor turn one . \u{15}0_1000\u{15}
*PAR1:\tclinician turn . \u{15}1500_2500\u{15}
*PAR0:\tanchor turn two . \u{15}3000_4000\u{15}
@End
";

/// `chatter speaker-id` in override-file mode applies the recorded
/// decision for the named session: PAR0 utterances are dropped,
/// PAR1 utterances are renamed to *INV:. No reference file, no
/// Jaccard work, the prior adjudication is the source of truth.
///
/// Guards: Recorded override replay publishes exact admitted speaker mapping
/// Kind: journey
/// Not a type: CliHarness owns the admitted native program and isolated state. ConfidenceMatch
///   binds completed lexical evidence to its accepted/refused threshold state. Real pending and
///   override readers admit generated artifact schemas before typed field inspection, replacing
///   broad TOML substring checks. Alias and publication decisions have pure typed contracts, while
///   these journeys qualify native wiring and actual filesystem identity. The actual replay command
///   must apply the version-three record to its donor, preserving the authored clinician utterance
///   and reconciled INV participant header without a reference input.
/// State: [chatter-speaker-id-tests-state]
/// Concurrency: [chatter-speaker-id-tests-isolation]
#[test]
fn speaker_id_override_file_replay() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let donor = dir.path().join("donor.cha");
    let overrides = dir.path().join("batch.overrides.toml");
    let out = dir.path().join("out").join("donor.cha");
    fs::create_dir_all(out.parent().expect("output directory"))?;
    fs::write(&donor, FIX_DONOR_REPLAY)?;
    fs::write(&overrides, FIX_OVERRIDE_FILE)?;

    harness
        .chatter_cmd()
        .args(["experimental", "speakers", "replay"])
        .arg(&donor)
        .arg("--override-file")
        .arg(&overrides)
        .arg("--session-id")
        .arg("donor")
        .arg("-o")
        .arg(&out)
        .assert()
        .success();

    let relabeled = fs::read_to_string(&out)?;
    assert!(
        !relabeled.contains("*PAR0:"),
        "PAR0 utterances should be dropped per replay:\n{relabeled}"
    );
    assert!(
        !relabeled.contains("*PAR1:"),
        "PAR1 utterances should be renamed (no *PAR1: left):\n{relabeled}"
    );
    assert!(
        relabeled.contains("*INV:\tclinician turn ."),
        "PAR1 should be renamed to *INV: per replay's inserted_role:\n{relabeled}"
    );

    let participants_line = relabeled
        .lines()
        .find(|l| l.starts_with("@Participants:"))
        .expect("relabeled output missing @Participants header");
    assert!(
        !participants_line.contains("PAR0") && !participants_line.contains("PAR1"),
        "@Participants should not contain PAR0/PAR1 after replay: {participants_line}"
    );
    assert!(
        participants_line.contains("INV"),
        "@Participants should contain INV after replay: {participants_line}"
    );
    Ok(())
}
