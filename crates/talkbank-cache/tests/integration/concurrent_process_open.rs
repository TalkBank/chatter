//! Cross-PROCESS concurrency safety of cache initialization.
//!
//! The sibling `concurrent_open` test races many threads inside one process.
//! This test races many PROCESSES, which is the deployment reality: multiple
//! `chatter` invocations (or, under a process-per-test runner, multiple test
//! binaries) can open the same cache directory simultaneously. sqlx's SQLite
//! migrator has no cross-connection lock (`Migrate::lock` is a no-op for
//! SQLite), so without our own serialization, openers racing a FRESH database
//! both apply migration version 1 and the loser dies with `UNIQUE constraint
//! failed: _sqlx_migrations.version` (or with a first-connection WAL setup
//! collision). The parent test asserts BOTH properties: every opener
//! succeeds, and every opener finishes within a hard deadline (an
//! initialization that wedges fails the test instead of hanging the suite).
//!
//! Mechanism: the parent re-executes its own test binary (libtest harness
//! interface) to run the `#[ignore]`d child entry point below in N separate
//! processes, synchronizes their start on a "go" file so they hit the
//! fresh-database initialization window together, and collects results.

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Env var carrying the cache directory the child must open.
const CHILD_CACHE_DIR_ENV: &str = "TALKBANK_CACHE_RACE_CHILD_CACHE_DIR";
/// Env var carrying the probe .cha file the child must set/get.
const CHILD_PROBE_ENV: &str = "TALKBANK_CACHE_RACE_CHILD_PROBE";
/// Env var carrying the path of the start-synchronization ("go") file.
const CHILD_RECEIPT_ENV: &str = "TALKBANK_CACHE_RACE_CHILD_RECEIPT";
const CHILD_GO_FILE_ENV: &str = "TALKBANK_CACHE_RACE_CHILD_GO_FILE";

/// How long a child waits for the go file before giving up.
const CHILD_GO_DEADLINE: Duration = Duration::from_secs(20);
/// How long the parent waits for all children in one round before declaring
/// a wedge. Generous: a healthy round completes in well under a second.
const ROUND_DEADLINE: Duration = Duration::from_secs(60);

// Test concurrency talkbank-cache-concurrent-process-open-isolation: eight process owners are
// released together per round. Drop kills and reaps unfinished children after spawn wait or
// assertion failure. All four rounds use fresh directories and every successful child receipt is
// checked.

// Test state talkbank-cache-concurrent-process-open-state: each round owns a temporary cache probe
// release file and eight distinct receipts. Each child receives only invocation-local environment
// paths. Native SQLite OS processes files and bounded Instant deadlines are required for the
// migration contention claim.

