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

//! Integration tests for `chatter adjudicate`.
//!
//! User contract: `book/src/architecture/adjudication-workflow.md`.
//! Each test exercises a real user-observable behavior via
//! `assert_cmd` subprocess.

use predicates::prelude::*;
use std::fs;
use talkbank_parser_tests::test_error::TestError;
use tempfile::tempdir;

use crate::common::CliHarness;
use talkbank_transform::speaker_id::{OverrideMode, SpeakerAction};

#[path = "adjudication_fixture.rs"]
mod fixture;

/// Pre-existing pending-adjudications fixture: one
/// speaker-id-low-confidence entry whose suggested mapping has
/// PAR0=drop, PAR1=rename to INV/Investigator.
const FIX_PENDING_ONE_SPEAKER_ID: &str = r#"schema_version = 3

[[entries]]
session_id = "session-102-t1"
kind = "speaker-id-low-confidence"
created_at = "2026-05-27T11:00:00Z"
engine = "deterministic"
threshold_used = 2.0
margin = 1.82

[entries.suggested]
adult_roles = { PAR1 = { code = "INV", tag = "Investigator" } }
mapping = { PAR0 = "drop", PAR1 = "rename" }

[entries.scores]
PAR0 = 0.6286
PAR1 = 0.3457
"#;

/// Scripted decision fixture: accept-suggested for the same
/// session, no note.
const FIX_SCRIPTED_ACCEPT_SUGGESTED: &str = r#"schema_version = 2

[[decisions]]
session_id = "session-102-t1"
kind = "speaker-id-low-confidence"
choice = { kind = "accept-suggested" }
"#;

#[derive(Clone, Copy)]
enum Alias {
    SamePath,
    DotPath,
    HardLink,
    Symlink,
}

const ALIASES: &[Alias] = &[
    Alias::SamePath,
    Alias::DotPath,
    Alias::HardLink,
    Alias::Symlink,
];

impl Alias {
    fn create(self, source: &std::path::Path) -> std::io::Result<std::path::PathBuf> {
        let alias = source.with_file_name("alias.toml");
        match self {
            Self::SamePath => Ok(source.to_path_buf()),
            Self::DotPath => Ok(source
                .parent()
                .unwrap()
                .join(".")
                .join(source.file_name().unwrap())),
            Self::HardLink => {
                fs::hard_link(source, &alias)?;
                Ok(alias)
            }
            Self::Symlink => {
                talkbank_repo::links::to_file(source, &alias)?;
                Ok(alias)
            }
        }
    }
}

// Test concurrency chatter-adjudication-tests-isolation: every child completes synchronously in
// its owned directory with isolated cache and configuration. Alias matrices reuse only immutable
// harness configuration. No process-wide environment permissions or signal state is changed.

/// A combined document is readable by both readers, but must not be rewritten
/// as pending output while it also serves as the operator's decision script.
/// Guards: Pending output refuses every native spelling of its decision input
/// Kind: contract
/// Not a type: Production destination admission retains native file identities before prompting or
///   writing. Adjudication completion consumes its decision source and requires all decisions to be
///   consumed before native publication. These proofs cannot freeze later filesystem observations
///   or admit raw operator bytes statically.  A combined current-version TOML file must refuse same
///   dot hardlink and Unix symlink role aliases without changing either name or creating overrides.
/// State: One isolated harness and one owned native directory per alias retain combined raw TOML
///   and both names. Native identity observation is the claim.
/// Concurrency: [chatter-adjudication-tests-isolation]
#[test]
fn adjudicate_refuses_pending_script_aliases() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    for alias in ALIASES {
        let dir = tempdir()?;
        let pending = dir.path().join("pending.toml");
        let overrides = dir.path().join("overrides.toml");
        let combined = format!(
            "{}\n{}",
            FIX_PENDING_ONE_SPEAKER_ID,
            FIX_SCRIPTED_ACCEPT_SUGGESTED.split_once('\n').unwrap().1,
        );
        fs::write(&pending, &combined)?;
        let script = alias.create(&pending)?;
        let output = harness
            .chatter_cmd()
            .args(["experimental", "review", "scripted"])
            .arg(&pending)
            .arg("--override-file")
            .arg(&overrides)
            .arg("--script")
            .arg(&script)
            .arg("--operator")
            .arg("operator")
            .output()?;
        assert_eq!(
            output.status.code(),
            Some(1),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(String::from_utf8_lossy(&output.stderr).contains("alias"));
        assert_eq!(fs::read_to_string(&pending)?, combined);
        assert_eq!(fs::read_to_string(&script)?, combined);
        assert!(
            !overrides.exists(),
            "refusal must not create an override file"
        );
    }
    Ok(())
}

