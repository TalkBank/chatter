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

//! CLI integration tests
//!
//! These tests exercise the CLI commands end-to-end using assert_cmd.

use predicates::prelude::*;
use std::fs;
use std::path::Path;
use talkbank_parser_tests::test_error::TestError;
use tempfile::tempdir;

// ============================================================================
// Test Fixtures
// ============================================================================

const VALID_CHAT: &str = r#"@UTF8
@Begin
@Languages:	eng
@Participants:	CHI Target_Child
@ID:	eng|corpus|CHI|2;06.|male|||Target_Child|||
*CHI:	hello world .
%mor:	n|hello n|world .
@End
"#;

const INVALID_CHAT_MISSING_END: &str = r#"@UTF8
@Begin
@Languages:	eng
@Participants:	CHI Child
@ID:	eng|corpus|CHI|||||Child|||
*CHI:	hello .
"#;

const INVALID_CHAT_SYNTAX_ERROR: &str = r#"@UTF8
@Begin
@Languages:	eng
@Participants:	CHI Child
@ID:	eng|corpus|CHI|||||Child|||
*CHI:	hello@ world .
@End
"#;

const CHAT_WITH_ALIGNMENT_ERROR: &str = r#"@UTF8
@Begin
@Languages:	eng
@Participants:	CHI Target_Child
@ID:	eng|corpus|CHI|2;06.|male|||Target_Child|||
*CHI:	I want cookie .
%mor:	pro|I v|want .
@Comment:	ERROR: Missing n|cookie in %mor
@End
"#;

const WARNINGS_ONLY_CHAT: &str =
    include_str!("../../../../spec/rules/W257/word-repeats-file-language.cha");

// ============================================================================
// Validate Command Tests
// ============================================================================

// Test state cli-owned-tempdir: one owned TempDir supplies the exact input and any
// destinations, and a real chatter child is required for argument dispatch, descriptor output
// and saved-artifact behavior; its cache is the shared test-only cache from
// common::chatter_cmd, never the user's.

// Test concurrency cli-shared-test-cache: each fixture path is unique; commands built by
// common::chatter_cmd share one test-only cache directory, cache assertions use an explicit
// refresh or their own CliHarness, and no test changes the parent environment.

/// Tests validate valid file.
/// Guards: Valid-file validation exits zero with the full summary and no cascade hint.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. The process must publish one valid file and zero invalid files on actual stdout,
///   with no hint on either stream.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_validate_valid_file() -> Result<(), TestError> {
    let dir = tempdir()?;
    let file_path = dir.path().join("valid.cha");
    fs::write(&file_path, VALID_CHAT)?;

    crate::common::chatter_cmd()
        .arg("validate")
        .arg(&file_path)
        .assert()
        .code(0)
        .stdout(predicate::str::contains("Total files: 1"))
        .stdout(predicate::str::contains("Valid: 1"))
        .stdout(predicate::str::contains("Invalid: 0"))
        .stdout(predicate::str::contains("additional checks may not have run").not())
        .stderr(predicate::str::contains("additional checks may not have run").not());
    Ok(())
}

/// Multi-file `validate` must process EVERY file passed on the command
/// line, even when an earlier file in the list is invalid. The early-exit
/// regression (fixed 2026-05-03) caused `chatter validate bad.cha good.cha`
/// to terminate after `bad.cha` and never visit `good.cha`.
/// Guards: An invalid early argument cannot prevent visiting later valid files.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. Two actual argument paths must produce total two, valid one, invalid one and
///   attribution to the bad path.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_validate_multi_file_processes_every_argument() -> Result<(), TestError> {
    let dir = tempdir()?;
    let bad = dir.path().join("aa_invalid.cha");
    let good = dir.path().join("zz_valid.cha");
    fs::write(&bad, INVALID_CHAT_MISSING_END)?;
    fs::write(&good, VALID_CHAT)?;

    // Process exits non-zero (the bad file is invalid) and the summary
    // accounts for both files, proving the run did not bail out after the
    // first failure.
    crate::common::chatter_cmd()
        .arg("validate")
        .arg(&bad)
        .arg(&good)
        .assert()
        .failure()
        .stderr(predicate::str::contains("aa_invalid.cha"))
        .stdout(predicate::str::contains("Total files: 2"))
        .stdout(predicate::str::contains("Valid: 1"))
        .stdout(predicate::str::contains("Invalid: 1"));
    Ok(())
}

/// Tests text-mode validation keeps human diagnostics on stderr.
/// Guards: Missing-End validation exits one and keeps diagnostics on stderr.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. The exact missing-End message, invalid count, filename and structural-check hint
///   must reach their designated streams.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_validate_invalid_file_text_mode_uses_stderr_for_diagnostics() -> Result<(), TestError> {
    let dir = tempdir()?;
    let file_path = dir.path().join("invalid.cha");
    fs::write(&file_path, INVALID_CHAT_MISSING_END)?;

    crate::common::chatter_cmd()
        .arg("validate")
        .arg(&file_path)
        .assert()
        .code(1)
        .stdout(predicate::str::contains("Total files: 1"))
        .stdout(predicate::str::contains("Invalid: 1"))
        .stderr(predicate::str::contains("✗ Errors found in"))
        .stderr(predicate::str::contains("invalid.cha"))
        .stderr(predicate::str::contains(
            "Missing @End header at end of file",
        ))
        .stderr(predicate::str::contains(
            "additional checks may not have run",
        ));
    Ok(())
}

/// Guards: Default text omits language advice and an opt-in run recovers it from the same cache.
/// Kind: boundary
/// Not a type: The warning mode cannot establish which bytes the child writes on a warm
///   cache hit. W257 must remain recoverable without an error headline or structural hint.
/// State: Three processes read the same fixture and reuse one cache to exercise that transition.
/// Concurrency: The harness owns its cache and home, and the input directory is unique to this test.
#[test]
fn test_validate_warnings_only_file_not_headlined_as_error() -> Result<(), TestError> {
    let dir = tempdir()?;
    let file_path = dir.path().join("warnings_only.cha");
    fs::write(&file_path, WARNINGS_ONLY_CHAT)?;

    let harness = crate::common::CliHarness::new()?;
    let usual = harness.run_validate(&file_path, &[])?;
    assert!(usual.status.success());
    assert!(usual.stderr.is_empty(), "{usual:?}");
    let quiet = harness.run_validate(&file_path, &["--quiet"])?;
    assert!(
        quiet.status.success() && quiet.stderr.is_empty() && quiet.stdout.is_empty(),
        "{quiet:?}"
    );
    harness
        .chatter_cmd()
        .args(["validate", "--warnings"])
        .arg(&file_path)
        .assert()
        .success()
        .stdout(predicate::str::contains("Valid: 1"))
        .stdout(predicate::str::contains("Invalid: 0"))
        // The warning itself must still be shown to the user.
        .stderr(predicate::str::contains("⚠ Warnings in"))
        .stderr(predicate::str::contains("warnings_only.cha"))
        .stderr(predicate::str::contains("warning[W257]"))
        // But it must NOT be framed as an error, nor pointed at nonexistent
        // structural errors.
        .stderr(predicate::str::contains("✗ Errors found in").not())
        .stderr(predicate::str::contains("Fix the structural errors first").not());
    Ok(())
}

/// Tests validate invalid file syntax error.
/// Guards: Malformed source fails the CLI validation entry point.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. The hello-at malformed source is an actual file consumed by the subprocess and
///   must not exit successfully.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_validate_invalid_file_syntax_error() -> Result<(), TestError> {
    let dir = tempdir()?;
    let file_path = dir.path().join("syntax_error.cha");
    fs::write(&file_path, INVALID_CHAT_SYNTAX_ERROR)?;

    crate::common::chatter_cmd()
        .arg("validate")
        .arg(&file_path)
        .assert()
        .failure();
    Ok(())
}

