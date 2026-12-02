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

//! Tests for validation cache functionality
//!
//! These journeys qualify real CLI, filesystem and SQLite wiring. Pure cache
//! identity and verdict policies use the existing VerdictReader/ValidationCache
//! seams in the transform and cache crates. No elapsed-time probe is used.

use std::fs;
use talkbank_parser_tests::test_error::TestError;
use tempfile::tempdir;

use crate::common::{CliHarness, assert_failure, assert_success, combined_output};

// Integration tests for the validation cache, exercised via CLI commands.

use std::path::Path;

/// Run `chatter validate` through the isolated CLI harness.
fn run_validate(
    harness: &CliHarness,
    path: &Path,
    extra_args: &[&str],
) -> Result<std::process::Output, TestError> {
    harness.run_validate(path, extra_args)
}

// Test concurrency chatter-cache-tests-isolation: each invocation owns a CliHarness home XDG cache
// and temporary source directory. Child-only environment and cwd settings avoid global mutation
// and shared caches.

// Test state chatter-cache-tests-state: each journey needs real CLI processes and an isolated
// filesystem/SQLite cache to observe persistence wiring or noncreation. The content-key journey
// restores mtime explicitly and uses no clock wait.

/// `--roundtrip` answers on every run, cached or not.
///
/// The roundtrip verdict is cached beside the validity verdict, and a second
/// run serves both from the cache. Until 2026-09-08 the cached branch built
/// the file's status but never counted the roundtrip, so the summary of a
/// warm run said `Passed: 0` for a file whose roundtrip had passed (and
/// `Failed: 0` for one whose roundtrip had failed): the user asked a question
/// and the answer was silently dropped. Both runs must say the same thing.
/// The failure polarity has no fixture here, because no valid file in the
/// repository writes back differently; it is counted by the same single
/// owner (`update_stats`) as the pass.
/// Guards: Warm cache output retains the previously computed roundtrip pass count.
/// Kind: journey
/// Not a type: ContentHash binds verdicts to actual read bytes and CacheIdentity binds rules parser
///   and alignment coverage. VerdictReader and ValidationCache already provide pure/double seams
///   for decision matrices. These retained journeys qualify actual CLI-to-storage wiring. Two
///   actual child requests must preserve roundtrip summary and report one persisted cache hit.
/// State: [chatter-cache-tests-state]
/// Concurrency: [chatter-cache-tests-isolation]
#[test]
fn test_roundtrip_is_counted_on_a_cache_hit() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let fixture =
        crate::common::reference_fixture("corpus/reference/languages/eng-conversation.cha");
    let cold = run_validate(&harness, &fixture, &["--roundtrip"])?;
    assert_success(&cold, "cold run with --roundtrip");
    let cold_text = combined_output(&cold);
    if !cold_text.contains("=== Roundtrip ===\nPassed: 1\nFailed: 0") {
        return Err(TestError::Failure(format!(
            "cold run should count one passed roundtrip, got:\n{cold_text}"
        )));
    }
    let warm = run_validate(&harness, &fixture, &["--roundtrip"])?;
    assert_success(&warm, "warm run with --roundtrip");
    let warm_text = combined_output(&warm);
    if !warm_text.contains("Cache hits: 1") {
        return Err(TestError::Failure(format!(
            "warm run should be served from the cache, got:\n{warm_text}"
        )));
    }
    if !warm_text.contains("=== Roundtrip ===\nPassed: 1\nFailed: 0") {
        return Err(TestError::Failure(format!(
            "warm run should count the cached roundtrip, got:\n{warm_text}"
        )));
    }
    Ok(())
}