/// Neither output may alias another role, even when the contents would fail
/// later schema admission. Interactive rejection must happen before prompting.
/// Guards: Override destination identity is checked before schema reads and prompting
/// Kind: contract
/// Not a type: Production destination admission retains native file identities before prompting or
///   writing. Adjudication completion consumes its decision source and requires all decisions to be
///   consumed before native publication. These proofs cannot freeze later filesystem observations
///   or admit raw operator bytes statically.  Pending and script role aliases must return status
///   one with an alias diagnostic and empty stdout while both inputs remain exact.
/// State: One isolated harness owns each alias case directory. Interactive refusal uses real
///   nonterminal child streams and must precede any prompt. Each case creates actual path or inode
///   aliases.
/// Concurrency: [chatter-adjudication-tests-isolation]
#[test]
fn adjudicate_refuses_override_aliases_before_reading_or_prompting() -> Result<(), TestError> {
    enum ProtectedRole {
        Pending,
        Script,
    }
    let harness = CliHarness::new()?;
    for role in [ProtectedRole::Pending, ProtectedRole::Script] {
        for alias in ALIASES {
            let dir = tempdir()?;
            let pending = dir.path().join("pending.toml");
            let script = dir.path().join("script.toml");
            fs::write(&pending, FIX_PENDING_ONE_SPEAKER_ID)?;
            fs::write(&script, FIX_SCRIPTED_ACCEPT_SUGGESTED)?;
            let protected = match role {
                ProtectedRole::Pending => &pending,
                ProtectedRole::Script => &script,
            };
            let overrides = alias.create(protected)?;
            let mut command = harness.chatter_cmd();
            command
                .args(["experimental", "review"])
                .arg(match role {
                    ProtectedRole::Pending => "interactive",
                    ProtectedRole::Script => "scripted",
                })
                .arg(&pending)
                .arg("--override-file")
                .arg(&overrides)
                .arg("--operator")
                .arg("operator");
            match role {
                ProtectedRole::Pending => {}
                ProtectedRole::Script => {
                    command.arg("--script").arg(&script);
                }
            }
            let output = command.output()?;
            assert_eq!(output.status.code(), Some(1));
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(stderr.contains("alias"), "{stderr}");
            assert!(output.stdout.is_empty(), "must refuse before prompting");
            assert_eq!(fs::read_to_string(&pending)?, FIX_PENDING_ONE_SPEAKER_ID);
            assert_eq!(fs::read_to_string(&script)?, FIX_SCRIPTED_ACCEPT_SUGGESTED);
        }
    }
    Ok(())
}