/// Tests JSON validation keeps machine-readable output off stderr.
/// Guards: Invalid-file JSON validation publishes diagnostics and summary solely on stdout.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. The missing-End input must emit invalid status, file identity, exact diagnostic
///   text and a summary while stderr stays empty.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_validate_invalid_file_json_mode_keeps_stderr_clean() -> Result<(), TestError> {
    let dir = tempdir()?;
    let file_path = dir.path().join("invalid.cha");
    fs::write(&file_path, INVALID_CHAT_MISSING_END)?;

    crate::common::chatter_cmd()
        .arg("validate")
        .arg("--format")
        .arg("json")
        .arg(&file_path)
        .assert()
        .failure()
        .stdout(predicate::str::contains("\"status\":\"invalid\""))
        .stdout(predicate::str::contains("\"type\":\"summary\""))
        .stdout(predicate::str::contains("\"file\":\""))
        .stdout(predicate::str::contains(
            "Missing @End header at end of file",
        ))
        .stderr(predicate::str::is_empty());
    Ok(())
}

/// Cache housekeeping notes must not reach stderr in JSON mode.
///
/// BOUNDARY test, and it has to be: the defect is in what the process writes to
/// a file descriptor, which no signature can describe.
///
/// `--force` makes this deterministic. The neighbouring test above found the
/// same defect by accident and only under parallel load, because it depends on
/// a cache PRUNE happening to fire, which needs superseded rows: shipped
/// 0.11.0 emitted `note: pruned 1 unreachable cache row(s)...` there roughly
/// one run in many. `--force` takes the other branch of the same function every
/// time, and shipped 0.11.0 writes exactly 24 bytes of `Cleared 0 cache
/// entries` to a stream the JSON contract says is empty.
///
/// The routing is now a type (`CacheNotices`) rather than a bare `eprintln!`,
/// so this test guards the CALLERS' choice of variant, which a type cannot
/// make for them.
/// Guards: Forced cache housekeeping cannot contaminate JSON-mode stderr.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. A refresh-cache process must successfully validate the source while keeping the
///   actual diagnostic descriptor empty.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn cache_housekeeping_notes_stay_off_stderr_in_json_mode() -> Result<(), TestError> {
    let dir = tempdir()?;
    let file_path = dir.path().join("valid.cha");
    fs::write(&file_path, VALID_CHAT)?;

    crate::common::chatter_cmd()
        .arg("validate")
        .arg("--format")
        .arg("json")
        .arg("--refresh-cache")
        .arg(&file_path)
        .assert()
        .success()
        .stderr(predicate::str::is_empty());
    Ok(())
}

/// Tests validate file not found.
/// Guards: An absent input path produces validation exit one.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. The child of a fresh owned directory guarantees absence and tests the real
///   process read/discovery outcome.
/// State: One owned empty TempDir guarantees an absent child path. A real CLI child observes
/// discovery/read failure; the test writes no transcript.
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_validate_file_not_found() -> Result<(), TestError> {
    let directory = tempdir()?;
    crate::common::chatter_cmd()
        .arg("validate")
        .arg(directory.path().join("missing.cha"))
        .assert()
        .code(1);
    Ok(())
}

/// Tests validate quiet mode success.
/// Guards: Quiet valid-file validation succeeds with empty stdout.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. The actual --quiet command must suppress the complete human summary for the
///   valid source.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_validate_quiet_mode_success() -> Result<(), TestError> {
    let dir = tempdir()?;
    let file_path = dir.path().join("valid.cha");
    fs::write(&file_path, VALID_CHAT)?;

    crate::common::chatter_cmd()
        .arg("validate")
        .arg(&file_path)
        .arg("--quiet")
        .assert()
        .success()
        .stdout(predicate::str::is_empty());
    Ok(())
}

/// Tests validate quiet mode failure.
/// Guards: Quiet mode preserves failure for invalid input.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. The actual --quiet command must still fail on the missing-End source.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_validate_quiet_mode_failure() -> Result<(), TestError> {
    let dir = tempdir()?;
    let file_path = dir.path().join("invalid.cha");
    fs::write(&file_path, INVALID_CHAT_MISSING_END)?;

    crate::common::chatter_cmd()
        .arg("validate")
        .arg(&file_path)
        .arg("--quiet")
        .assert()
        .failure();
    Ok(())
}

/// Tests validate skip alignment.
/// Guards: The alignment option controls actual CLI validation dispatch.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. One written mismatched MOR/main file must fail by default and succeed with
///   --skip-alignment.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_validate_skip_alignment() -> Result<(), TestError> {
    let dir = tempdir()?;
    let file_path = dir.path().join("alignment_issue.cha");
    fs::write(&file_path, CHAT_WITH_ALIGNMENT_ERROR)?;

    // With alignment checking (default): should detect error
    crate::common::chatter_cmd()
        .arg("validate")
        .arg(&file_path)
        .assert()
        .failure();

    // With --skip-alignment: should pass (only validates structure)
    crate::common::chatter_cmd()
        .arg("validate")
        .arg(&file_path)
        .arg("--skip-alignment")
        .assert()
        .success();
    Ok(())
}

/// Tests validate directory recursive.
/// Guards: Directory validation discovers nested transcripts.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. Two actual files in distinct directory levels must appear in the reported total
///   of two.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_validate_directory_recursive() -> Result<(), TestError> {
    let dir = tempdir()?;

    // Create files in nested structure
    fs::write(dir.path().join("root.cha"), VALID_CHAT)?;

    let subdir = dir.path().join("subdir");
    fs::create_dir(&subdir)?;
    fs::write(subdir.join("nested.cha"), VALID_CHAT)?;

    // Directories are always validated recursively by default
    crate::common::chatter_cmd()
        .arg("validate")
        .arg(dir.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("Total files: 2")); // Both files validated
    Ok(())
}

/// Directory validation ignores macOS AppleDouble sidecars such as `._file.cha`.
/// Guards: Directory validation excludes invalid AppleDouble sidecars.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. A real valid file beside a binary ._ sibling must report one file, zero invalid
///   and no read error.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_validate_directory_ignores_appledouble_sidecars() -> Result<(), TestError> {
    let dir = tempdir()?;

    fs::write(dir.path().join("real.cha"), VALID_CHAT)?;
    fs::write(dir.path().join("._real.cha"), b"\0\x05AppleDouble metadata")?;

    crate::common::chatter_cmd()
        .arg("validate")
        .arg(dir.path())
        .arg("--refresh-cache")
        .arg("--tui-mode")
        .arg("disable")
        .assert()
        .success()
        .stdout(predicate::str::contains("Total files: 1"))
        .stdout(predicate::str::contains("Invalid: 0"))
        .stderr(predicate::str::contains("read error").not());
    Ok(())
}

// ============================================================================
// Normalize Command Tests
// ============================================================================

/// Tests normalize to stdout.
/// Guards: Formatting publishes CHAT on the standard output descriptor.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. The actual format command must emit the original UTF8 and main-tier structure to
///   stdout.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_normalize_to_stdout() -> Result<(), TestError> {
    let dir = tempdir()?;
    let file_path = dir.path().join("input.cha");
    fs::write(&file_path, VALID_CHAT)?;

    crate::common::chatter_cmd()
        .arg("format")
        .arg(&file_path)
        .assert()
        .success()
        .stdout(predicate::str::contains("@UTF8"))
        .stdout(predicate::str::contains("*CHI:"));
    Ok(())
}

/// Tests normalize to file.
/// Guards: Formatting publishes the complete normalized source at its destination.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. The saved file must equal every original input byte, beyond the old
///   header-substring checks.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_normalize_to_file() -> Result<(), TestError> {
    let dir = tempdir()?;
    let input_path = dir.path().join("input.cha");
    let output_path = dir.path().join("output.cha");

    fs::write(&input_path, VALID_CHAT)?;

    crate::common::chatter_cmd()
        .arg("format")
        .arg(&input_path)
        .arg("--output")
        .arg(&output_path)
        .assert()
        .success();

    // Verify output file was created
    let content = fs::read_to_string(&output_path)?;
    assert_eq!(content, VALID_CHAT);
    Ok(())
}

/// Tests normalize with validation.
/// Guards: Validated formatting refuses a missing-End source.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. The --validate command path must fail on the actual invalid file.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_normalize_with_validation() -> Result<(), TestError> {
    let dir = tempdir()?;
    let file_path = dir.path().join("invalid.cha");
    fs::write(&file_path, INVALID_CHAT_MISSING_END)?;

    crate::common::chatter_cmd()
        .arg("format")
        .arg(&file_path)
        .arg("--validate")
        .assert()
        .failure();
    Ok(())
}