/// Child-process entry point. Not a standalone test: it is spawned by
/// `concurrent_process_opens_on_fresh_cache_dir_all_succeed` with the env
/// vars above. Missing harness settings are refused.
/// Guards: The selected child performs cache open write and read before publishing completion
/// Kind: contract
/// Not a type: `ChildInvocation` admits every required parent-supplied path before execution.
///   `RunningChild` owns cleanup on every failure path and consumes a completed process only after
///   its unique on-disk write/read receipt is observed. Missing libtest selection cannot fabricate
///   that receipt. Actual child-only environment paths go-file release native migration and
///   completed cache read are external observations. The receipt is written only after every real
///   operation succeeds.
/// State: [talkbank-cache-concurrent-process-open-state]
/// Concurrency: [talkbank-cache-concurrent-process-open-isolation]
#[test]
#[ignore = "child-process entry point spawned by concurrent_process_opens_on_fresh_cache_dir_all_succeed"]
fn race_child_open_cache() -> Result<(), Box<dyn std::error::Error>> {
    use talkbank_cache::CachePool;

    let invocation = ChildInvocation::from_environment()?;
    let ChildInvocation {
        cache_dir,
        probe,
        go_file,
        receipt,
    } = invocation;

    // Line up with the sibling processes: spin until the parent releases
    // the herd by creating the go file.
    let go_deadline = Instant::now() + CHILD_GO_DEADLINE;
    while !go_file.exists() {
        assert!(
            Instant::now() < go_deadline,
            "child never saw the go file at {}",
            go_file.display()
        );
        std::thread::sleep(Duration::from_micros(200));
    }

    // The race under test: open (create + migrate) the shared fresh cache.
    let cache = CachePool::with_directory(
        cache_dir,
        talkbank_cache::CacheIdentity::new(
            talkbank_cache::RulesVersion::current(),
            talkbank_model::ParserKind::TreeSitter,
        ),
    )
    .map_err(|error| format!("concurrent cache open must succeed: {error:?}"))?;

    // Exercise a write + read so the pool is actually usable, not merely
    // constructed.
    crate::shim::set_validation(
        &cache,
        probe.as_path(),
        talkbank_model::validation::AlignmentValidation::Structure,
        talkbank_cache::CacheOutcome::Valid,
    )
    .map_err(|error| format!("cache set must succeed after concurrent open: {error:?}"))?;
    match crate::shim::get_validation(
        &cache,
        probe.as_path(),
        talkbank_model::validation::AlignmentValidation::Structure,
    )? {
        Some(talkbank_cache::CacheOutcome::Valid) => {}
        other => return Err(format!("cache get returned {other:?} after concurrent open").into()),
    }
    std::fs::write(receipt, b"opened-and-probed\n")
        .map_err(|error| format!("publish completed child receipt: {error:?}"))?;
    Ok(())
}

/// Harness-only admission. Missing settings refuse instead of reporting an unexecuted success.
struct ChildInvocation {
    cache_dir: PathBuf,
    probe: PathBuf,
    go_file: PathBuf,
    receipt: PathBuf,
}
impl ChildInvocation {
    fn from_environment() -> Result<Self, Box<dyn std::error::Error>> {
        fn required(name: &str) -> Result<PathBuf, String> {
            std::env::var_os(name)
                .map(PathBuf::from)
                .ok_or_else(|| format!("child harness must provide {name}"))
        }
        Ok(Self {
            cache_dir: required(CHILD_CACHE_DIR_ENV)?,
            probe: required(CHILD_PROBE_ENV)?,
            go_file: required(CHILD_GO_FILE_ENV)?,
            receipt: required(CHILD_RECEIPT_ENV)?,
        })
    }
}

/// An owned running child is always killed and reaped on early failure.
struct RunningChild {
    process: Child,
    receipt: PathBuf,
}
impl Drop for RunningChild {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}
impl RunningChild {
    fn verify_completed(self) -> Result<(), Box<dyn std::error::Error>> {
        assert_eq!(
            std::fs::read(&self.receipt)
                .map_err(|error| format!("actual child completion receipt: {error:?}"))?,
            b"opened-and-probed\n"
        );
        Ok(())
    }
}

/// Spawn one child process running [`race_child_open_cache`] against the
/// given cache dir / probe / go file.
fn spawn_child(
    exe: &std::path::Path,
    cache_dir: &std::path::Path,
    probe: &std::path::Path,
    go_file: &std::path::Path,
    receipt: PathBuf,
) -> std::io::Result<RunningChild> {
    let process = Command::new(exe)
        // Standard libtest harness interface: run exactly the ignored
        // child entry point, nothing else.
        .args([
            "--exact",
            "concurrent_process_open::race_child_open_cache",
            "--ignored",
            "--nocapture",
        ])
        .env(CHILD_CACHE_DIR_ENV, cache_dir)
        .env(CHILD_PROBE_ENV, probe)
        .env(CHILD_GO_FILE_ENV, go_file)
        .env(CHILD_RECEIPT_ENV, &receipt)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    Ok(RunningChild { process, receipt })
}