/// Missing inputs and identity inspection failures cannot manufacture an
/// admitted destination or create an override file.
/// Guards: Missing and uninspectable file roles refuse before creating overrides
/// Kind: contract
/// Not a type: Production destination admission retains native file identities before prompting or
///   writing. Adjudication completion consumes its decision source and requires all decisions to be
///   consumed before native publication. These proofs cannot freeze later filesystem observations
///   or admit raw operator bytes statically.  Missing pending or script paths a file-as-parent
///   target and an absent output parent must preserve both retained inputs and report identity
///   failure.
/// State: One isolated harness and four owned directories supply actual filesystem lookup failures.
///   Existing pending and script bytes remain available for post-child readback.
/// Concurrency: [chatter-adjudication-tests-isolation]
#[test]
fn adjudicate_identity_failures_preserve_inputs() -> Result<(), TestError> {
    enum Failure {
        MissingPending,
        MissingScript,
        UninspectableOverrides,
        MissingOverrideParent,
    }
    let harness = CliHarness::new()?;
    for failure in [
        Failure::MissingPending,
        Failure::MissingScript,
        Failure::UninspectableOverrides,
        Failure::MissingOverrideParent,
    ] {
        let dir = tempdir()?;
        let pending = dir.path().join("pending.toml");
        let script = dir.path().join("script.toml");
        let overrides = dir.path().join("overrides.toml");
        fs::write(&pending, FIX_PENDING_ONE_SPEAKER_ID)?;
        fs::write(&script, FIX_SCRIPTED_ACCEPT_SUGGESTED)?;
        let (pending_arg, script_arg, override_arg) = match failure {
            Failure::MissingPending => (
                dir.path().join("missing.toml"),
                script.clone(),
                overrides.clone(),
            ),
            Failure::MissingScript => (
                pending.clone(),
                dir.path().join("missing.toml"),
                overrides.clone(),
            ),
            Failure::UninspectableOverrides => (
                pending.clone(),
                script.clone(),
                script.join("overrides.toml"),
            ),
            Failure::MissingOverrideParent => (
                pending.clone(),
                script.clone(),
                dir.path().join("missing-parent").join("overrides.toml"),
            ),
        };
        let output = harness
            .chatter_cmd()
            .args(["experimental", "review", "scripted"])
            .arg(pending_arg)
            .arg("--override-file")
            .arg(override_arg)
            .arg("--script")
            .arg(script_arg)
            .arg("--operator")
            .arg("operator")
            .output()?;
        assert_eq!(output.status.code(), Some(1));
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("identity"), "{stderr}");
        assert_eq!(fs::read_to_string(&pending)?, FIX_PENDING_ONE_SPEAKER_ID);
        assert_eq!(fs::read_to_string(&script)?, FIX_SCRIPTED_ACCEPT_SUGGESTED);
        assert!(!overrides.exists());
    }
    Ok(())
}

/// Predictable staging names must not claim or follow existing sibling files.
/// Guards: Native staging preserves preexisting file hardlink and symlink siblings
/// Kind: contract
/// Not a type: Production destination admission retains native file identities before prompting or
///   writing. Adjudication completion consumes its decision source and requires all decisions to be
///   consumed before native publication. These proofs cannot freeze later filesystem observations
///   or admit raw operator bytes statically.  Real publication must resolve the queue and publish
///   the source session while all predictable temporary sibling names retain unrelated bytes and
///   the operator script is unchanged.
/// State: One isolated harness owns directories with actual regular hardlink and Unix symlink
///   siblings. Typed readers observe both published TOML documents after each native completion.
/// Concurrency: [chatter-adjudication-tests-isolation]
#[test]
fn adjudicate_preserves_existing_temporary_siblings() -> Result<(), TestError> {
    enum ExistingSibling {
        File,
        HardLink,
        Symlink,
    }
    let harness = CliHarness::new()?;
    for kind in [
        ExistingSibling::File,
        ExistingSibling::HardLink,
        ExistingSibling::Symlink,
    ] {
        let dir = tempdir()?;
        let pending = dir.path().join("pending.toml");
        let overrides = dir.path().join("overrides.toml");
        let scripted = dir.path().join("scripted.toml");
        fs::write(&pending, FIX_PENDING_ONE_SPEAKER_ID)?;
        fs::write(&scripted, FIX_SCRIPTED_ACCEPT_SUGGESTED)?;
        let evidence = b"unrelated retained evidence";
        let victim = dir.path().join("retained.txt");
        fs::write(&victim, evidence)?;
        let siblings = [
            pending.with_extension("toml.tmp"),
            overrides.with_extension("toml.tmp"),
        ];
        for sibling in &siblings {
            match kind {
                ExistingSibling::File => fs::write(sibling, evidence)?,
                ExistingSibling::HardLink => fs::hard_link(&victim, sibling)?,
                ExistingSibling::Symlink => talkbank_repo::links::to_file(&victim, sibling)?,
            }
        }
        harness
            .chatter_cmd()
            .args(["experimental", "review", "scripted"])
            .arg(&pending)
            .arg("--override-file")
            .arg(&overrides)
            .arg("--script")
            .arg(&scripted)
            .arg("--operator")
            .arg("operator")
            .assert()
            .success();
        assert_eq!(fs::read(&victim)?, evidence);
        for sibling in &siblings {
            assert_eq!(
                fs::read(sibling)?,
                evidence,
                "existing sibling was changed or removed"
            );
        }
        assert_eq!(
            fs::read_to_string(&scripted)?,
            FIX_SCRIPTED_ACCEPT_SUGGESTED
        );
        assert!(
            talkbank_transform::adjudication::PendingAdjudications::read(&pending)
                .expect("published pending document")
                .entries
                .is_empty()
        );
        assert!(
            talkbank_transform::speaker_id::OverrideFile::read(&overrides)
                .expect("published overrides")
                .get("session-102-t1")
                .is_some()
        );
    }
    Ok(())
}