// ============================================================================
// ToJson Command Tests
// ============================================================================

/// Tests to json file.
/// Guards: JSON conversion writes a complete decodable destination file.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. The actual destination bytes must be readable and decode as JSON after the
///   process succeeds.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_to_json_file() -> Result<(), TestError> {
    let dir = tempdir()?;
    let input_path = dir.path().join("input.cha");
    let output_path = dir.path().join("output.json");

    fs::write(&input_path, VALID_CHAT)?;

    crate::common::chatter_cmd()
        .args(["convert", "to-json"])
        .arg(&input_path)
        .arg("--output")
        .arg(&output_path)
        .assert()
        .success();

    // Verify JSON file was created and is valid
    let content = fs::read_to_string(&output_path)?;
    let _: serde_json::Value = serde_json::from_str(&content)
        .map_err(|err| TestError::Failure(format!("Output should be valid JSON: {err}")))?;
    Ok(())
}

/// Tests to json pretty vs compact.
/// Guards: Pretty and compact conversion preserve identical decoded models.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. SuccessfulJson binds each successful exit to one decoded payload, while exact
///   keys, nonempty lines and byte indentation distinguish the actual transports.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_to_json_pretty_vs_compact() -> Result<(), TestError> {
    let dir = tempdir()?;
    let file_path = dir.path().join("input.cha");
    fs::write(&file_path, VALID_CHAT)?;

    let pretty = crate::common::json_output::SuccessfulJson::admit(
        crate::common::chatter_cmd()
            .args(["convert", "to-json"])
            .arg(&file_path)
            .output()?,
    )?;
    let compact = crate::common::json_output::SuccessfulJson::admit(
        crate::common::chatter_cmd()
            .args(["convert", "to-json"])
            .arg(&file_path)
            .arg("--compact")
            .output()?,
    )?;
    assert_eq!(pretty.value(), compact.value());
    let fields = pretty.value().as_object().expect("transcript JSON object");
    assert_eq!(
        fields.keys().map(String::as_str).collect::<Vec<_>>(),
        ["lines"]
    );
    assert!(
        !fields["lines"]
            .as_array()
            .expect("transcript lines")
            .is_empty()
    );
    assert!(pretty.stdout().len() > compact.stdout().len());
    assert!(pretty.stdout().windows(2).any(|bytes| bytes == b"  "));
    Ok(())
}

/// `--max-errors` says it stopped the run only when the limit stopped it: a
/// run that reaches the limit says so, and a clean run under the same limit
/// never does.
/// Guards: Error limits distinguish interrupted work from clean completion.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. Actual directory runs must publish the stop hint/record only when two files
///   remain, including exact JSON fields and clean stderr.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_max_errors_reports_a_stop_only_when_the_limit_stops_the_run() -> Result<(), TestError> {
    let dir = tempdir()?;
    let invalid = dir.path().join("invalid");
    let clean = dir.path().join("clean");
    fs::create_dir_all(&invalid)?;
    fs::create_dir_all(&clean)?;
    for name in ["a", "b", "c"] {
        fs::write(
            invalid.join(format!("{name}.cha")),
            INVALID_CHAT_MISSING_END,
        )?;
        fs::write(clean.join(format!("{name}.cha")), VALID_CHAT)?;
    }
    crate::common::chatter_cmd()
        .arg("validate")
        .arg(&invalid)
        .args(["--max-errors", "1", "--jobs", "1"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains(
            "Stopped after reaching the error limit (1)",
        ));
    crate::common::chatter_cmd()
        .arg("validate")
        .arg(&clean)
        .args(["--max-errors", "1"])
        .assert()
        .success()
        .stderr(predicate::str::contains("Stopped after").not());
    // JSON mode says it as a record on stdout and keeps stderr empty, as its
    // contract promises.
    let output = crate::common::chatter_cmd()
        .arg("validate")
        .arg(&invalid)
        .args(["--max-errors", "1", "--jobs", "1", "--format", "json"])
        .output()?;
    assert_eq!(output.status.code(), Some(1));
    assert!(
        output.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stop_records: Vec<serde_json::Value> = crate::common::parse_json_lines(&output.stdout)?
        .into_iter()
        .filter(|record| record["type"] == "stop")
        .collect();
    assert_eq!(
        stop_records,
        [serde_json::json!({
            "type": "stop",
            "reason": "max_errors",
            "limit": 1,
            "unprocessed_files": 2
        })]
    );
    Ok(())
}

/// Run `validate --format json` with `args` and return its exit code and
/// its stop records. JSON mode keeps stderr empty, so that is asserted too.
fn json_stop_records(
    target: &Path,
    args: &[&str],
) -> Result<(Option<i32>, Vec<serde_json::Value>), TestError> {
    let output = crate::common::chatter_cmd()
        .arg("validate")
        .arg(target)
        .args(args)
        .args(["--format", "json"])
        .output()?;
    assert!(
        output.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stops = crate::common::parse_json_lines(&output.stdout)?
        .into_iter()
        .filter(|record| record["type"] == "stop")
        .collect();
    Ok((output.status.code(), stops))
}

/// A file with warnings and no error is ONE `valid` record carrying its
/// warnings, and the run passes.
/// Guards: A warning-only input stays valid under an error limit and emits one file record.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. The real media-name case warning must remain W110/Warning, with no stop record
///   and exit zero under max-errors one.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn json_mode_gives_a_warnings_only_file_one_valid_record() -> Result<(), TestError> {
    let dir = tempdir()?;
    fs::write(
        dir.path().join("Session.cha"),
        "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n\
         @ID:\teng|corpus|CHI|||||Target_Child|||\n@Media:\tsession, audio\n\
         *CHI:\thello .\u{15}0_1500\u{15}\n@End\n",
    )?;
    let output = crate::common::chatter_cmd()
        .arg("validate")
        .arg(dir.path())
        .args(["--format", "json", "--refresh-cache", "--max-errors", "1"])
        .output()?;
    assert_eq!(
        output.status.code(),
        Some(0),
        "a warning-only corpus is valid"
    );
    let records = crate::common::parse_json_lines(&output.stdout)?;
    assert!(!records.iter().any(|record| record["type"] == "stop"));
    let files: Vec<serde_json::Value> = records
        .into_iter()
        .filter(|record| record["type"] == "file")
        .collect();
    assert_eq!(files.len(), 1, "one record per file: {files:?}");
    assert_eq!(files[0]["status"], "valid");
    assert_eq!(files[0]["warnings"][0]["code"], "W110");
    assert_eq!(files[0]["warnings"][0]["severity"], "Warning");
    Ok(())
}

/// A JSON consumer that closes its pipe ends the stream: the run exits 1,
/// stderr stays empty, and nothing panics.
/// Guards: Closing the JSON output descriptor causes a controlled exit one with empty stderr.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. The real child-local closed pipe must exercise EPIPE without inherited readers
///   from other tests.
/// State: Owned input and cache TempDirs isolate three source files and storage. closed_stdout
/// creates the pipe inside the actual child before execution, which is required to observe the
/// broken descriptor.
/// Concurrency: spawns its child directly rather than through the shared builder, so it passes
///   its own cache TempDir; the pipe is closed before the child starts, so no other test's reader
///   can hold it open.
#[test]
fn json_mode_with_a_closed_stdout_fails_without_a_panic() -> Result<(), TestError> {
    let dir = tempdir()?;
    for name in ["a", "b", "c"] {
        fs::write(dir.path().join(format!("{name}.cha")), VALID_CHAT)?;
    }
    let cache = tempdir()?;
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_chatter"));
    command
        .env("TALKBANK_CHAT_CACHE_DIR", cache.path())
        .arg("validate")
        .arg(dir.path())
        .args(["--format", "json", "--refresh-cache"])
        .stderr(std::process::Stdio::piped());
    // The reader is closed before the program starts, not raced against its
    // first record (see `common::closed_stdout`).
    let output = crate::common::closed_stdout::attach(&mut command).output()?;
    assert_eq!(output.status.code(), Some(1));
    assert!(
        output.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}

/// A limit reached by the run's last file stops nothing, so it is not
/// reported as a stop: the run covered every file, and the stop is read off
/// how the run ended.
/// Guards: The last invalid file fails without claiming unprocessed work.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. One actual input under max-errors one must exit one with no stop record.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn max_errors_reached_by_the_last_file_is_not_a_stop() -> Result<(), TestError> {
    let dir = tempdir()?;
    fs::write(dir.path().join("only.cha"), INVALID_CHAT_MISSING_END)?;
    let (code, stops) = json_stop_records(dir.path(), &["--max-errors", "1"])?;
    assert_eq!(
        stops,
        Vec::<serde_json::Value>::new(),
        "nothing was stopped"
    );
    assert_eq!(code, Some(1), "the one file is invalid");
    Ok(())
}

/// JSON mode keeps stderr empty by construction: notes about the run
/// (`--suppress`) are `notice` records, and
/// an input that cannot be read is a `read_error` record in the run's own
/// results that fails it.
/// Guards: JSON validation keeps suppression notices and read errors on stdout.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. The real suppression/read-error commands must retain exit status and records
///   while a removed flag still causes usage exit two.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn json_mode_says_everything_on_stdout() -> Result<(), TestError> {
    let dir = tempdir()?;
    let file = dir.path().join("a.cha");
    fs::write(&file, VALID_CHAT)?;
    let missing = dir.path().join("missing.cha");
    let records =
        |args: &[&std::ffi::OsStr]| -> Result<(Option<i32>, Vec<serde_json::Value>), TestError> {
            let output = crate::common::chatter_cmd()
                .arg("validate")
                .args(args)
                .args(["--format", "json"])
                .output()?;
            assert!(
                output.stderr.is_empty(),
                "{args:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            Ok((
                output.status.code(),
                crate::common::parse_json_lines(&output.stdout)?,
            ))
        };
    let (code, out) = records(&[file.as_os_str(), "--suppress".as_ref(), "E736".as_ref()])?;
    assert_eq!(code, Some(0));
    assert!(
        out.iter()
            .any(|r| r["type"] == "notice" && r["notice"] == "suppressing")
    );
    let (code, out) = records(&[missing.as_os_str()])?;
    assert_eq!(code, Some(1), "an unreadable input fails the run");
    assert!(
        out.iter().any(|r| r["status"] == "read_error"),
        "the unreadable input is a record: {out:?}"
    );
    Ok(())
}

