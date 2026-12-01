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

//! Stateful integration coverage for `chatter` runtime seams.

use std::fs;
use std::path::Path;

use serde_json::Value;
use talkbank_parser_tests::test_error::TestError;
use tempfile::tempdir;

use crate::common::json_output::CompletedValidation;
use crate::common::{
    CliHarness, assert_failure, assert_success, parse_json, stderr_string, stdout_string,
    write_fixture,
};

const VALID_CHAT: &str = "@UTF8
@Begin
@Languages:	eng
@Participants:	CHI Target_Child
@ID:	eng|corpus|CHI|2;06.|male|||Target_Child|||
*CHI:	hello world .
%mor:	n|hello n|world .
@End
";

const INVALID_CHAT_MISSING_END: &str = "@UTF8
@Begin
@Languages:	eng
@Participants:	CHI Child
@ID:	eng|corpus|CHI|||||Child|||
*CHI:	hello .
";

const CHAT_WITH_ALIGNMENT_ERROR: &str = "@UTF8
@Begin
@Languages:	eng
@Participants:	CHI Target_Child
@ID:	eng|corpus|CHI|2;06.|male|||Target_Child|||
*CHI:	I want cookie .
%mor:	pro|I v|want .
@Comment:	ERROR: Missing n|cookie in %mor
@End
";

fn parse_json_lines_file(path: &Path) -> Result<Vec<Value>, TestError> {
    crate::common::parse_json_lines(&fs::read(path)?)
}

fn cache_stats_json(harness: &CliHarness) -> Result<Value, TestError> {
    let stats = harness.run_output(&["cache", "stats", "--format", "json"])?;
    assert_success(&stats, "cache stats --format json");
    parse_json(&stats)
}

// Test concurrency chatter-stateful-cli-integration-isolation: each journey is sequential within
// isolated test roots. Unix-only link contracts use platform cfg. All environment overrides are
// child-local.

// Test state chatter-stateful-cli-integration-state: unique native harness homes, caches and
// temporary corpus trees. Alias contracts require actual inode or symlink behavior. Cache
// contracts deliberately retain actual SQLite for cross-process persistence.

/// Guards: Audit reuses valid cache rows and reexamines invalid rows
/// Kind: journey
/// Not a type: CliHarness binds executable selection and isolated native state. AuditAlias closes
///   same-path, hard-link and symbolic-link setup. Cache verdict policy already has a typed
///   in-memory double in the runner contracts. These native journeys qualify real command wiring
///   and SQLite/filesystem effects. CompletedValidation consumes single-file streams before
///   exposing cache observations. Actual primed SQLite state must yield one cache hit and one miss,
///   publish only the invalid file record and retain exactly two database entries across child
///   processes.
/// State: [chatter-stateful-cli-integration-state]
/// Concurrency: [chatter-stateful-cli-integration-isolation]
#[test]
fn audit_mode_reuses_cached_valid_results_without_cache_writes() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let corpus = dir.path().join("corpus");
    fs::create_dir_all(&corpus)?;
    write_fixture(&corpus, "good.cha", VALID_CHAT)?;
    write_fixture(&corpus, "bad.cha", INVALID_CHAT_MISSING_END)?;

    let priming = harness.run_validate(&corpus, &["--format", "json"])?;
    assert_failure(&priming, "prime mixed corpus cache");
    let initial_stats = cache_stats_json(&harness)?;
    assert_eq!(initial_stats["total_entries"].as_u64(), Some(2));

    let audit_path = dir.path().join("audit.jsonl");
    let mut audit_cmd = harness.chatter_cmd();
    audit_cmd
        .arg("validate")
        .arg(&corpus)
        .arg("--audit")
        .arg(&audit_path);
    let audit = audit_cmd.output()?;

    assert_failure(&audit, "validate --audit with primed cache");
    let stdout = stdout_string(&audit);
    assert!(
        stdout.contains("Cache hits: 1"),
        "audit run should report one cached valid file\nstdout:\n{}",
        stdout
    );
    assert!(
        stdout.contains("Cache misses: 1"),
        "audit run should reprocess the cached-invalid file\nstdout:\n{}",
        stdout
    );

    let records = parse_json_lines_file(&audit_path)?;
    assert_eq!(
        records.len(),
        1,
        "audit should emit one record for the invalid file"
    );
    assert_eq!(
        records[0]["file"]
            .as_str()
            .map(|path| path.ends_with("bad.cha")),
        Some(true)
    );

    let final_stats = cache_stats_json(&harness)?;
    assert_eq!(final_stats["total_entries"].as_u64(), Some(2));

    Ok(())
}