/// A complete pending queue cannot silently discard extra scripted decisions.
/// Guards: Unconsumed scripted decisions refuse both persistent file mutations
/// Kind: contract
/// Not a type: Production destination admission retains native file identities before prompting or
///   writing. Adjudication completion consumes its decision source and requires all decisions to be
///   consumed before native publication. These proofs cannot freeze later filesystem observations
///   or admit raw operator bytes statically.  A duplicated decision or nonempty script against an
///   empty queue must return status two and preserve all three raw documents. An empty current
///   script and queue must complete.
/// State: One isolated harness and directory carry actual current-schema pending script and
///   preexisting override files. Three synchronous native commands exercise source completion and
///   publication refusal.
/// Concurrency: [chatter-adjudication-tests-isolation]
#[test]
fn adjudicate_unused_script_decisions_preserve_files() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let pending = dir.path().join("pending.toml");
    let scripted = dir.path().join("scripted.toml");
    let overrides = dir.path().join("overrides.toml");
    let existing = "# retain this evidence on refusal\nschema_version = 3\n";
    let decision = FIX_SCRIPTED_ACCEPT_SUGGESTED
        .split_once("[[decisions]]")
        .expect("retained decision fixture")
        .1;
    let trailing = format!("{FIX_SCRIPTED_ACCEPT_SUGGESTED}\n[[decisions]]{decision}");
    for (requests, script) in [
        (FIX_PENDING_ONE_SPEAKER_ID, trailing.as_str()),
        (
            "schema_version = 3\nentries = []\n",
            FIX_SCRIPTED_ACCEPT_SUGGESTED,
        ),
    ] {
        fs::write(&pending, requests)?;
        fs::write(&scripted, script)?;
        fs::write(&overrides, existing)?;
        harness
            .chatter_cmd()
            .args(["experimental", "review", "scripted"])
            .arg(&pending)
            .arg("--override-file")
            .arg(&overrides)
            .arg("--script")
            .arg(&scripted)
            .arg("--operator")
            .arg("operator")
            .assert()
            .code(2)
            .stderr(predicates::str::contains("unconsumed scripted decision"));
        assert_eq!(fs::read_to_string(&pending)?, requests);
        assert_eq!(fs::read_to_string(&overrides)?, existing);
        assert_eq!(fs::read_to_string(&scripted)?, script);
    }
    // No pending requests and no scripted decisions is a completed empty run.
    fs::write(&pending, "schema_version = 3\nentries = []\n")?;
    fs::write(&scripted, "schema_version = 2\ndecisions = []\n")?;
    harness
        .chatter_cmd()
        .args(["experimental", "review", "scripted"])
        .arg(&pending)
        .arg("--override-file")
        .arg(&overrides)
        .arg("--script")
        .arg(&scripted)
        .arg("--operator")
        .arg("operator")
        .assert()
        .success();
    Ok(())
}