/// Tests cache invalidation after file modification.
/// Guards: Changed bytes invalidate a cached verdict despite equal size and restored modification
///   time.
/// Kind: journey
/// Not a type: ContentHash binds verdicts to actual read bytes and CacheIdentity binds rules parser
///   and alignment coverage. VerdictReader and ValidationCache already provide pure/double seams
///   for decision matrices. These retained journeys qualify actual CLI-to-storage wiring. Actual
///   file replacement must change a valid warm hit to E370 with zero hits using the same native
///   path and metadata.
/// State: [chatter-cache-tests-state]
/// Concurrency: [chatter-cache-tests-isolation]
#[test]
fn test_cache_invalidation_after_file_modification() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let file_path = dir.path().join("content-key.cha");
    fs::write(&file_path, VALID_CHAT)?;
    let original_time = fs::metadata(&file_path)?.modified()?;
    let cold = run_validate(&harness, &file_path, &[])?;
    assert_success(&cold, "initial valid source");
    assert_eq!(cache_hits(&cold)?, 0);
    let warm = run_validate(&harness, &file_path, &[])?;
    assert_success(&warm, "unchanged source");
    assert_eq!(cache_hits(&warm)?, 1);

    // Same length and restored mtime deliberately invalidate metadata-only keys.
    let changed = VALID_CHAT.replace("hello world .", "hello [/]   .");
    assert_eq!(changed.len(), VALID_CHAT.len());
    fs::write(&file_path, &changed)?;
    fs::File::options()
        .write(true)
        .open(&file_path)?
        .set_times(fs::FileTimes::new().set_modified(original_time))?;
    assert_eq!(fs::metadata(&file_path)?.modified()?, original_time);
    let changed = run_validate(&harness, &file_path, &[])?;
    assert_eq!(changed.status.code(), Some(1));
    assert_eq!(cache_hits(&changed)?, 0);
    assert!(combined_output(&changed).contains("E370"));
    Ok(())
}

/// `--force` clears the rows the run itself wrote, whatever spelling of the
/// path the user typed: relative, `./`, absolute as the user's shell spells
/// it (on macOS a temporary directory is `/var/...`, which the operating
/// system resolves to `/private/var/...`), or through `..`: every spelling
/// is one resolved location.
/// Guards: Refresh resolves every supported path spelling to the actual persisted cache row.
/// Kind: journey
/// Not a type: ContentHash binds verdicts to actual read bytes and CacheIdentity binds rules parser
///   and alignment coverage. VerdictReader and ValidationCache already provide pure/double seams
///   for decision matrices. These retained journeys qualify actual CLI-to-storage wiring. Relative
///   dot absolute and parent-directory spellings must each clear exactly one row through child cwd
///   resolution.
/// State: [chatter-cache-tests-state]
/// Concurrency: [chatter-cache-tests-isolation]
#[test]
fn force_clears_rows_whatever_spelling_the_argument_used() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let content = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n@ID:\teng|corpus|CHI|||||Target_Child|||\n*CHI:\thello world .\n@End\n";
    fs::write(dir.path().join("a.cha"), content)?;
    fs::create_dir_all(dir.path().join("sub"))?;
    let absolute = dir.path().join("a.cha");
    let absolute = absolute
        .to_str()
        .ok_or_else(|| TestError::Failure("temporary path is not UTF-8".to_owned()))?
        .to_owned();
    let validate = |extra: &[&str]| {
        harness
            .chatter_cmd()
            .current_dir(dir.path())
            .args(["validate", "a.cha", "--format", "json"])
            .args(extra)
            .output()
    };
    assert!(validate(&[])?.status.success());
    for spelling in ["a.cha", "./a.cha", absolute.as_str(), "sub/../a.cha"] {
        let output = harness
            .chatter_cmd()
            .current_dir(dir.path())
            .args(["validate", spelling, "--format", "json", "--refresh-cache"])
            .output()?;
        assert!(output.status.success(), "{}", combined_output(&output));
        let cleared: Vec<serde_json::Value> = crate::common::parse_json_lines(&output.stdout)?
            .into_iter()
            .filter(|record| record["action"] == "clear")
            .collect();
        assert_eq!(
            cleared
                .first()
                .and_then(|record| record["entries_cleared"].as_u64()),
            Some(1),
            "{spelling}: {}",
            combined_output(&output)
        );
    }
    Ok(())
}