/// Guards: Completed audit publication replaces an existing report exactly
/// Kind: contract
/// Not a type: CliHarness binds executable selection and isolated native state. AuditAlias closes
///   same-path, hard-link and symbolic-link setup. Cache verdict policy already has a typed
///   in-memory double in the runner contracts. These native journeys qualify real command wiring
///   and SQLite/filesystem effects. CompletedValidation consumes single-file streams before
///   exposing cache observations. The real staged writer must replace stale report bytes with one
///   valid E502 JSONL record after a complete invalid-corpus run.
/// State: [chatter-stateful-cli-integration-state]
/// Concurrency: [chatter-stateful-cli-integration-isolation]
#[test]
fn audit_mode_overwrites_existing_output_file() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let corpus = dir.path().join("audit-corpus");
    fs::create_dir_all(&corpus)?;
    write_fixture(&corpus, "bad.cha", INVALID_CHAT_MISSING_END)?;

    let audit_path = dir.path().join("audit.jsonl");
    fs::write(&audit_path, "stale output\n")?;

    let mut audit_cmd = harness.chatter_cmd();
    audit_cmd
        .arg("validate")
        .arg(&corpus)
        .arg("--audit")
        .arg(&audit_path);
    let audit = audit_cmd.output()?;

    assert_failure(&audit, "validate --audit should fail on invalid corpus");
    let audit_text = fs::read_to_string(&audit_path)?;
    assert!(
        !audit_text.contains("stale output"),
        "audit output should overwrite any pre-existing file contents"
    );

    let records = parse_json_lines_file(&audit_path)?;
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["code"].as_str(), Some("E502"));

    Ok(())
}

enum AuditAlias {
    SamePath,
    HardLink,
    #[cfg(unix)]
    SymbolicLink,
}

/// Guards: Unreadable source reaches native audit accounting and stderr
/// Kind: contract
/// Not a type: CliHarness binds executable selection and isolated native state. AuditAlias closes
///   same-path, hard-link and symbolic-link setup. Cache verdict policy already has a typed
///   in-memory double in the runner contracts. These native journeys qualify real command wiring
///   and SQLite/filesystem effects. CompletedValidation consumes single-file streams before
///   exposing cache observations. A genuinely missing source path must return exit one, name the
///   path and read failure, publish an empty report and count one failed file in text output.
/// State: [chatter-stateful-cli-integration-state]
/// Concurrency: [chatter-stateful-cli-integration-isolation]
#[test]
fn audit_mode_reports_unreadable_input_on_stderr() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let directory = tempdir()?;
    let missing = directory.path().join("missing-input.cha");
    let report = directory.path().join("audit.jsonl");
    let output = harness
        .chatter_cmd()
        .arg("validate")
        .arg(&missing)
        .arg("--audit")
        .arg(&report)
        .output()?;
    assert_eq!(output.status.code(), Some(1));
    let stderr = stderr_string(&output);
    assert!(stderr.contains("missing-input.cha"), "{stderr}");
    assert!(stderr.contains("read error"), "{stderr}");
    assert!(fs::read(&report)?.is_empty());
    assert!(stdout_string(&output).contains("Files that failed: 1"));
    Ok(())
}

fn audit_alias_preserves_input(alias: AuditAlias) -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let directory = tempdir()?;
    let corpus = directory.path().join("corpus");
    fs::create_dir(&corpus)?;
    let source = include_str!("../../../../corpus/reference/core/basic-conversation.cha");
    let input = write_fixture(&corpus, "source.cha", source)?;
    let (argument, report) = match alias {
        AuditAlias::SamePath => (input.clone(), input.clone()),
        AuditAlias::HardLink => {
            let report = directory.path().join("alias.jsonl");
            fs::hard_link(&input, &report)?;
            // Directory discovery must protect every transcript it found.
            (corpus, report)
        }
        #[cfg(unix)]
        AuditAlias::SymbolicLink => {
            let report = directory.path().join("alias.jsonl");
            std::os::unix::fs::symlink(&input, &report)?;
            (input.clone(), report)
        }
    };
    let output = harness
        .chatter_cmd()
        .arg("validate")
        .arg(argument)
        .arg("--audit")
        .arg(&report)
        .output()?;

    assert_eq!(output.status.code(), Some(1));
    assert!(stderr_string(&output).contains("audit output aliases input"));
    assert_eq!(fs::read(&input)?, source.as_bytes());
    assert_eq!(fs::read(&report)?, source.as_bytes());
    assert!(!stdout_string(&output).contains("Found 1 files to validate"));
    Ok(())
}