/// A transcript that is not valid gets no JSON on either path, one file or a
/// directory: its diagnostics record, the same `type: file` record
/// `validate --format json` writes, goes to stdout and the run exits 1. A
/// parse error, a validation-only error (E504) and a refused Phon companion
/// (E601, which also taints parse provenance) are each refused as invalid;
/// the old `--skip-validation` let the second through as JSON.
/// Guards: CHAT-to-JSON publishes valid files only and reports each refusal as its diagnostics
///   record, never as model JSON or a stale artifact
/// Kind: journey
/// Not a type: chat_to_json returns JSON only from a ValidChatFile, but whether a person's file
///   is valid is a fact of its bytes; the real process must route each refusal to stdout as one
///   record, set exit 1 and leave the requested output absent in both modes.
/// State: One owned TempDir holds a parse-error, an E504 and an E601 transcript, their requested outputs
///   and a stale JSON file the directory run must remove; real CLI children are required because
///   the routing of stdout, stderr and exit status is the claim.
/// Concurrency: CliHarness isolates the cache and the test owns its directory and subprocesses.
#[test]
fn test_to_json_refuses_invalid_files_with_their_diagnostics_record() -> Result<(), TestError> {
    let dir = tempdir()?;
    let input_dir = dir.path().join("corpus");
    fs::create_dir_all(&input_dir)?;
    let output_dir = dir.path().join("json");
    fs::create_dir_all(&output_dir)?;
    let cases = [
        ("broken", INVALID_CHAT_SYNTAX_ERROR, None),
        (
            "E504_5",
            include_str!(
                "../../../../spec/rules/E504/no-languages-header-with-language-marker.cha"
            ),
            Some("E504"),
        ),
        // A refused Phon companion also leaves its utterance without complete
        // parse provenance; the file is still invalid, not a tool failure, as
        // `validate` says.
        (
            "malformed-phoaln",
            include_str!("../../../../spec/rules/E601/malformed-phoaln.cha"),
            Some("E601"),
        ),
    ];
    for (stem, source, code) in cases {
        let file_path = input_dir.join(format!("{stem}.cha"));
        fs::write(&file_path, source)?;
        // A JSON file from an earlier conversion, which the directory run removes.
        fs::write(output_dir.join(format!("{stem}.json")), "{}")?;
        let refused = dir.path().join(format!("{stem}.refused.json"));
        let output = crate::common::chatter_cmd()
            .args(["convert", "to-json"])
            .arg(&file_path)
            .arg("--output")
            .arg(&refused)
            .output()?;
        assert_eq!(output.status.code(), Some(1), "{stem}");
        assert!(!refused.exists(), "{stem}: no JSON for an invalid file");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("not valid CHAT"),
            "{stem}: one sentence for a person"
        );
        let record: serde_json::Value = serde_json::from_slice(&output.stdout)
            .map_err(|e| TestError::Failure(format!("{stem}: one record on stdout: {e}")))?;
        assert_eq!(record["type"], "file", "{stem}");
        assert_eq!(record["status"], "invalid", "{stem}");
        assert!(record["error_count"].as_u64() > Some(0), "{stem}");
        if let Some(code) = code {
            assert!(
                record["errors"]
                    .as_array()
                    .is_some_and(|errors| errors.iter().any(|error| error["code"] == code)),
                "{stem}: {record}"
            );
        }
    }
    let output = crate::common::chatter_cmd()
        .args(["convert", "to-json"])
        .arg(&input_dir)
        .arg("--output-dir")
        .arg(&output_dir)
        // The stale JSON was written after its transcript, so it would read
        // as up to date.
        .arg("--rebuild")
        .output()?;
    assert_eq!(output.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("0 failed, 3 not valid"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let records: Vec<serde_json::Value> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(serde_json::from_str)
        .collect::<Result<_, _>>()
        .map_err(|e| TestError::Failure(format!("one record per line: {e}")))?;
    assert_eq!(records.len(), 3);
    assert!(records.iter().all(|r| r["status"] == "invalid"));
    for (stem, _, _) in cases {
        assert!(
            !output_dir.join(format!("{stem}.json")).exists(),
            "{stem}: the stale JSON of an invalid file is removed"
        );
    }
    Ok(())
}

// ============================================================================
// ToJson Directory Mode Tests
// ============================================================================

/// Tests to-json directory mode creates JSON files preserving structure.
/// Guards: Directory conversion preserves the relative output tree.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. Two source levels must produce their respective JSON destinations, a count of
///   two and decodable saved bytes.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_to_json_directory_mode() -> Result<(), TestError> {
    let dir = tempdir()?;
    let input_dir = dir.path().join("corpus");
    let sub_dir = input_dir.join("sub");
    fs::create_dir_all(&sub_dir)?;
    fs::write(input_dir.join("a.cha"), VALID_CHAT)?;
    fs::write(sub_dir.join("b.cha"), VALID_CHAT)?;

    let output_dir = dir.path().join("json");

    crate::common::chatter_cmd()
        .args(["convert", "to-json"])
        .arg(&input_dir)
        .arg("--output-dir")
        .arg(&output_dir)
        .assert()
        .success()
        .stderr(predicate::str::contains("2 converted"));

    // Verify structure preserved
    assert!(output_dir.join("a.json").exists());
    assert!(output_dir.join("sub/b.json").exists());

    // Verify valid JSON
    let content = fs::read_to_string(output_dir.join("a.json"))?;
    let _: serde_json::Value = serde_json::from_str(&content)
        .map_err(|e| TestError::Failure(format!("Invalid JSON: {e}")))?;
    Ok(())
}