/// Script versions are admitted before either persistent document can change.
/// Guards: Obsolete script schema refuses before persistent documents change
/// Kind: contract
/// Not a type: Production destination admission retains native file identities before prompting or
///   writing. Adjudication completion consumes its decision source and requires all decisions to be
///   consumed before native publication. These proofs cannot freeze later filesystem observations
///   or admit raw operator bytes statically.  A real version-one file must report current-version
///   refusal with status one and retain exact pending and override bytes. In-memory admission
///   covers all scalar version cases.
/// State: One isolated child harness owns an obsolete decision file current pending input and
///   protected overrides. No interactive resource or network is used.
/// Concurrency: [chatter-adjudication-tests-isolation]
#[test]
fn adjudicate_script_schema_admission_preserves_files() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let pending = dir.path().join("pending.toml");
    let scripted = dir.path().join("scripted.toml");
    let overrides = dir.path().join("overrides.toml");
    let existing = "# retain this evidence on refusal\nschema_version = 3\n";

    let rejected = FIX_SCRIPTED_ACCEPT_SUGGESTED
        .strip_prefix("schema_version = 2")
        .expect("current scripted fixture header");
    let rejected = format!("schema_version = 1{rejected}");
    fs::write(&pending, FIX_PENDING_ONE_SPEAKER_ID)?;
    fs::write(&overrides, existing)?;
    fs::write(&scripted, rejected)?;
    harness
        .chatter_cmd()
        .args([
            "experimental",
            "review",
            "scripted",
            "--operator",
            "fixture",
        ])
        .arg(&pending)
        .arg("--override-file")
        .arg(&overrides)
        .arg("--script")
        .arg(&scripted)
        .assert()
        .code(1)
        .stderr(predicates::str::contains("supported version is 2"));
    assert_eq!(fs::read_to_string(&pending)?, FIX_PENDING_ONE_SPEAKER_ID);
    assert_eq!(fs::read_to_string(&overrides)?, existing);

    Ok(())
}

/// Wire-boundary refusal must not publish a decision lacking a rename role.
/// Guards: Raw missing rename role cannot publish an override decision
/// Kind: contract
/// Not a type: Production destination admission retains native file identities before prompting or
///   writing. Adjudication completion consumes its decision source and requires all decisions to be
///   consumed before native publication. These proofs cannot freeze later filesystem observations
///   or admit raw operator bytes statically.  An explicitly anchored empty adult_roles mutation
///   must return status two naming invalid decision mapping retain pending bytes and leave
///   overrides absent.
/// State: One isolated harness and directory retain current script bytes and an actually mutated
///   pending file. Native refusal and absent publication are observed after child completion.
/// Concurrency: [chatter-adjudication-tests-isolation]
#[test]
fn adjudicate_missing_role_preserves_files() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let pending = dir.path().join("pending.toml");
    let scripted = dir.path().join("scripted.toml");
    let overrides = dir.path().join("batch.overrides.toml");
    let (head, tail) = FIX_PENDING_ONE_SPEAKER_ID
        .split_once("adult_roles = { PAR1 = { code = \"INV\", tag = \"Investigator\" } }")
        .expect("authored rename role anchor");
    let invalid = format!("{head}adult_roles = {{}}{tail}");
    fs::write(&pending, &invalid)?;
    fs::write(&scripted, FIX_SCRIPTED_ACCEPT_SUGGESTED)?;
    harness
        .chatter_cmd()
        .args(["experimental", "review", "scripted"])
        .arg(&pending)
        .arg("--override-file")
        .arg(&overrides)
        .arg("--script")
        .arg(&scripted)
        .arg("--operator")
        .arg("test-fixture")
        .assert()
        .code(2)
        .stderr(predicates::str::contains("invalid decision mapping"));
    assert_eq!(fs::read_to_string(&pending)?, invalid);
    assert!(
        !overrides.exists(),
        "refused override must not be published"
    );
    Ok(())
}