/// Guards: Same-path audit destination is refused before source mutation
/// Kind: contract
/// Not a type: CliHarness binds executable selection and isolated native state. AuditAlias closes
///   same-path, hard-link and symbolic-link setup. Cache verdict policy already has a typed
///   in-memory double in the runner contracts. These native journeys qualify real command wiring
///   and SQLite/filesystem effects. CompletedValidation consumes single-file streams before
///   exposing cache observations. Real argument admission must reject an output path equal to the
///   source and preserve its exact bytes before validation discovery starts.
/// State: [chatter-stateful-cli-integration-state]
/// Concurrency: [chatter-stateful-cli-integration-isolation]
#[test]
fn audit_mode_refuses_input_as_report_before_truncation() -> Result<(), TestError> {
    audit_alias_preserves_input(AuditAlias::SamePath)
}

/// Guards: Hard-linked audit destination preserves every discovered source
/// Kind: contract
/// Not a type: CliHarness binds executable selection and isolated native state. AuditAlias closes
///   same-path, hard-link and symbolic-link setup. Cache verdict policy already has a typed
///   in-memory double in the runner contracts. These native journeys qualify real command wiring
///   and SQLite/filesystem effects. CompletedValidation consumes single-file streams before
///   exposing cache observations. Real inode identity across a directory-discovered input and
///   report alias must be refused before any source or alias bytes change.
/// State: [chatter-stateful-cli-integration-state]
/// Concurrency: [chatter-stateful-cli-integration-isolation]
#[test]
fn audit_mode_refuses_hard_link_to_directory_discovered_input() -> Result<(), TestError> {
    audit_alias_preserves_input(AuditAlias::HardLink)
}

#[cfg(unix)]
/// Guards: Symbolic-link audit destination cannot truncate its target source
/// Kind: contract
/// Not a type: CliHarness binds executable selection and isolated native state. AuditAlias closes
///   same-path, hard-link and symbolic-link setup. Cache verdict policy already has a typed
///   in-memory double in the runner contracts. These native journeys qualify real command wiring
///   and SQLite/filesystem effects. CompletedValidation consumes single-file streams before
///   exposing cache observations. The actual Unix symlink resolution and command adapter must
///   detect the alias and preserve target and link-read bytes before discovery.
/// State: [chatter-stateful-cli-integration-state]
/// Concurrency: [chatter-stateful-cli-integration-isolation]
#[test]
fn audit_mode_refuses_symlink_to_input() -> Result<(), TestError> {
    audit_alias_preserves_input(AuditAlias::SymbolicLink)
}