/// Tests incremental mode skips up-to-date files.
/// Guards: Cold, incremental and rebuild conversion retain their real filesystem state.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. The same source/output population must report converted, then up-to-date, then
///   rebuilt counts without recreating setup.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_to_json_incremental() -> Result<(), TestError> {
    let dir = tempdir()?;
    let input_dir = dir.path().join("corpus");
    fs::create_dir_all(&input_dir)?;
    fs::write(input_dir.join("a.cha"), VALID_CHAT)?;

    let output_dir = dir.path().join("json");

    // First run: should convert
    crate::common::chatter_cmd()
        .args(["convert", "to-json"])
        .arg(&input_dir)
        .arg("--output-dir")
        .arg(&output_dir)
        .assert()
        .success()
        .stderr(predicate::str::contains("1 converted, 0 up-to-date"));

    // Second run: should skip (up-to-date)
    crate::common::chatter_cmd()
        .args(["convert", "to-json"])
        .arg(&input_dir)
        .arg("--output-dir")
        .arg(&output_dir)
        .assert()
        .success()
        .stderr(predicate::str::contains("0 converted, 1 up-to-date"));
    crate::common::chatter_cmd()
        .args(["convert", "to-json"])
        .arg(&input_dir)
        .arg("--output-dir")
        .arg(&output_dir)
        .arg("--rebuild")
        .assert()
        .success()
        .stderr(predicate::str::contains("1 converted, 0 up-to-date"));
    Ok(())
}

/// Every file is counted exactly once, in the right bucket: converted,
/// up-to-date, failed or not valid. The failure is a file that is not UTF-8,
/// so it fails at the read; the invalid one is a transcript with a parse
/// error, which is never up to date because it has no JSON. Either makes the
/// run exit 1. The pool width is not varied here: serial and parallel runs share
/// one pool, whose distribution is tested in `talkbank_transform::worker_pool`.
/// Guards: Mixed directory conversion counts each success, skip, read failure and invalid file
///   once.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. Six valid files, one non-UTF8 file and one invalid transcript must yield exact
///   cold/warm bucket counts and actual saved destinations at jobs three.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_to_json_counts_every_file_once() -> Result<(), TestError> {
    let dir = tempdir()?;
    let input_dir = dir.path().join("corpus");
    let sub_dir = input_dir.join("sub");
    fs::create_dir_all(&sub_dir)?;
    for name in ["a", "b", "c"] {
        fs::write(input_dir.join(format!("{name}.cha")), VALID_CHAT)?;
        fs::write(sub_dir.join(format!("{name}.cha")), VALID_CHAT)?;
    }
    fs::write(input_dir.join("not-utf8.cha"), [0xff_u8, 0xfe, 0xfd])?;
    fs::write(sub_dir.join("broken.cha"), INVALID_CHAT_SYNTAX_ERROR)?;
    let output_dir = dir.path().join("json");

    let run = || {
        crate::common::chatter_cmd()
            .args(["convert", "to-json"])
            .arg(&input_dir)
            .arg("--output-dir")
            .arg(&output_dir)
            .args(["--jobs", "3"])
            .assert()
            .code(1)
    };
    run().stderr(predicate::str::contains(
        "Done: 6 converted, 0 up-to-date, 1 failed, 1 not valid",
    ));
    for name in ["a", "b", "c"] {
        assert!(output_dir.join(format!("{name}.json")).exists());
        assert!(output_dir.join(format!("sub/{name}.json")).exists());
    }
    run().stderr(predicate::str::contains(
        "Done: 0 converted, 6 up-to-date, 1 failed, 1 not valid",
    ));
    Ok(())
}

/// A directory the walk cannot read is reported and refuses the run before
/// anything is converted; it is not a smaller corpus that converted cleanly.
#[cfg(unix)]
/// Guards: An unreadable directory refuses conversion before any output publication.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. The actual mode-000 directory must be unreadable to the executing account,
///   retain its read diagnostic and leave the readable sibling unconverted.
/// State: One owned directory tree contains readable and mode-000 branches. Real permission
/// changes, a native read probe and the actual CLI child are required for this OS adapter
/// contract. Permissions are restored before inspecting the command result.
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_to_json_reports_an_unreadable_directory() -> Result<(), TestError> {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempdir()?;
    let input_dir = dir.path().join("corpus");
    let locked = input_dir.join("locked");
    fs::create_dir_all(&locked)?;
    fs::write(input_dir.join("a.cha"), VALID_CHAT)?;
    fs::write(locked.join("b.cha"), VALID_CHAT)?;
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000))?;
    // A process that can read the directory anyway (root) cannot run this
    // test; say so rather than pass without testing anything.
    let readable_anyway = fs::read_dir(&locked).is_ok();
    let output_dir = dir.path().join("json");
    let output = crate::common::chatter_cmd()
        .args(["convert", "to-json"])
        .arg(&input_dir)
        .arg("--output-dir")
        .arg(&output_dir)
        .output();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755))?;
    let output = output?;
    assert!(
        !readable_anyway,
        "a mode 000 directory was readable: run this test as an ordinary user, not root"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("cannot read"), "{stderr}");
    assert!(stderr.contains("nothing was processed"), "{stderr}");
    assert!(!output_dir.join("a.json").exists(), "nothing is converted");
    Ok(())
}

/// Tests --prune removes orphaned .json files.
/// Guards: Pruning removes a real orphan while retaining a live destination.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. A created orphan and a converted live JSON file must diverge exactly after the
///   --prune process.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_to_json_prune() -> Result<(), TestError> {
    let dir = tempdir()?;
    let input_dir = dir.path().join("corpus");
    fs::create_dir_all(&input_dir)?;
    fs::write(input_dir.join("a.cha"), VALID_CHAT)?;

    let output_dir = dir.path().join("json");

    // First run: convert
    crate::common::chatter_cmd()
        .args(["convert", "to-json"])
        .arg(&input_dir)
        .arg("--output-dir")
        .arg(&output_dir)
        .assert()
        .success();

    // Create an orphaned .json file
    fs::write(output_dir.join("orphan.json"), "{}")?;

    // Run with --prune
    crate::common::chatter_cmd()
        .args(["convert", "to-json"])
        .arg(&input_dir)
        .arg("--output-dir")
        .arg(&output_dir)
        .arg("--prune")
        .assert()
        .success()
        .stderr(predicate::str::contains("1 pruned"));

    // Orphan should be gone, original should remain
    assert!(!output_dir.join("orphan.json").exists());
    assert!(output_dir.join("a.json").exists());
    Ok(())
}

/// An input with no transcript (an empty directory, such as an unmounted
/// mount point) is refused before anything is converted or pruned: `--prune`
/// over it would read every JSON file under `--output-dir` as an orphan and
/// delete it.
/// Guards: An empty source population cannot authorize pruning existing reports.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. The real empty input directory must fail and preserve its unrelated nested JSON
///   destination.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_to_json_prune_refuses_an_empty_input() -> Result<(), TestError> {
    let dir = tempdir()?;
    let input_dir = dir.path().join("mount-point");
    fs::create_dir_all(&input_dir)?;
    let output_dir = dir.path().join("json");
    fs::create_dir_all(output_dir.join("corpus"))?;
    fs::write(output_dir.join("corpus/a.json"), "{}")?;

    crate::common::chatter_cmd()
        .args(["convert", "to-json"])
        .arg(&input_dir)
        .arg("--output-dir")
        .arg(&output_dir)
        .arg("--prune")
        .assert()
        .failure()
        .stderr(predicate::str::contains("no .cha files found"));

    assert!(
        output_dir.join("corpus/a.json").exists(),
        "an empty input pruned the output tree"
    );
    Ok(())
}