/// `--force` must clear the cache for EVERY input path, not only the first.
///
/// Regression: `initialize_validation_cache` cleared by the cosmetic
/// `summary_label` (the first input arg), so `chatter validate --force a.cha
/// b.cha` silently served b.cha's stale verdict. Found 2026-07-30 when a
/// gate-removal measurement over 994 CA files reported near-zero impact
/// because 993 of the verdicts came from the cache of the PREVIOUS build
/// (same rules fingerprint, changed rule behavior).
/// Guards: Refresh clears every requested input row before validation.
/// Kind: journey
/// Not a type: ContentHash binds verdicts to actual read bytes and CacheIdentity binds rules parser
///   and alignment coverage. VerdictReader and ValidationCache already provide pure/double seams
///   for decision matrices. These retained journeys qualify actual CLI-to-storage wiring. Two
///   actual CLI inputs must clear two stored rows despite sharing one run summary label.
/// State: [chatter-cache-tests-state]
/// Concurrency: [chatter-cache-tests-isolation]
#[test]
// Reason: the paths are command-line arguments for the child, spelled as the host spells them.
#[allow(clippy::disallowed_methods)]
fn test_force_flag_clears_cache_for_every_input_path() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let content = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n@ID:\teng|corpus|CHI|||||Target_Child|||\n*CHI:\thello world .\n@End\n";
    let file_a = dir.path().join("a.cha");
    let file_b = dir.path().join("b.cha");
    fs::write(&file_a, content)?;
    fs::write(&file_b, content)?;
    let a = file_a.to_string_lossy().to_string();
    let b = file_b.to_string_lossy().to_string();

    // Populate the cache for both files.
    let output1 = harness.run_output(&["validate", &a, &b])?;
    if !output1.status.success() {
        return Err(TestError::Failure(
            "initial validation should succeed".to_string(),
        ));
    }

    // Force-refresh both. Both cached entries must be cleared.
    let output2 = harness.run_output(&["validate", "--refresh-cache", &a, &b])?;
    if !output2.status.success() {
        return Err(TestError::Failure(
            "forced validation should succeed".to_string(),
        ));
    }
    let stderr = String::from_utf8_lossy(&output2.stderr);
    if !stderr.contains("Cleared 2 cache entries") {
        return Err(TestError::Failure(format!(
            "--force must clear every input path's entries; stderr: {stderr}"
        )));
    }
    Ok(())
}

/// A minimal valid CHAT file, used by the cache-partitioning tests below.
const VALID_CHAT: &str = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n@ID:\teng|corpus|CHI|||||Target_Child|||\n*CHI:\thello world .\n@End\n";

/// A CHAT file whose only diagnostic is E370 (a retrace marker with nothing
/// after it), so `--suppress E370` empties its diagnostic set entirely.
const E370_CHAT: &str = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n@ID:\teng|corpus|CHI|||||Target_Child|||\n*CHI:\thello world [/] .\n@End\n";

/// Read the `Cache hits: N` figure out of a text-format run summary.
///
/// Asserting on COUNTED WORK rather than elapsed time is deliberate: every
/// cache regression this project has actually shipped was a change in how many
/// files got re-validated, which is an exact integer the summary already
/// prints, whereas a wall-clock threshold is machine-dependent and goes flaky.
pub(crate) fn cache_hits(output: &std::process::Output) -> Result<usize, TestError> {
    let stdout = String::from_utf8_lossy(&output.stdout);
    stdout
        .lines()
        .find_map(|line| line.strip_prefix("Cache hits: "))
        .ok_or_else(|| TestError::Failure(format!("no `Cache hits:` line in summary:\n{stdout}")))?
        .trim()
        .parse::<usize>()
        .map_err(|error| TestError::Failure(format!("unparsable cache-hit count: {error}")))
}