// Test concurrency chatter-adjudication-tests-isolation-2: the consuming fixture retains its
// directory and adapter through completion and typed publication admission. Each test owns its PTY
// and child. The terminal harness synchronizes on the actual prompt and reaps the child.

/// `chatter adjudicate --interactive` reads operator responses from
/// stdin one line per pending entry. `"accept"` (or `"a"`) on a
/// speaker-id-low-confidence entry signals `AcceptSuggested`. The
/// adjudication core, override file write, and pending rewrite all
/// behave exactly the same as the scripted-mode path (cycle 18),
/// only the `Prompter` implementation differs.
#[cfg(unix)]
/// Guards: Terminal accept publishes the original drop rename suggestion
/// Kind: journey
/// Not a type: The private fixture module exposes source-selected Speaker MultiAdult and ParentRole
///   capabilities. Each consumes into its permitted native review operation. Only successful child
///   completion followed by actual empty-queue and matching-session readback constructs
///   ResolvedReview. Its recorded outcome stays with the producing fixture.  Actual accept bytes
///   sent after the real prompt must publish explicit INV Investigator preserve drop and rename
///   actions and record the exact operator.
/// State: A source-selected single-speaker fixture owns its harness directory pending file and real
///   PTY. Terminal answer and publication use their native adapters.
/// Concurrency: [chatter-adjudication-tests-isolation-2]
#[test]
fn adjudicate_interactive_accepts_suggested() -> Result<(), TestError> {
    let result = fixture::speaker()?.accept("interactive-fixture");
    let accepted = result.accepted();
    assert!(matches!(accepted.mode, OverrideMode::Explicit));
    assert_eq!(accepted.operator, "interactive-fixture");
    assert_eq!(accepted.mapping["PAR0"], SpeakerAction::Drop);
    assert_eq!(accepted.mapping["PAR1"], SpeakerAction::Rename);
    assert_eq!(accepted.adult_roles["PAR1"].code, "INV");
    assert_eq!(
        accepted.adult_roles["PAR1"].tag,
        talkbank_model::StandardRole::Investigator
    );
    Ok(())
}

/// Pre-existing pending-adjudications fixture: one
/// speaker-id-low-confidence entry with TWO adult verdicts in a single
/// entry's `adult_roles` map, PAR0 renamed to INV/Investigator and
/// PAR1 renamed to FAT/Father (Task 8's multi-adult representation,
/// which replaced the earlier single shared `inserted_role` field).
const FIX_PENDING_MULTI_ADULT: &str = r#"schema_version = 3

[[entries]]
session_id = "session-410-multi-adult"
kind = "speaker-id-low-confidence"
created_at = "2026-05-27T11:00:00Z"
engine = "deterministic"
threshold_used = 2.0
margin = 1.82

[entries.suggested]
adult_roles = { PAR0 = { code = "INV", tag = "Investigator" }, PAR1 = { code = "FAT", tag = "Father" } }
mapping = { PAR0 = "rename", PAR1 = "rename" }

[entries.scores]
PAR0 = 0.6286
PAR1 = 0.5457
"#;

/// Scripted decision fixture: accept-suggested for the multi-adult
/// session, no note.
const FIX_SCRIPTED_ACCEPT_SUGGESTED_MULTI_ADULT: &str = r#"schema_version = 2

[[decisions]]
session_id = "session-410-multi-adult"
kind = "speaker-id-low-confidence"
choice = { kind = "accept-suggested" }
"#;