/// `--prune` never reaches through a link in the output tree: a linked
/// directory `json/shared -> elsewhere` keeps `elsewhere/x.json`, and the
/// empty-directory climb removes nothing outside `--output-dir`.
/// Guards: Pruning preserves linked external files and directories.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. Actual output symlinks must leave their target bytes, directories and links
///   intact while the live source still converts.
/// State: One owned directory tree contains real file/directory symlinks and protected external-
/// within-fixture targets. The actual CLI child must honor link boundaries during traversal and
/// deletion.
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_to_json_prune_does_not_follow_links_out_of_the_output_tree() -> Result<(), TestError> {
    let dir = tempdir()?;
    let input_dir = dir.path().join("corpus");
    fs::create_dir_all(&input_dir)?;
    fs::write(input_dir.join("a.cha"), VALID_CHAT)?;
    let output_dir = dir.path().join("json");
    fs::create_dir_all(&output_dir)?;
    let elsewhere = dir.path().join("elsewhere");
    fs::create_dir_all(elsewhere.join("nested"))?;
    fs::write(elsewhere.join("nested/x.json"), "{}")?;
    talkbank_repo::links::to_directory(&elsewhere, output_dir.join("shared"))?;
    talkbank_repo::links::to_file(elsewhere.join("nested/x.json"), output_dir.join("y.json"))?;

    crate::common::chatter_cmd()
        .args(["convert", "to-json"])
        .arg(&input_dir)
        .arg("--output-dir")
        .arg(&output_dir)
        .arg("--prune")
        .assert()
        .success()
        .stderr(predicate::str::contains("0 pruned"));

    assert!(
        elsewhere.join("nested/x.json").exists(),
        "deleted through a link"
    );
    assert!(
        elsewhere.join("nested").is_dir(),
        "a directory outside was removed"
    );
    assert!(
        output_dir.join("shared").exists(),
        "the link itself was removed"
    );
    assert!(output_dir.join("a.json").exists());
    Ok(())
}

/// Conversion may use an explicitly selected linked output root, but pruning
/// must leave its target's orphan files and directories intact.
/// Guards: A linked output root permits conversion while withholding pruning authority.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. Three equivalent path spellings must preserve the actual symlink and protected
///   orphan bytes while producing the live JSON output.
/// State: One owned directory tree contains an actual root symlink, protected orphan and
/// conversion source. Native metadata/read observations qualify all three path spellings.
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_to_json_prune_does_not_follow_a_linked_output_root() -> Result<(), TestError> {
    let dir = tempdir()?;
    let input_dir = dir.path().join("corpus");
    fs::create_dir_all(&input_dir)?;
    fs::write(input_dir.join("a.cha"), VALID_CHAT)?;
    let elsewhere = dir.path().join("elsewhere");
    fs::create_dir_all(elsewhere.join("nested"))?;
    let protected = elsewhere.join("nested/orphan.json");
    fs::write(&protected, "{\"preserve\":true}")?;
    let output_link = dir.path().join("json");
    talkbank_repo::links::to_directory(&elsewhere, &output_link)?;

    for output_dir in [
        output_link.clone(),
        output_link.join(""),
        output_link.join("."),
    ] {
        crate::common::chatter_cmd()
            .args(["convert", "to-json"])
            .arg(&input_dir)
            .arg("--output-dir")
            .arg(&output_dir)
            .arg("--prune")
            .assert()
            .success()
            .stderr(predicate::str::contains("0 pruned"));
        assert_eq!(fs::read_to_string(&protected)?, "{\"preserve\":true}");
        assert!(output_link.symlink_metadata()?.file_type().is_symlink());
        assert!(
            elsewhere.join("a.json").is_file(),
            "conversion remains supported"
        );
    }
    Ok(())
}

/// Tests directory mode requires --output-dir.
/// Guards: Directory conversion reports a missing output-directory argument.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. A discovered directory target with no --output-dir must fail and name the
///   required option.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_to_json_directory_requires_output_dir() -> Result<(), TestError> {
    let dir = tempdir()?;
    let input_dir = dir.path().join("corpus");
    fs::create_dir_all(&input_dir)?;
    fs::write(input_dir.join("a.cha"), VALID_CHAT)?;

    crate::common::chatter_cmd()
        .args(["convert", "to-json"])
        .arg(&input_dir)
        .assert()
        .failure()
        .stderr(predicate::str::contains("--output-dir"));
    Ok(())
}

// ============================================================================
// ShowAlignment Command Tests
// ============================================================================

/// Tests show alignment basic.
/// Guards: Default and MOR-selected alignment inspection publish their human report.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. The same source file must succeed through both command routes and print the
///   Alignment heading.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_show_alignment_basic() -> Result<(), TestError> {
    let dir = tempdir()?;
    let file_path = dir.path().join("aligned.cha");
    fs::write(&file_path, VALID_CHAT)?;

    crate::common::chatter_cmd()
        .args(["inspect", "alignment"])
        .arg(&file_path)
        .assert()
        .success()
        .stdout(predicate::str::contains("Alignment"));
    crate::common::chatter_cmd()
        .args(["inspect", "alignment"])
        .arg(&file_path)
        .args(["--tier", "mor"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Alignment"));
    Ok(())
}

/// Tests show alignment compact mode.
/// Guards: Compact inspection cannot expand the actual standard-output report.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. The same input is observed through both process modes and compared by real
///   stdout byte length.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_show_alignment_compact_mode() -> Result<(), TestError> {
    let dir = tempdir()?;
    let file_path = dir.path().join("aligned.cha");
    fs::write(&file_path, VALID_CHAT)?;

    let normal_output = crate::common::chatter_cmd()
        .args(["inspect", "alignment"])
        .arg(&file_path)
        .output()?;

    let compact_output = crate::common::chatter_cmd()
        .args(["inspect", "alignment"])
        .arg(&file_path)
        .arg("--compact")
        .output()?;

    // Compact output should be shorter
    if compact_output.stdout.len() > normal_output.stdout.len() {
        return Err(TestError::Failure(
            "Compact mode should produce less or equal output".to_string(),
        ));
    }
    Ok(())
}

// ============================================================================
// Help and Version Tests
// ============================================================================

// Test state cli-no-input: a real chatter child prints help, usage or catalog text and an
// exit status; it reads no input file and needs no fixture directory, and its cache is the
// shared test-only cache from common::chatter_cmd.

/// Tests help command.
/// Guards: Top-level help publishes supported commands and onboarding guidance.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. The binary must exit successfully and print validate, format, convert and
///   Getting started text.
/// State: [cli-no-input]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_help_command() {
    crate::common::chatter_cmd()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("validate"))
        .stdout(predicate::str::contains("format"))
        .stdout(predicate::str::contains("convert"))
        .stdout(predicate::str::contains("Getting started"));
}

/// Tests validate help.
/// Guards: Validation help publishes its supported alignment/cache options.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. The real command's help descriptor must show --skip-alignment and
///   --refresh-cache.
/// State: [cli-no-input]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_validate_help() {
    crate::common::chatter_cmd()
        .arg("validate")
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("--skip-alignment"))
        .stdout(predicate::str::contains("--refresh-cache"));
}

/// Tests no args shows help.
/// Guards: An empty command line exits successfully with usage guidance.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. The binary's actual startup path must publish Usage on stdout.
/// State: [cli-no-input]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_no_args_shows_help() {
    crate::common::chatter_cmd()
        .assert()
        .success()
        .stdout(predicate::str::contains("Usage"));
}

// ============================================================================
// Error Handling Tests
// ============================================================================

/// Tests missing required argument.
/// Guards: A missing validation target is a usage exit two.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. The subprocess must preserve both the exact clap usage exit and
///   required-argument wording.
/// State: [cli-no-input]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_missing_required_argument() {
    crate::common::chatter_cmd()
        .arg("validate")
        .assert()
        .code(2)
        .stderr(predicate::str::contains("required"));
}

// ============================================================================
// Exit Code Contract Tests
// ============================================================================

// ============================================================================
// Strict Linkers (--strict-linkers) Tests
// ============================================================================

/// CHAT file with self-completion linker (+,) and no preceding interrupted
/// utterance. Without --strict-linkers this should pass; with it, E351 fires.
const CHAT_WITH_SELF_COMPLETION_ORPHAN: &str = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Child\n@ID:\teng|corpus|CHI|||||Child|||\n*CHI:\t+, hello world .\n@End\n";