/// Two validation runs that differ ONLY in `--suppress` must share one cache.
///
/// # The regression this pins (introduced in v0.6.0)
///
/// `--suppress` is a PRESENTATION preference: it changes which diagnostics the
/// user is shown, never which diagnostics the validator computes. v0.6.0 folded
/// the suppression set into the cache key, so every distinct `--suppress` list
/// got its own private cache and a second run over the ~106,000-file corpus
/// re-validated all of it from cold. The invariant is a count, not a duration:
/// on the second run every file must be a cache HIT.
/// Guards: Presentation suppression reuses the same three valid persisted cache rows.
/// Kind: journey
/// Not a type: ContentHash binds verdicts to actual read bytes and CacheIdentity binds rules parser
///   and alignment coverage. VerdictReader and ValidationCache already provide pure/double seams
///   for decision matrices. These retained journeys qualify actual CLI-to-storage wiring. Changing
///   only the child suppress option must yield three cache hits after the actual initial directory
///   run.
/// State: [chatter-cache-tests-state]
/// Concurrency: [chatter-cache-tests-isolation]
#[test]
fn suppression_does_not_partition_the_validation_cache() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    for index in 1..=3 {
        fs::write(dir.path().join(format!("file{index}.cha")), VALID_CHAT)?;
    }

    let cold = run_validate(&harness, dir.path(), &[])?;
    assert_success(&cold, "cold validation run");
    if cache_hits(&cold)? != 0 {
        return Err(TestError::Failure(
            "the first run over an empty cache cannot hit anything".to_string(),
        ));
    }

    let suppressed = run_validate(&harness, dir.path(), &["--suppress", "E370"])?;
    assert_success(&suppressed, "suppressed validation run");
    let hits = cache_hits(&suppressed)?;
    if hits != 3 {
        return Err(TestError::Failure(format!(
            "a run differing only in --suppress must reuse the cache the first run \
             filled: expected 3 cache hits, got {hits}. A presentation preference is \
             in the cache key."
        )));
    }
    Ok(())
}

/// `--strict-linkers` genuinely changes WHAT IS COMPUTED (it turns on
/// the opt-in linker rules), so unlike `--suppress` it MUST partition the
/// cache: a verdict
/// reached without those checks is not an answer for a run that wants them.
///
/// The companion to the test above: together they pin both directions, which
/// is what stops "share everything" being an acceptable fix for the
/// suppression regression.
/// Guards: Strict linker computation uses a separate cache identity.
/// Kind: journey
/// Not a type: ContentHash binds verdicts to actual read bytes and CacheIdentity binds rules parser
///   and alignment coverage. VerdictReader and ValidationCache already provide pure/double seams
///   for decision matrices. These retained journeys qualify actual CLI-to-storage wiring. The child
///   strict-linkers option must produce zero hits after lenient rows have actually been persisted.
/// State: [chatter-cache-tests-state]
/// Concurrency: [chatter-cache-tests-isolation]
#[test]
fn strict_linkers_does_partition_the_validation_cache() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    for index in 1..=3 {
        fs::write(dir.path().join(format!("file{index}.cha")), VALID_CHAT)?;
    }

    let lenient = run_validate(&harness, dir.path(), &[])?;
    assert_success(&lenient, "lenient validation run");

    let strict = run_validate(&harness, dir.path(), &["--strict-linkers"])?;
    assert_success(&strict, "strict-linkers validation run");
    let hits = cache_hits(&strict)?;
    if hits != 0 {
        return Err(TestError::Failure(format!(
            "--strict-linkers runs extra checks, so a lenient verdict must not be \
             served to it: expected 0 cache hits, got {hits}"
        )));
    }
    Ok(())
}