/// `chatter adjudicate --scripted` on a multi-adult
/// speaker-id-low-confidence entry (Task 8's `adult_roles` map) must
/// carry BOTH adult role assignments into the override file, not
/// collapse to a single shared role. This is the subprocess-level
/// counterpart to the unit-level
/// `apply_decision_accept_suggested_preserves_full_adult_roles_map`
/// test in `talkbank-transform`; this test exercises the real CLI
/// binary's file-I/O glue end to end.
/// Guards: Scripted acceptance publishes both distinct adult roles intact
/// Kind: journey
/// Not a type: The private fixture module exposes source-selected Speaker MultiAdult and ParentRole
///   capabilities. Each consumes into its permitted native review operation. Only successful child
///   completion followed by actual empty-queue and matching-session readback constructs
///   ResolvedReview. Its recorded outcome stays with the producing fixture.  A current script must
///   publish PAR0 INV Investigator and PAR1 FAT Father as separate rename actions with the exact
///   operator and explicit mode.
/// State: A source-selected multi-adult fixture owns its harness directory pending and script bytes
///   plus actual output files. Script preservation and typed readback follow native success.
/// Concurrency: [chatter-adjudication-tests-isolation-2]
#[test]
fn adjudicate_scripted_accepts_suggested_multi_adult() -> Result<(), TestError> {
    let result = fixture::multi_adult()?.accept("test-fixture-multi-adult")?;
    let accepted = result.accepted();
    assert!(matches!(accepted.mode, OverrideMode::Explicit));
    assert_eq!(accepted.operator, "test-fixture-multi-adult");
    assert_eq!(accepted.mapping.len(), 2);
    assert_eq!(accepted.adult_roles.len(), 2);
    for (speaker, code, tag) in [("PAR0", "INV", "Investigator"), ("PAR1", "FAT", "Father")] {
        assert_eq!(accepted.mapping[speaker], SpeakerAction::Rename);
        assert_eq!(accepted.adult_roles[speaker].code, code);
        assert_eq!(accepted.adult_roles[speaker].tag.as_str(), tag);
    }
    Ok(())
}

/// Pre-existing pending-adjudications fixture with a parent-role-lookup
/// entry. The pipeline identified a parent speaker but doesn't know
/// whether to label them `MOT`, `FAT`, or another role.
#[cfg(unix)]
const FIX_PENDING_PARENT_ROLE: &str = r#"schema_version = 3

[[entries]]
session_id = "session-307-parent"
created_at = "2026-05-27T12:00:00Z"
engine = "deterministic"
kind = "parent-role-lookup"
donor_speaker = "PAR"

[entries.speaker_mapping]
PAR = "rename"
"#;

/// `chatter experimental review interactive` parses `choose SPK:CODE:TAG
/// [SPK:CODE:TAG ...] [optional note]` lines for parent-role-lookup
/// pending entries. The operator types the role on stdin; the override
/// file records the chosen role paired with the pre-set speaker mapping.
#[cfg(unix)]
/// Guards: Terminal parent choice records the selected role and complete note
/// Kind: journey
/// Not a type: The private fixture module exposes source-selected Speaker MultiAdult and ParentRole
///   capabilities. Each consumes into its permitted native review operation. Only successful child
///   completion followed by actual empty-queue and matching-session readback constructs
///   ResolvedReview. Its recorded outcome stays with the producing fixture.  Actual choose bytes
///   must publish PAR MOT Mother with the pending rename action and exact contributor-data-sheet
///   note and operator.
/// State: A source-selected parent-role fixture owns its harness directory pending file and real
///   PTY. Prompt synchronization and native typed document readback qualify the route.
/// Concurrency: [chatter-adjudication-tests-isolation-2]
#[test]
fn adjudicate_interactive_chooses_role() -> Result<(), TestError> {
    let result = fixture::parent()?.choose("parent-role-fixture");
    let accepted = result.accepted();
    assert_eq!(accepted.operator, "parent-role-fixture");
    assert_eq!(accepted.mapping["PAR"], SpeakerAction::Rename);
    assert_eq!(accepted.adult_roles["PAR"].code, "MOT");
    assert_eq!(
        accepted.adult_roles["PAR"].tag,
        talkbank_model::StandardRole::Mother
    );
    assert_eq!(accepted.note.as_deref(), Some("contributor data sheet"));
    Ok(())
}