/// Every flag a spec example tells a reader to pass is a flag this binary has.
///
/// SURVIVES a type change, and says which category: this reaches the OUTSIDE
/// world, namely a subprocess and its argument parser. `RuleProfile::cli_flag`
/// lives in the spec vocabulary crate and clap's `long` lives here; no
/// signature relates them, and the vocabulary crate does not depend on clap.
///
/// What it buys: a generated error page for an opt-in code says "requires
/// `--strict-linkers`", and a reader copies that into a terminal. Rename the
/// clap `long` and, without this, every gate stays green while eight
/// published pages advertise a flag the binary rejects. The doc on `cli_flag`
/// claimed this test existed before it did, which is the same defect one
/// level up.
/// Guards: Published rule-profile flags are accepted by the actual binary.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. Every vocabulary-issued CLI flag must successfully validate the written control
///   through real clap and command dispatch.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn every_rules_profile_flag_is_a_flag_this_binary_accepts() -> Result<(), TestError> {
    use talkbank_spec_vocabulary::rule_profile::RuleProfile;

    let dir = tempdir()?;
    let file_path = dir.path().join("valid.cha");
    fs::write(&file_path, VALID_CHAT)?;

    for profile in RuleProfile::ALL {
        let Some(flag) = profile.cli_flag() else {
            continue;
        };
        // Passing it must be ACCEPTED, not merely present in the help text: a
        // flag can be documented and removed, and a `--help` grep would still
        // find it in a sentence describing something else.
        crate::common::chatter_cmd()
            .arg("validate")
            .arg(flag)
            .arg(&file_path)
            .assert()
            .success();
    }
    Ok(())
}

// ============================================================================
// Cascading Error Hint Tests
// ============================================================================

// ============================================================================
// Strict Linkers (--strict-linkers) Tests
// ============================================================================

/// Self-completion orphan triggers E351 when --strict-linkers is enabled.
/// Guards: The same orphan source passes relaxed validation and fails strict validation.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. Two invocations over one file must distinguish success from E351 through the
///   real CLI option.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn strict_linkers_on_rejects_orphan_self_completion() -> Result<(), TestError> {
    let dir = tempdir()?;
    let file_path = dir.path().join("orphan.cha");
    fs::write(&file_path, CHAT_WITH_SELF_COMPLETION_ORPHAN)?;

    crate::common::chatter_cmd()
        .arg("validate")
        .arg(&file_path)
        .assert()
        .success();
    crate::common::chatter_cmd()
        .arg("validate")
        .arg("--strict-linkers")
        .arg(&file_path)
        .assert()
        .failure()
        .stderr(predicate::str::contains("E351"));
    Ok(())
}

// ============================================================================
// E302: the code no spec fixture can carry
// ============================================================================

/// A main tier with a replacement whose text is empty, and NO trailing newline.
///
/// The missing final newline is the whole point and is why this constant is
/// here rather than in `spec/rules/E302/`: a file without its final newline
/// tests its rule plus a MISSING-newline recovery node, which a rule's
/// example is kept free of, so no rule example expresses this input.
const REPLACEMENT_AT_EOF_WITHOUT_NEWLINE: &str = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n@ID:\teng|corpus|CHI|||||Target_Child|||\n*CHI:\thello [: ] .";

/// Empty replacements remain invalid with or without the final newline.
///
/// This is a file-byte boundary the fixture generator normalizes away. The
/// source-bound whole-file traversal now retains the replacement's structural
/// diagnostic in both cases; do not reintroduce the old fragment reparse merely
/// to preserve its E302 diagnostic identity.
/// Guards: An empty replacement remains invalid at both actual file endings.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. The two saved byte populations differ only by final newline, which fixture
///   generation normally normalizes away, and both require E376.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn empty_replacement_at_eof_is_rejected_with_or_without_newline() -> Result<(), TestError> {
    let dir = tempdir()?;

    let at_eof = dir.path().join("no_final_newline.cha");
    fs::write(&at_eof, REPLACEMENT_AT_EOF_WITHOUT_NEWLINE)?;
    crate::common::chatter_cmd()
        .arg("validate")
        .arg(&at_eof)
        .assert()
        .failure()
        .stderr(predicate::str::contains("E376"));

    let with_newline = dir.path().join("with_final_newline.cha");
    fs::write(
        &with_newline,
        format!("{REPLACEMENT_AT_EOF_WITHOUT_NEWLINE}\n"),
    )?;
    crate::common::chatter_cmd()
        .arg("validate")
        .arg(&with_newline)
        .assert()
        .failure()
        .stderr(predicate::str::contains("E376"));

    Ok(())
}

// ============================================================================
// CLAN Help Grouping
// ============================================================================

// ============================================================================
// checks list
// ============================================================================

/// `chatter checks list` prints every check and exits 0 without
/// requiring a path argument. Every generated code has its actual enforcement
/// state printed; the registry owns per-code policy, not this test.
/// Guards: The check catalog publishes each code once with its actual enforcement state.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. Real help/list output must retain Active/OptIn/Planned labels, full per-code
///   rows and the exact generated total.
/// State: [cli-no-input]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn list_checks_reports_all_enforcement_states() -> Result<(), TestError> {
    use talkbank_model::{CheckStatus, ErrorCode};

    for help in ["-h", "--help"] {
        crate::common::chatter_cmd()
            .args(["checks", "list", help])
            .assert()
            .success()
            .stdout(predicate::str::contains("diagnostics"));
    }

    let output = crate::common::chatter_cmd()
        .args(["checks", "list"])
        .output()?;
    assert!(output.status.success());
    let stdout = std::str::from_utf8(&output.stdout)
        .map_err(|error| TestError::Failure(format!("check listing is not UTF-8: {error}")))?;
    let mut counts = [0usize; 3];
    for code in ErrorCode::iter() {
        let (index, label) = match code.check_status() {
            CheckStatus::Active => (0, "Active"),
            CheckStatus::OptIn => (1, "Opt-in: needs its rule option"),
            CheckStatus::Planned => (2, "Planned"),
        };
        counts[index] += 1;
        let code_match = format!("  {}  ", code.as_str());
        let label_suffix = format!("({label})");
        assert_eq!(
            stdout
                .lines()
                .filter(|line| line.contains(&code_match) && line.ends_with(&label_suffix))
                .count(),
            1,
            "listing for {code:?}"
        );
    }
    assert!(counts.into_iter().all(|count| count > 0));
    assert!(stdout.contains(&format!(
        "Total: {} checks ({} Active, {} Opt-in, {} Planned)",
        ErrorCode::all().len(),
        counts[0],
        counts[1],
        counts[2]
    )));
    Ok(())
}

// ============================================================================
// Debug Sanitize Tests (`chatter debug sanitize`)
// ============================================================================

/// Source words must not appear in sanitize output written to stdout.
/// Guards: Redaction stdout retains structure while replacing original lexical words.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. The actual experimental command must remove hello/world and publish CHI plus
///   worda/wordb.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_sanitize_stdout_strips_words() -> Result<(), TestError> {
    let dir = tempdir()?;
    let input = dir.path().join("input.cha");
    fs::write(&input, VALID_CHAT)?;

    crate::common::chatter_cmd()
        .args(["experimental", "transform", "redact"])
        .arg(&input)
        .assert()
        .success()
        .stdout(predicate::str::contains("hello").not())
        .stdout(predicate::str::contains("world").not())
        .stdout(predicate::str::contains("*CHI:"))
        .stdout(predicate::str::contains("worda"))
        .stdout(predicate::str::contains("wordb"));
    Ok(())
}

/// `--output` writes the sanitized result to a file.
/// Guards: Redaction publishes placeholder content at the actual output path.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. The saved bytes must omit both original lexical words and retain CHI and worda.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_sanitize_output_file() -> Result<(), TestError> {
    let dir = tempdir()?;
    let input = dir.path().join("input.cha");
    let output = dir.path().join("sanitized.cha");
    fs::write(&input, VALID_CHAT)?;

    crate::common::chatter_cmd()
        .args(["experimental", "transform", "redact"])
        .arg(&input)
        .arg("--output")
        .arg(&output)
        .assert()
        .success();

    let body = fs::read_to_string(&output)?;
    assert!(
        !body.contains("hello"),
        "source word leaked into file:\n{body}"
    );
    assert!(
        !body.contains("world"),
        "source word leaked into file:\n{body}"
    );
    assert!(body.contains("*CHI:"), "speaker code missing:\n{body}");
    assert!(body.contains("worda"), "placeholder worda missing:\n{body}");
    Ok(())
}