/// Suppression hides lines and never changes the verdict: the code
/// disappears from the report, and a file whose only diagnostic was
/// suppressed is still invalid, says so, and fails the run.
///
/// Until 0.36 suppression decided the status (a file whose every error was
/// suppressed counted valid), so `--suppress E316` reported an invalid file
/// as valid. The status now comes from full validation alone; presentation
/// is applied after it. The cached value stays the narrower fact "this file
/// produced no diagnostics at all", the same under every policy.
/// Guards: Suppressing the only E370 finding hides it while the file stays invalid and the run fails.
/// Kind: journey
/// Not a type: the runner's status is made from the validity proof before presentation, so no type
///   lets suppression reach it; what remains is the CLI wiring of `--suppress` to presentation and
///   of status to exit code and summary, which only a real run shows.
/// State: [chatter-cache-tests-state]
/// Concurrency: [chatter-cache-tests-isolation]
#[test]
fn suppressing_the_only_diagnostic_hides_it_but_keeps_the_verdict() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    fs::write(dir.path().join("retrace.cha"), E370_CHAT)?;

    let unsuppressed = run_validate(&harness, dir.path(), &[])?;
    assert_failure(&unsuppressed, "a file with E370 must fail validation");
    if !combined_output(&unsuppressed).contains("E370") {
        return Err(TestError::Failure(
            "the unsuppressed run must report E370".to_string(),
        ));
    }

    let suppressed = run_validate(&harness, dir.path(), &["--suppress", "E370"])?;
    assert_failure(
        &suppressed,
        "suppression must not make an invalid file pass",
    );
    let shown = combined_output(&suppressed);
    if shown.contains("error[E370]") {
        return Err(TestError::Failure(format!(
            "a suppressed code must not be reported:\n{shown}"
        )));
    }
    if !shown.contains("Invalid: 1") || !shown.contains("none shown") {
        return Err(TestError::Failure(format!(
            "the file stays invalid, and says its errors are hidden:\n{shown}"
        )));
    }
    Ok(())
}

// Cache management command tests

/// `cache stats` only reads: with no cache it says so, in both formats, and
/// creates nothing. It used to create the directory, its lock file and the
/// database, and migrate it, to report zero entries of a cache it had just
/// made.
/// Guards: Cache stats reports absence in both formats without creating storage.
/// Kind: journey
/// Not a type: ContentHash binds verdicts to actual read bytes and CacheIdentity binds rules parser
///   and alignment coverage. VerdictReader and ValidationCache already provide pure/double seams
///   for decision matrices. These retained journeys qualify actual CLI-to-storage wiring. The
///   actual command must preserve a nonexistent cache directory and return the exact
///   absent-database JSON record.
/// State: [chatter-cache-tests-state]
/// Concurrency: [chatter-cache-tests-isolation]
#[test]
fn cache_stats_on_a_missing_cache_creates_nothing() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let cache_dir = harness.cache_dir();
    let database = cache_dir.join("talkbank-cache.db");

    let text = harness.run_output(&["cache", "stats"])?;
    assert_success(&text, "cache stats with no cache");
    let said = combined_output(&text);
    if !said.contains(&format!("No cache database at {}", database.display())) {
        return Err(TestError::Failure(format!(
            "stats should say there is no cache database, got:\n{said}"
        )));
    }
    if cache_dir.exists() {
        return Err(TestError::Failure(
            "cache stats created the cache directory".to_string(),
        ));
    }

    let json = harness.run_output(&["cache", "stats", "--format", "json"])?;
    assert_success(&json, "cache stats --format json with no cache");
    let record = crate::common::parse_json(&json)?;
    let expected = serde_json::json!({ "database": "absent", "cache_dir": cache_dir });
    if record != expected {
        return Err(TestError::Failure(format!(
            "expected {expected}, got {record}"
        )));
    }
    if cache_dir.exists() {
        return Err(TestError::Failure(
            "cache stats --format json created the cache directory".to_string(),
        ));
    }
    Ok(())
}