/// Cache initialization failure must preserve validation and JSON diagnostics.
/// Guards: Unavailable cache emits structured warning without changing validation results
/// Kind: contract
/// Not a type: CliHarness binds executable selection and isolated native state. AuditAlias closes
///   same-path, hard-link and symbolic-link setup. Cache verdict policy already has a typed
///   in-memory double in the runner contracts. These native journeys qualify real command wiring
///   and SQLite/filesystem effects. CompletedValidation consumes single-file streams before
///   exposing cache observations. A real regular file blocking the cache directory must preserve
///   both valid and invalid verdicts, emit one initialize warning and report zero consultations
///   with a null hit rate. A cache double cannot qualify directory creation failure and JSON
///   routing.
/// State: [chatter-stateful-cli-integration-state]
/// Concurrency: [chatter-stateful-cli-integration-isolation]
#[test]
fn unavailable_cache_preserves_json_validation_results() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let blocked = dir.path().join("cache-is-a-file");
    fs::write(&blocked, "not a directory")?;
    for (name, content, valid) in [
        ("valid.cha", VALID_CHAT, true),
        ("invalid.cha", INVALID_CHAT_MISSING_END, false),
    ] {
        let input = write_fixture(dir.path(), name, content)?;
        let output = harness
            .chatter_cmd()
            .env("TALKBANK_CHAT_CACHE_DIR", &blocked)
            .arg("validate")
            .arg(&input)
            .args(["--format", "json"])
            .output()?;
        assert_eq!(output.status.success(), valid, "{:?}", output);
        assert!(output.stderr.is_empty(), "{:?}", output);
        let records: Vec<Value> = crate::common::parse_json_lines(&output.stdout)?;
        let warnings: Vec<_> = records
            .iter()
            .filter(|record| record["type"] == "cache" && record["action"] == "warning")
            .collect();
        assert_eq!(warnings.len(), 1, "{records:?}");
        assert_eq!(warnings[0]["operation"], "initialize");
        assert!(
            warnings[0]["error"]
                .as_str()
                .is_some_and(|error| !error.is_empty())
        );
        // A run with no cache consulted none: no miss is invented and there
        // is no hit rate.
        let summary = records
            .iter()
            .find(|record| record["type"] == "summary")
            .expect("a summary record");
        assert_eq!(summary["cache_hits"].as_u64(), Some(0), "{summary}");
        assert_eq!(summary["cache_misses"].as_u64(), Some(0), "{summary}");
        assert!(summary["cache_hit_rate"].is_null(), "{summary}");
    }
    assert_eq!(fs::read_to_string(blocked)?, "not a directory");
    Ok(())
}

/// Guards: Cache refresh clears one directory without clearing its textual neighbor
/// Kind: journey
/// Not a type: CliHarness binds executable selection and isolated native state. AuditAlias closes
///   same-path, hard-link and symbolic-link setup. Cache verdict policy already has a typed
///   in-memory double in the runner contracts. These native journeys qualify real command wiring
///   and SQLite/filesystem effects. CompletedValidation consumes single-file streams before
///   exposing cache observations. Real corpus and corpus-shadow paths must retain separate SQLite
///   identities through refresh, report one clear record on stdout and remain cache hits afterward.
/// State: [chatter-stateful-cli-integration-state]
/// Concurrency: [chatter-stateful-cli-integration-isolation]
#[test]
fn validate_force_respects_directory_boundaries_for_cache_clears() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let corpus = dir.path().join("corpus");
    let corpus_shadow = dir.path().join("corpus-shadow");
    fs::create_dir_all(&corpus)?;
    fs::create_dir_all(&corpus_shadow)?;
    let file_a = write_fixture(&corpus, "a.cha", VALID_CHAT)?;
    let file_shadow = write_fixture(&corpus_shadow, "b.cha", VALID_CHAT)?;

    let validate_a = harness.run_validate(&file_a, &["--format", "json"])?;
    let validate_shadow = harness.run_validate(&file_shadow, &["--format", "json"])?;
    assert_success(&validate_a, "prime corpus file cache");
    assert_success(&validate_shadow, "prime shadow corpus cache");

    let initial_stats = cache_stats_json(&harness)?;
    assert_eq!(initial_stats["total_entries"].as_u64(), Some(2));

    let mut force_cmd = harness.chatter_cmd();
    force_cmd
        .arg("validate")
        .arg(&corpus)
        .arg("--refresh-cache")
        .arg("--format")
        .arg("json");
    let forced = force_cmd.output()?;
    assert_success(&forced, "validate directory --force");
    // The cleared count arrives as a RECORD on the JSON stream, not as an
    // English sentence on stderr. It used to be the latter, which meant this
    // test parsed prose while a sibling test asserted that JSON-mode stderr is
    // empty: two contradictory contracts, both green, because the sibling only
    // failed when a cache prune happened to fire.
    let forced_stdout = String::from_utf8_lossy(&forced.stdout);
    let cleared: Vec<serde_json::Value> = crate::common::parse_json_lines(&forced.stdout)?
        .into_iter()
        .filter(|record| record["type"] == "cache" && record["action"] == "clear")
        .collect();
    assert_eq!(
        cleared.len(),
        1,
        "expected exactly one cache-clear record\nstdout:\n{forced_stdout}"
    );
    assert_eq!(
        cleared[0]["entries_cleared"].as_u64(),
        Some(1),
        "--force should only clear entries for the requested directory\nstdout:\n{forced_stdout}"
    );
    assert!(
        stderr_string(&forced).is_empty(),
        "JSON mode must leave stderr empty\nstderr:\n{}",
        stderr_string(&forced)
    );

    let stats_after_force = cache_stats_json(&harness)?;
    assert_eq!(stats_after_force["total_entries"].as_u64(), Some(2));

    let shadow_after_force = harness.run_validate(&file_shadow, &["--format", "json"])?;
    assert_success(
        &shadow_after_force,
        "shadow file should stay cached after unrelated --force",
    );
    let shadow_events = CompletedValidation::admit(shadow_after_force)?.into_single()?;
    let shadow_file = shadow_events.file();
    assert_eq!(shadow_file["status"].as_str(), Some("valid"));
    assert_eq!(shadow_file["cache_hit"].as_bool(), Some(true));

    let corpus_after_force = harness.run_validate(&file_a, &["--format", "json"])?;
    assert_success(
        &corpus_after_force,
        "forced directory should repopulate its cache entry",
    );
    let corpus_events = CompletedValidation::admit(corpus_after_force)?.into_single()?;
    let corpus_file = corpus_events.file();
    assert_eq!(corpus_file["status"].as_str(), Some("valid"));
    assert_eq!(corpus_file["cache_hit"].as_bool(), Some(true));

    Ok(())
}