/// A `@u` phonetic form (UNIBET/IPA in a word slot) must validate clean
/// and must surface in `to-json` as TYPED PHONETIC content, not as an
/// orthographic text node. The fixture is the real aphasia pattern:
/// phonetic surface + `[: target]` replacement + `[* code]` error.
/// Guards: Phonetic @u content is typed as phonetic in actual JSON output.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. Conversion must emit the authored @u word as phonetic while retaining the
///   replacement and error annotation.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_to_json_types_u_form_content_as_phonetic() -> Result<(), TestError> {
    let dir = tempdir()?;
    let file_path = dir.path().join("unibet.cha");
    fs::write(
        &file_path,
        "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n\
         @ID:\teng|test|CHI|3;|female|||Target_Child|||\n\
         *CHI:\ts\u{026a}nd\u{259}\u{02de}w\u{0251}n@u [: syndrome] [* n:k] .\n@End\n",
    )?;

    let output = crate::common::chatter_cmd()
        .args(["convert", "to-json"])
        .arg(&file_path)
        .output()?;
    let observed = crate::common::json_output::SuccessfulJson::admit(output)?;
    let word = &observed.value()["lines"][5]["main"]["content"]["content"][0];
    assert_eq!(word["type"], "replaced_word");
    assert_eq!(word["word"]["form_type"], "u");
    assert_eq!(
        word["word"]["content"],
        serde_json::json!([{"type": "phonetic", "content": "sɪndə˞wɑn"}])
    );
    assert_eq!(word["replacement"]["words"][0]["raw_text"], "syndrome");
    assert_eq!(word["scoped_annotations"][0]["code"], "n:k");
    Ok(())
}

/// A mid-word syllable pause chain (`or^ga^ni^zi^ra`, `rhi^noceros`) is
/// ONE word and validates clean. Regression: the v0.3.3 overlap-port
/// grammar (6192c178) weighted interior overlap readings with
/// prec.dynamic(2) but left `syllable_pause` out of the interior lead
/// set, so GLR tie-breaking fragmented `or^ga^ni^zi^ra` into `or` +
/// `^ga^ni^zi^ra`, and E252 then fired on the caret-initial fragment
/// (2026-07-15 field report from real Croatian aphasia-protocol data).
/// Guards: Syllable-pause chains remain complete lexical words through the CLI.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. Conversion admits only valid CHAT and must emit both full caret-bearing
///   spellings as words at the authored tier positions.
/// State: [cli-owned-tempdir]
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_mid_word_syllable_pause_chain_is_one_word_and_valid() -> Result<(), TestError> {
    let dir = tempdir()?;
    let file_path = dir.path().join("sylpause.cha");
    fs::write(
        &file_path,
        "@UTF8\n@Begin\n@Languages:\thrv\n@Participants:\tPAR Participant\n\
         @ID:\thrv|test|PAR|||||Participant|||\n\
         *PAR:\tneka or^ga^ni^zi^ra ba [///] \u{0161}ta je .\n\
         *PAR:\trhi^noceros je .\n@End\n",
    )?;

    let output = crate::common::chatter_cmd()
        .args(["convert", "to-json"])
        .arg(&file_path)
        .output()?;
    let observed = crate::common::json_output::SuccessfulJson::admit(output)?;
    let lines = &observed.value()["lines"];
    for (line, part, spelling) in [(5, 1, "or^ga^ni^zi^ra"), (6, 0, "rhi^noceros")] {
        let word = &lines[line]["main"]["content"]["content"][part];
        assert_eq!(word["type"], "word");
        assert_eq!(word["raw_text"], spelling);
    }
    Ok(())
}

/// Conversion must refuse every supported alias without changing the input.
/// Guards: Both conversion directions refuse every source-file alias without mutation.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. Actual identical-path, hard-link and Unix symlink destinations must preserve
///   original bytes, while a separate existing destination remains replaceable.
/// State: One owned directory contains actual input/output files, hard links and Unix symlinks.
/// Real conversion children and byte reads qualify identity refusal and independent destination
/// replacement.
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_json_conversion_refuses_source_aliases() -> Result<(), TestError> {
    let dir = tempdir()?;
    let chat = dir.path().join("example.cha");
    let json = dir.path().join("example.json");
    fs::write(&chat, VALID_CHAT)?;
    crate::common::chatter_cmd()
        .args(["convert", "to-json"])
        .arg(&chat)
        .arg("--output")
        .arg(&json)
        .assert()
        .success();

    for (command, input) in [("to-json", &chat), ("from-json", &json)] {
        let original = fs::read(input)?;
        let hard_link = dir.path().join(format!("{command}-hard-link"));
        fs::hard_link(input, &hard_link)?;
        let outputs = vec![input.clone(), hard_link];
        let outputs = {
            let mut outputs = outputs;
            let symlink = dir.path().join(format!("{command}-symlink"));
            talkbank_repo::links::to_file(input, &symlink)?;
            outputs.push(symlink);
            outputs
        };
        for output in outputs {
            crate::common::chatter_cmd()
                .args(["convert", command])
                .arg(input)
                .arg("--output")
                .arg(&output)
                .assert()
                .code(1)
                .stderr(predicate::str::contains("output aliases input"));
            assert_eq!(fs::read(input)?, original);
            assert_eq!(fs::read(output)?, original);
        }
        // A separate existing destination remains replaceable.
        let separate = dir.path().join(format!("{command}-separate"));
        fs::write(&separate, "old output")?;
        crate::common::chatter_cmd()
            .args(["convert", command])
            .arg(input)
            .arg("--output")
            .arg(&separate)
            .assert()
            .success();
        assert_ne!(fs::read(separate)?, b"old output");
        assert_eq!(fs::read(input)?, original);
    }
    Ok(())
}

/// An export must protect the entire input population, even an input whose own
/// conversion runs in a different worker or whose timestamp permits skipping.
/// Guards: Parallel directory conversion protects every member of its input population.
/// Kind: boundary
/// Not a type: CliHarness/TestProgram retain admitted program identity and cache isolation.
///   SuccessfulJson carries completed status and decoded output where JSON consumers need it.
///   Filesystem discovery, selected command wiring and process descriptors remain external
///   observations. Actual own/other-file hard-link and symlink aliases under incremental/rebuild
///   modes must fail once, convert the other member and preserve all input bytes.
/// State: Each matrix row owns fresh two-file input/output directories and real alias links. The
/// actual jobs-two child and saved byte reads qualify cross-worker population protection.
/// Concurrency: [cli-shared-test-cache]
#[test]
fn test_to_json_directory_refuses_population_aliases() -> Result<(), TestError> {
    #[derive(Clone, Copy)]
    enum Alias {
        HardLink,
        Symlink,
    }
    enum Refresh {
        Incremental,
        Force,
    }
    let aliases = [Alias::HardLink, Alias::Symlink];
    for alias in aliases {
        for target in ["a.cha", "b.cha"] {
            for refresh in [Refresh::Incremental, Refresh::Force] {
                let dir = tempdir()?;
                let inputs = dir.path().join("corpus");
                let outputs = dir.path().join("json");
                fs::create_dir_all(&inputs)?;
                fs::create_dir_all(&outputs)?;
                let first = inputs.join("a.cha");
                let second = inputs.join("b.cha");
                fs::write(&first, VALID_CHAT)?;
                fs::write(&second, VALID_CHAT)?;
                let output = outputs.join("a.json");
                match alias {
                    Alias::HardLink => fs::hard_link(inputs.join(target), &output)?,
                    Alias::Symlink => talkbank_repo::links::to_file(inputs.join(target), &output)?,
                }
                let mut command = crate::common::chatter_cmd();
                command
                    .args(["convert", "to-json"])
                    .arg(&inputs)
                    .arg("--output-dir")
                    .arg(&outputs)
                    .args(["--jobs", "2"]);
                match refresh {
                    Refresh::Incremental => {}
                    Refresh::Force => {
                        command.arg("--rebuild");
                    }
                }
                command
                    .assert()
                    .code(1)
                    .stderr(predicate::str::contains("output aliases input"))
                    .stderr(predicate::str::contains(
                        "1 converted, 0 up-to-date, 1 failed",
                    ));
                assert_eq!(fs::read_to_string(&first)?, VALID_CHAT);
                assert_eq!(fs::read_to_string(&second)?, VALID_CHAT);
                assert_eq!(fs::read_to_string(&output)?, VALID_CHAT);
                let restored: serde_json::Value =
                    serde_json::from_slice(&fs::read(outputs.join("b.json"))?)?;
                assert!(restored.is_object());
            }
        }
    }
    Ok(())
}