/// Guards: Every actual selected child opens and probes a fresh shared SQLite database
/// Kind: journey
/// Not a type: `ChildInvocation` admits every required parent-supplied path before execution.
///   `RunningChild` owns cleanup on every failure path and consumes a completed process only after
///   its unique on-disk write/read receipt is observed. Missing libtest selection cannot fabricate
///   that receipt. Four independent rounds of eight OS processes require real cross-process
///   migration-lock behavior bounded completion and unique successful child receipts. Exit zero
///   without executing the selected test is insufficient.
/// State: [talkbank-cache-concurrent-process-open-state]
/// Concurrency: [talkbank-cache-concurrent-process-open-isolation]
#[test]
fn concurrent_process_opens_on_fresh_cache_dir_all_succeed()
-> Result<(), Box<dyn std::error::Error>> {
    /// Processes racing one fresh cache directory per round.
    const PROCESSES: usize = 8;
    /// Rounds, each against a brand-new cache directory (the race only
    /// exists on FIRST initialization, so every round needs a fresh dir).
    const ROUNDS: usize = 4;

    let exe = std::env::current_exe().map_err(|error| format!("test binary path: {error:?}"))?;

    for round in 0..ROUNDS {
        let dir = tempfile::TempDir::new().map_err(|error| format!("temp dir: {error:?}"))?;
        let cache_dir = dir.path().join("cache");
        let go_file = dir.path().join("go");

        // The cache keys on a content fingerprint of the file, so the probe
        // must exist on disk for `set`/`get` to hash it.
        let probe = dir.path().join("probe.cha");
        std::fs::write(&probe, "@UTF8\n@Begin\n@End\n")
            .map_err(|error| format!("write probe: {error:?}"))?;

        let children: Vec<RunningChild> = (0..PROCESSES)
            .map(|i| {
                spawn_child(
                    &exe,
                    &cache_dir,
                    &probe,
                    &go_file,
                    dir.path().join(format!("receipt-{i}")),
                )
                .map_err(|e| format!("round {round}: spawn child {i}: {e}"))
            })
            .collect::<Result<_, _>>()?;

        // Release the herd only after every child is up, so they all hit
        // the fresh-database initialization window together.
        std::fs::write(&go_file, b"go").map_err(|error| format!("write go file: {error:?}"))?;

        // Bounded wait: a wedge (the 2026-07-22 failure mode) must FAIL the
        // test, never hang the suite.
        let deadline = Instant::now() + ROUND_DEADLINE;
        let mut failures: Vec<String> = Vec::new();
        let mut pending: Vec<(usize, RunningChild)> = children.into_iter().enumerate().collect();
        while !pending.is_empty() {
            if Instant::now() >= deadline {
                for (i, child) in &mut pending {
                    let _ = child.process.kill();
                    failures.push(format!(
                        "round {round}: child {i} still running at deadline (wedged), killed"
                    ));
                }
                // Reap the killed children so no zombies outlive the test.
                for (_, child) in &mut pending {
                    let _ = child.process.wait();
                }
                break;
            }
            let mut still_pending = Vec::new();
            for (i, mut child) in pending {
                match child.process.try_wait() {
                    Ok(Some(status)) => {
                        if status.success() {
                            child.verify_completed()?;
                        } else {
                            use std::io::Read;
                            let mut stdout = String::new();
                            let mut stderr = String::new();
                            child
                                .process
                                .stdout
                                .take()
                                .ok_or("stdout")?
                                .read_to_string(&mut stdout)
                                .map_err(|error| format!("read stdout: {error:?}"))?;
                            child
                                .process
                                .stderr
                                .take()
                                .ok_or("stderr")?
                                .read_to_string(&mut stderr)
                                .map_err(|error| format!("read stderr: {error:?}"))?;
                            failures.push(format!(
                                "round {round}: child {i} failed ({status}): {stdout} {stderr}"
                            ));
                        }
                    }
                    Ok(None) => still_pending.push((i, child)),
                    Err(e) => failures.push(format!("round {round}: waiting on child {i}: {e}")),
                }
            }
            pending = still_pending;
            if !pending.is_empty() {
                std::thread::sleep(Duration::from_millis(5));
            }
        }

        assert!(
            failures.is_empty(),
            "concurrent cross-process opens on a fresh cache dir must all succeed \
             within the deadline, but {} failed:\n{}",
            failures.len(),
            failures.join("\n"),
        );
    }
    Ok(())
}