/// A dry run says what the clear it previews does. Over a database of an
/// older schema (here one no build migrated) a clear migrates it and then
/// clears; the dry run used to exit 1 with "a schema this build does not
/// read" while the clear went ahead. Now it reports the migration, writes
/// nothing, and the clear does what it said.
/// Guards: Preview reports migration without writing and apply performs that migration before
///   clearing.
/// Kind: journey
/// Not a type: ContentHash binds verdicts to actual read bytes and CacheIdentity binds rules parser
///   and alignment coverage. VerdictReader and ValidationCache already provide pure/double seams
///   for decision matrices. These retained journeys qualify actual CLI-to-storage wiring. An actual
///   zero-byte database must remain untouched on preview and become a current empty database on
///   apply.
/// State: [chatter-cache-tests-state]
/// Concurrency: [chatter-cache-tests-isolation]
#[test]
fn a_dry_run_reports_the_migration_a_clear_performs() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let cache_dir = harness.cache_dir();
    fs::create_dir_all(&cache_dir)?;
    let database = cache_dir.join("talkbank-cache.db");
    fs::write(&database, b"")?;
    let migration = format!(
        "migrate the cache database at {} to this build's schema",
        database.display()
    );

    let dry_run = harness.run_output(&["cache", "clear", "--all"])?;
    assert_success(&dry_run, "cache clear --dry-run over an older schema");
    let said = combined_output(&dry_run);
    if !said.contains(&format!("Would {migration}")) || !said.contains("(dry-run;") {
        return Err(TestError::Failure(format!(
            "the dry run should say it would migrate first, got:\n{said}"
        )));
    }
    let entries: Vec<_> = fs::read_dir(&cache_dir)?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect::<Result<_, _>>()?;
    if fs::metadata(&database)?.len() != 0 || entries.len() != 1 {
        return Err(TestError::Failure(format!(
            "the dry run wrote to the cache directory: {entries:?}"
        )));
    }

    let clear = harness.run_output(&["cache", "clear", "--all", "--apply"])?;
    assert_success(&clear, "cache clear over an older schema");
    let said = combined_output(&clear);
    if !said.contains(&format!(
        "Migrated the cache database at {}",
        database.display()
    )) || !said.contains("Cleared 0 cache entries")
    {
        return Err(TestError::Failure(format!(
            "the clear should migrate, then clear, got:\n{said}"
        )));
    }
    let stats =
        crate::common::parse_json(&harness.run_output(&["cache", "stats", "--format", "json"])?)?;
    if stats["database"] != "current" {
        return Err(TestError::Failure(format!(
            "the clear should leave a current cache, got {stats}"
        )));
    }
    Ok(())
}