/// `chatter adjudicate --interactive` parses `override SPK:CODE:TAG
/// [SPK:CODE:TAG ...] SPK=action [SPK=action ...] [note...]` lines for
/// speaker-id-low-confidence entries. This is the interactive
/// counterpart of cycle 20's `OverrideMapping` decision: the
/// operator looked at the algorithm's suggestion, decided it was
/// wrong, and supplies the mapping + per-speaker roles directly.
#[cfg(unix)]
/// Guards: Terminal override replaces the suggestion and preserves the operator note
/// Kind: journey
/// Not a type: The private fixture module exposes source-selected Speaker MultiAdult and ParentRole
///   capabilities. Each consumes into its permitted native review operation. Only successful child
///   completion followed by actual empty-queue and matching-session readback constructs
///   ResolvedReview. Its recorded outcome stays with the producing fixture.  Actual override bytes
///   must swap the two actions publish PAR0 MOT Mother and retain the whole audio-review note and
///   exact operator in explicit mode.
/// State: A source-selected single-speaker fixture owns native files isolated command configuration
///   and a PTY. Raw interactive bytes are sent only after the observed prompt.
/// Concurrency: [chatter-adjudication-tests-isolation-2]
#[test]
fn adjudicate_interactive_override_mapping() -> Result<(), TestError> {
    let result = fixture::speaker()?.override_mapping("override-fixture");
    let accepted = result.accepted();
    assert!(matches!(accepted.mode, OverrideMode::Explicit));
    assert_eq!(accepted.mapping["PAR0"], SpeakerAction::Rename);
    assert_eq!(accepted.mapping["PAR1"], SpeakerAction::Drop);
    assert_eq!(accepted.adult_roles["PAR0"].code, "MOT");
    assert_eq!(
        accepted.adult_roles["PAR0"].tag,
        talkbank_model::StandardRole::Mother
    );
    assert_eq!(accepted.note.as_deref(), Some("audio review confirms swap"));
    assert_eq!(accepted.operator, "override-fixture");
    Ok(())
}

// A retained PTY prevents EOF from racing the operator response.
#[cfg(unix)]
trait TerminalReview {
    fn at_terminal(&self) -> crate::common::terminal::RunningTerminal;
}
#[cfg(unix)]
impl TerminalReview for assert_cmd::Command {
    fn at_terminal(&self) -> crate::common::terminal::RunningTerminal {
        let mut command = std::process::Command::new(self.get_program());
        command.args(self.get_args());
        for (name, value) in self.get_envs() {
            match value {
                Some(value) => {
                    command.env(name, value);
                }
                None => {
                    command.env_remove(name);
                }
            }
        }
        if let Some(directory) = self.get_current_dir() {
            command.current_dir(directory);
        }
        crate::common::terminal::Pty::open()
            .launch(command, crate::common::terminal::TerminalOutput::Terminal)
    }
}

/// Guards: Interactive review refuses piped decisions and preserves pending work
/// Kind: contract
/// Not a type: Production destination admission retains native file identities before prompting or
///   writing. Adjudication completion consumes its decision source and requires all decisions to be
///   consumed before native publication. These proofs cannot freeze later filesystem observations
///   or admit raw operator bytes statically.  Actual piped accept bytes must fail with status two
///   and the terminal requirement before pending mutation or override creation.
/// State: One isolated harness and directory retain pending input. The real child stdin pipe and
///   captured stderr qualify terminal detection. No PTY is supplied.
/// Concurrency: [chatter-adjudication-tests-isolation]
#[test]
fn interactive_review_refuses_a_pipe_without_touching_inputs() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let directory = tempdir()?;
    let pending = directory.path().join("pending.toml");
    let overrides = directory.path().join("overrides.toml");
    fs::write(&pending, FIX_PENDING_ONE_SPEAKER_ID)?;
    harness
        .chatter_cmd()
        .args(["experimental", "review", "interactive"])
        .arg(&pending)
        .arg("--override-file")
        .arg(&overrides)
        .args(["--operator", "fixture"])
        .write_stdin("accept\n")
        .assert()
        .code(2)
        .stderr(predicate::str::contains("requires a terminal"));
    assert_eq!(fs::read_to_string(&pending)?, FIX_PENDING_ONE_SPEAKER_ID);
    assert!(!overrides.exists());
    Ok(())
}