/// Guards: Alignment coverage retains separate persisted validation cache entries
/// Kind: journey
/// Not a type: CliHarness binds executable selection and isolated native state. AuditAlias closes
///   same-path, hard-link and symbolic-link setup. Cache verdict policy already has a typed
///   in-memory double in the runner contracts. These native journeys qualify real command wiring
///   and SQLite/filesystem effects. CompletedValidation consumes single-file streams before
///   exposing cache observations. The actual skip-alignment command must cache an unverified basic result
///   while full alignment remains invalid, then reuse only the basic row. The pure cache double
///   covers row policy while these processes qualify option wiring and persistence.
/// State: [chatter-stateful-cli-integration-state]
/// Concurrency: [chatter-stateful-cli-integration-isolation]
#[test]
fn skip_alignment_uses_distinct_cache_entries() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let file_path = write_fixture(dir.path(), "alignment_issue.cha", CHAT_WITH_ALIGNMENT_ERROR)?;

    let skip_alignment =
        harness.run_validate(&file_path, &["--skip-alignment", "--format", "json"])?;
    assert_success(&skip_alignment, "validate --skip-alignment --format json");
    let skip_alignment_events = CompletedValidation::admit(skip_alignment)?.into_single()?;
    let skip_alignment_file = skip_alignment_events.file();
    assert_eq!(skip_alignment_file["status"].as_str(), Some("unverified"));
    assert_eq!(skip_alignment_file["cache_hit"].as_bool(), Some(false));

    let stats_after_skip = cache_stats_json(&harness)?;
    assert_eq!(stats_after_skip["total_entries"].as_u64(), Some(1));

    let aligned = harness.run_validate(&file_path, &["--format", "json"])?;
    assert_failure(&aligned, "validate with alignment should still fail");
    let aligned_events = CompletedValidation::admit(aligned)?.into_single()?;
    let aligned_file = aligned_events.file();
    assert_eq!(aligned_file["status"].as_str(), Some("invalid"));

    let stats_after_aligned = cache_stats_json(&harness)?;
    assert_eq!(stats_after_aligned["total_entries"].as_u64(), Some(2));

    let skip_alignment_again =
        harness.run_validate(&file_path, &["--skip-alignment", "--format", "json"])?;
    assert_success(
        &skip_alignment_again,
        "skip-alignment should reuse its own cached validation entry",
    );
    let skip_alignment_again_events =
        CompletedValidation::admit(skip_alignment_again)?.into_single()?;
    let skip_alignment_again_file = skip_alignment_again_events.file();
    assert_eq!(
        skip_alignment_again_file["status"].as_str(),
        Some("unverified")
    );
    assert_eq!(skip_alignment_again_file["cache_hit"].as_bool(), Some(true));

    Ok(())
}