/// A cache row written under one parser backend must never serve a run under
/// the other.
///
/// The two backends are independent implementations and are permitted to
/// disagree; that is the entire point of keeping the re2c parser as a
/// specification oracle. A cache that ignores which one produced a verdict
/// therefore hands back an answer the caller did not ask for.
///
/// Observed 2026-08-07 on `a [//] [/] a .`, before the fix: tree-sitter said
/// Invalid, `--parser re2c` said Valid and wrote its row, and the next
/// tree-sitter run reported VALID off a cache hit, contradicting itself with no
/// input change.
///
/// Asserted as "no cross-backend cache hit" rather than as a specific verdict
/// disagreement on purpose. A verdict-based test would pass the moment the two
/// backends happened to agree about this construct, which is exactly when the
/// key is still wrong and nobody notices.
///
/// # Why parser identity is a row namespace
///
/// The obvious fix, folding the backend label into the `version` string, was
/// implemented and then REVERTED because it is measurably worse than the bug.
/// `version_prune` retains exactly the current version plus ONE predecessor
/// (`RetainedVersions`), and its rationale is entirely about build generations
/// (downgrades, bisects, two builds sharing a machine). One binary can already
/// reach two versions via `--strict-linkers`; adding a parser dimension makes
/// four, against a window of two. Measured on a 5,000-file corpus rotating
/// default / `--parser re2c` / `--strict-linkers`: from the third cycle on,
/// EVERY run gets zero cache hits and deletes a full generation plus a VACUUM.
/// That is the shape v0.6.0 was pulled over.
///
/// The fix binds `CacheIdentity` to the pool and namespaces validation row
/// keys by its `ParserKind`. Roundtrip operations use that same identity.
/// `ValidationConfig` derives it from the actual request; the desktop memoizes
/// by that complete identity. No parser choice consumes another retained build
/// generation. A storage regression rotates both parsers across both rule
/// generations and opens maintenance handles between cycles.
/// Guards: Backend identities retain independent reusable cache rows.
/// Kind: journey
/// Not a type: ContentHash binds verdicts to actual read bytes and CacheIdentity binds rules parser
///   and alignment coverage. VerdictReader and ValidationCache already provide pure/double seams
///   for decision matrices. These retained journeys qualify actual CLI-to-storage wiring. Actual
///   re2c tree-sitter re2c requests must miss across backends and then hit the original native row.
/// State: [chatter-cache-tests-state]
/// Concurrency: [chatter-cache-tests-isolation]
#[test]
fn a_row_written_by_one_parser_never_serves_the_other() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let file_path = dir.path().join("cross_backend.cha");
    std::fs::write(
        &file_path,
        "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n\
         @ID:\teng|corpus|CHI|||||Target_Child|||\n*CHI:\tthe dog ran .\n@End\n",
    )?;

    // Populate the cache under the re2c backend.
    let first = run_validate(&harness, &file_path, &["--parser", "re2c"])?;
    assert_success(&first, "cold re2c validation");
    let first_out = combined_output(&first);
    if !first_out.contains("Cache misses: 1") {
        return Err(TestError::Failure(format!(
            "re2c run should have missed a cold cache, got:\n{first_out}"
        )));
    }

    // The default backend must not be served that row.
    let second = run_validate(&harness, &file_path, &[])?;
    assert_success(&second, "tree-sitter validation");
    let second_out = combined_output(&second);
    if !second_out.contains("Cache hits: 0") {
        return Err(TestError::Failure(format!(
            "tree-sitter run was served a row written by re2c; the cache key is \
             missing the parser dimension. Output:\n{second_out}"
        )));
    }

    // And the reverse direction, so a fix that keys only one way still fails.
    let third = run_validate(&harness, &file_path, &["--parser", "re2c"])?;
    assert_success(&third, "warm re2c validation");
    let third_out = combined_output(&third);
    if !third_out.contains("Cache hits: 1") {
        return Err(TestError::Failure(format!(
            "re2c should have hit its own row from the first run, got:\n{third_out}"
        )));
    }
    Ok(())
}

/// `cache clear --dry-run` writes nothing. Over a cache directory with no
/// database it creates none (no file, no migration) and says there is
/// nothing to clear; it used to create and migrate a database to count it.
/// Guards: Clear preview preserves an actually empty cache directory.
/// Kind: journey
/// Not a type: ContentHash binds verdicts to actual read bytes and CacheIdentity binds rules parser
///   and alignment coverage. VerdictReader and ValidationCache already provide pure/double seams
///   for decision matrices. These retained journeys qualify actual CLI-to-storage wiring. The real
///   child must report zero selected entries without creating a database lock or migration file.
/// State: [chatter-cache-tests-state]
/// Concurrency: [chatter-cache-tests-isolation]
#[test]
fn cache_clear_dry_run_creates_no_database() -> Result<(), TestError> {
    let cache_dir = tempdir()?;
    let harness = CliHarness::new()?;
    let output = harness
        .chatter_cmd()
        .env("TALKBANK_CHAT_CACHE_DIR", cache_dir.path())
        .args(["cache", "clear", "--all"])
        .output()?;
    assert_success(&output, "cache clear --all --dry-run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Would clear 0 cache entries"), "{stdout}");
    let created: Vec<_> = fs::read_dir(cache_dir.path())?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect::<Result<_, _>>()?;
    assert!(created.is_empty(), "a dry run created {created:?}");
    Ok(())
}
