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

//! Native concurrent contracts for cache, parser, and validation pipeline.
//!
//! These tests verify that:
//! - `CachePool` (Send + Sync) handles concurrent access without corruption
//! - `TreeSitterParser` (!Send + !Sync) works correctly one-per-thread
//! - `validate_directory_streaming` processes files in parallel and handles
//!   cancellation
//!
//! Repeated scale/smoke probes are removed. Retained contracts observe actual
//! cache values, parser findings and complete pipeline/cancellation accounting.

use std::io::Write as _;
use std::path::Path;
use std::sync::Arc;
use std::thread;

use talkbank_parser::TreeSitterParser;
use talkbank_transform::{
    CachePool, ParserKind, RoundtripCheck, RunEnding, ValidationConfig, ValidationEvent,
    validate_directory_streaming,
};

/// Minimal valid CHAT file content for testing.
const VALID_CHAT: &str = "\
@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child
@ID:\teng|corpus|CHI|||||Target_Child|||
*CHI:\thello world .
%mor:\tn|hello n|world .
@End
";

/// A second valid CHAT variant (different utterance content).
const VALID_CHAT_B: &str = "\
@UTF8
@Begin
@Languages:\teng
@Participants:\tMOT Mother
@ID:\teng|corpus|MOT|||||Mother|||
*MOT:\tgoodbye world .
%mor:\tn|goodbye n|world .
@End
";

/// Invalid CHAT content (missing required headers).
const INVALID_CHAT: &str = "\
@UTF8
@Begin
*CHI:\thello .
@End
";

/// Create a temp .cha file with the given content, returning its path.
fn write_temp_cha(dir: &Path, name: &str, content: &str) -> std::path::PathBuf {
    let path = dir.join(name);
    let mut f = std::fs::File::create(&path).expect("create temp file");
    f.write_all(content.as_bytes())
        .expect("write temp file content");
    path
}

/// Four workers, the pool size the concurrency tests run with. Evaluated at
/// compile time, so a zero here would be a build error, not a test failure.
const FOUR_WORKERS: std::num::NonZeroUsize = std::num::NonZeroUsize::new(4).expect("4 is not zero");

/// Helper to build a `ValidationConfig` with cache disabled and fixed job count.
fn test_config(jobs: std::num::NonZeroUsize) -> ValidationConfig {
    ValidationConfig {
        jobs: Some(jobs),
        alignment: talkbank_model::validation::AlignmentValidation::Structure,
        roundtrip: RoundtripCheck::Skip,
        error_limit: talkbank_transform::ErrorLimit::Unlimited,
        parser_kind: ParserKind::TreeSitter,
        rules: talkbank_model::RuleSelection::new(),
        suppressed: talkbank_transform::SuppressedCodes::default(),
    }
}

// =============================================================================
// Cache concurrency
// =============================================================================

/// One thread writes entries while another reads concurrently. Reads should
/// return either `None` (miss) or the correct value, never garbage.
/// Guards: concurrent cache hits return the exact indexed verdict and misses remain explicit
/// Kind: contract
/// Not a type: CacheIdentity namespaces admitted verdicts, CacheScope is closed, NonZeroUsize
///   excludes zero-worker setup, and ValidationRun/RunEnding retain explicit terminal accounting;
///   native shared-resource behavior remains external. Actual mutex/SQLite access may overlap under
///   OS scheduling and must never return mixed values.
/// State: One in-memory SQLite pool and 100 immutable temporary source files establish native key identity while reads race writes.
/// Concurrency: One writer and reader share the Arc cache, retain independent path vectors and are joined; read hit/miss counts are scheduling-dependent.
#[test]
fn concurrent_cache_read_write() {
    let dir = tempfile::tempdir().expect("create temp dir");
    let cache = Arc::new(
        CachePool::in_memory(talkbank_cache::CacheIdentity::new(
            talkbank_cache::RulesVersion::current(),
            talkbank_model::ParserKind::TreeSitter,
        ))
        .expect("create in-memory cache"),
    );

    // Pre-create all files so the writer can use them.
    let entry_count = 100;
    let paths: Vec<_> = (0..entry_count)
        .map(|i| write_temp_cha(dir.path(), &format!("rw_{i}.cha"), VALID_CHAT))
        .collect();

    let writer_cache = Arc::clone(&cache);
    let writer_paths = paths.clone();
    let writer = thread::spawn(move || {
        for (i, path) in writer_paths.iter().enumerate() {
            let verdict = crate::cache_shim::alternating(i);
            crate::cache_shim::set_validation(
                &writer_cache,
                path,
                talkbank_model::validation::AlignmentValidation::Structure,
                verdict,
            )
            .expect("write should succeed");
        }
    });

    let reader_cache = Arc::clone(&cache);
    let reader_paths = paths;
    let reader = thread::spawn(move || {
        let mut none_count = 0usize;
        let mut some_count = 0usize;
        // Read all entries multiple times; every non-None result must be
        // the correct boolean for that index.
        for _round in 0..3 {
            for (i, path) in reader_paths.iter().enumerate() {
                match crate::cache_shim::get_validation(
                    &reader_cache,
                    path,
                    talkbank_model::validation::AlignmentValidation::Structure,
                )
                .expect("cache lookup")
                {
                    None => none_count += 1,
                    Some(val) => {
                        let expected = crate::cache_shim::alternating(i);
                        assert_eq!(
                            val, expected,
                            "Read garbage: index {i} expected {expected:?}, got {val:?}"
                        );
                        some_count += 1;
                    }
                }
            }
        }
        (none_count, some_count)
    });

    writer.join().expect("writer should not panic");
    let (none_count, some_count) = reader.join().expect("reader should not panic");

    // We cannot assert exact counts because of scheduling, but we can
    // assert that the total is correct.
    assert_eq!(
        none_count + some_count,
        entry_count * 3,
        "Total read attempts should equal entry_count * rounds"
    );
}

/// One thread writes entries while another calls `clear_all` mid-way.
/// Neither thread should panic or leave the cache in a corrupted state.
/// Guards: clear and writes all succeed concurrently and leave a bounded usable cache
/// Kind: contract
/// Not a type: CacheIdentity namespaces admitted verdicts, CacheScope is closed, NonZeroUsize
///   excludes zero-worker setup, and ValidationRun/RunEnding retain explicit terminal accounting;
///   native shared-resource behavior remains external. Real shared SQLite/mutex behavior and clear
///   timing cannot be modeled away by a sequential policy double.
/// State: One in-memory SQLite pool and 200 owned source files establish real cache writes and actual clear effects.
/// Concurrency: Writer and clearer share only the Arc cache; both threads are joined before statistics are observed.
#[test]
fn concurrent_cache_clear_during_write() {
    let dir = tempfile::tempdir().expect("create temp dir");
    let cache = Arc::new(
        CachePool::in_memory(talkbank_cache::CacheIdentity::new(
            talkbank_cache::RulesVersion::current(),
            talkbank_model::ParserKind::TreeSitter,
        ))
        .expect("create in-memory cache"),
    );

    let writer_cache = Arc::clone(&cache);
    let dir_path = dir.path().to_path_buf();
    let writer = thread::spawn(move || {
        for i in 0..200 {
            let path = write_temp_cha(&dir_path, &format!("cw_{i}.cha"), VALID_CHAT);
            crate::cache_shim::set_validation(
                &writer_cache,
                &path,
                talkbank_model::validation::AlignmentValidation::Structure,
                talkbank_transform::CacheOutcome::Valid,
            )
            .expect("write racing with clear must remain usable");
        }
    });

    let clearer_cache = Arc::clone(&cache);
    let clearer = thread::spawn(move || {
        for _ in 0..10 {
            clearer_cache
                .clear(&talkbank_transform::CacheScope::All)
                .expect("clear_all should not fail");
            // Yield to let the writer make progress between clears.
            thread::yield_now();
        }
    });

    writer.join().expect("writer should not panic");
    clearer.join().expect("clearer should not panic");

    // The cache should still be usable after concurrent clear + write.
    let stats = cache
        .stats()
        .expect("stats should work after concurrent ops");
    // Stats.total_entries can be anything (depending on timing), but must
    // not be negative or cause an error.
    assert!(
        stats.total_entries <= 200,
        "Entry count should be bounded (got {})",
        stats.total_entries,
    );
}

/// Multiple threads write entries, then check stats. The total should be
/// consistent (equal to all surviving writes).
/// Guards: joined concurrent writes produce the exact total count
/// Kind: contract
/// Not a type: CacheIdentity namespaces admitted verdicts, CacheScope is closed, NonZeroUsize
///   excludes zero-worker setup, and ValidationRun/RunEnding retain explicit terminal accounting;
///   native shared-resource behavior remains external. The native database adapter must account for
///   every completed write across workers.
/// State: One in-memory SQLite pool and 100 owned source files establish the actual database entry total.
/// Concurrency: Four joined writer threads use disjoint source filenames and share only the cache owner.
#[test]
fn concurrent_cache_stats_consistency() {
    let dir = tempfile::tempdir().expect("create temp dir");
    let cache = Arc::new(
        CachePool::in_memory(talkbank_cache::CacheIdentity::new(
            talkbank_cache::RulesVersion::current(),
            talkbank_model::ParserKind::TreeSitter,
        ))
        .expect("create in-memory cache"),
    );

    let threads_count = 4u32;
    let entries_per_thread = 25u32;

    let handles: Vec<_> = (0..threads_count)
        .map(|tid| {
            let cache = Arc::clone(&cache);
            let dir_path = dir.path().to_path_buf();
            thread::spawn(move || {
                for i in 0..entries_per_thread {
                    let name = format!("stat_t{tid}_f{i}.cha");
                    let path = write_temp_cha(&dir_path, &name, VALID_CHAT);
                    crate::cache_shim::set_validation(
                        &cache,
                        &path,
                        talkbank_model::validation::AlignmentValidation::Structure,
                        talkbank_transform::CacheOutcome::Valid,
                    )
                    .expect("set_validation should succeed");
                }
            })
        })
        .collect();

    for h in handles {
        h.join().expect("thread should not panic");
    }

    let stats = cache.stats().expect("stats should succeed");
    let expected = (threads_count * entries_per_thread) as usize;
    assert_eq!(
        stats.total_entries, expected,
        "Total entries should equal sum of all thread writes"
    );
}

/// 4 threads each writing to non-overlapping path prefixes. All entries
/// should be independently readable after all threads complete.
/// Guards: same basenames in independent directories retain independent verdicts
/// Kind: contract
/// Not a type: CacheIdentity namespaces admitted verdicts, CacheScope is closed, NonZeroUsize
///   excludes zero-worker setup, and ValidationRun/RunEnding retain explicit terminal accounting;
///   native shared-resource behavior remains external. Actual cache path identity and shared native
///   writes must not conflate keys.
/// State: One in-memory SQLite pool and 80 source files under four owned subdirectories establish real path-key independence.
/// Concurrency: Four joined writers use disjoint directories with matching basenames; all values are checked after joining.
#[test]
fn concurrent_cache_different_paths() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir().expect("create temp dir");
    let cache = Arc::new(
        CachePool::in_memory(talkbank_cache::CacheIdentity::new(
            talkbank_cache::RulesVersion::current(),
            talkbank_model::ParserKind::TreeSitter,
        ))
        .expect("create in-memory cache"),
    );

    let threads_count = 4u32;
    let entries_per_thread = 20u32;

    // Create subdirectories for each thread (non-overlapping prefixes).
    let subdirs: Vec<_> = (0..threads_count)
        .map(|tid| {
            let subdir = dir.path().join(format!("corpus_{tid}"));
            std::fs::create_dir_all(&subdir).expect("create subdir");
            subdir
        })
        .collect();

    let handles: Vec<_> = (0..threads_count)
        .map(|tid| {
            let cache = Arc::clone(&cache);
            let subdir = subdirs[tid as usize].clone();
            thread::spawn(move || {
                for i in 0..entries_per_thread {
                    // A mix: every third file invalid.
                    let verdict = every_third_invalid(i);
                    let path = write_temp_cha(&subdir, &format!("f{i}.cha"), VALID_CHAT);
                    crate::cache_shim::set_validation(
                        &cache,
                        &path,
                        talkbank_model::validation::AlignmentValidation::Structure,
                        verdict,
                    )
                    .expect("set_validation should succeed");
                }
            })
        })
        .collect();

    for h in handles {
        h.join().expect("thread should not panic");
    }

    // Verify all entries from all threads.
    for tid in 0..threads_count {
        for i in 0..entries_per_thread {
            let expected = every_third_invalid(i);
            let path = subdirs[tid as usize].join(format!("f{i}.cha"));
            let result = crate::cache_shim::get_validation(
                &cache,
                &path,
                talkbank_model::validation::AlignmentValidation::Structure,
            )?;
            assert_eq!(
                result,
                Some(expected),
                "Thread {tid}, file {i}: expected {expected:?}"
            );
        }
    }
    Ok(())
}

// =============================================================================
// Parser thread-per-file (4 tests)
// =============================================================================

/// One thread parses invalid CHAT (should get errors), another parses valid
/// CHAT concurrently. The invalid thread's errors must not leak into the
/// valid thread's results.
/// Guards: concurrent invalid findings cannot leak into reused alternating valid-source parser
///   observations
/// Kind: contract
/// Not a type: CacheIdentity namespaces admitted verdicts, CacheScope is closed, NonZeroUsize
///   excludes zero-worker setup, and ValidationRun/RunEnding retain explicit terminal accounting;
///   native shared-resource behavior remains external. Native parser instances and semantic
///   findings must remain independent across real workers.
/// State: Two real native parsers process static valid/invalid source bytes; completed immutable model reviews retain actual semantic findings. No filesystem or process effect.
/// Concurrency: Two scoped workers create their own non-Send parsers, synchronize at a barrier and are joined; the valid parser alternates two source identities.
#[test]
fn parser_error_isolation() {
    use talkbank_model::model::TranscriptName;

    let start = std::sync::Barrier::new(2);
    let policy = talkbank_model::RuleSelection::new();
    thread::scope(|scope| {
        let valid = scope.spawn(|| {
            let parser = TreeSitterParser::new().expect("parser init");
            start.wait();
            for input in [VALID_CHAT, VALID_CHAT_B].into_iter().cycle().take(20) {
                let product = parser.parse_chat_file(input);
                let talkbank_parser::ParseProduct::Built { file, diagnostics } = product else {
                    panic!("valid source must build");
                };
                assert!(diagnostics.is_empty(), "{diagnostics:?}");
                let reviewed = file
                    .review_with_policy(policy, TranscriptName::Anonymous)
                    .expect("completed native review");
                assert!(
                    reviewed.diagnostics().is_empty(),
                    "{:?}",
                    reviewed.diagnostics()
                );
                let speaker = reviewed
                    .document()
                    .utterances()
                    .next()
                    .unwrap()
                    .main
                    .speaker
                    .as_str();
                assert_eq!(speaker, if input == VALID_CHAT { "CHI" } else { "MOT" });
            }
        });
        let invalid = scope.spawn(|| {
            let parser = TreeSitterParser::new().expect("parser init");
            start.wait();
            for _ in 0..20 {
                match parser.parse_chat_file(INVALID_CHAT) {
                    talkbank_parser::ParseProduct::Built { file, diagnostics } => {
                        let reviewed = file
                            .review_with_policy(policy, TranscriptName::Anonymous)
                            .expect("completed input-invalid review");
                        assert!(
                            !diagnostics.is_empty() || !reviewed.diagnostics().is_empty(),
                            "invalid source must retain findings"
                        );
                    }
                    talkbank_parser::ParseProduct::Unbuildable { diagnostics } => {
                        assert!(!diagnostics.is_empty())
                    }
                }
            }
        });
        valid.join().expect("valid worker");
        invalid.join().expect("invalid worker");
    });
}

// =============================================================================
// Pipeline concurrency
// =============================================================================

/// Use `validate_directory_streaming` with a temp dir of 10 .cha files.
/// Verify all files are processed and a `Complete` event arrives.
/// Guards: parallel directory stream accounts for every discovered file and ends Complete
/// Kind: journey
/// Not a type: CacheIdentity namespaces admitted verdicts, CacheScope is closed, NonZeroUsize
///   excludes zero-worker setup, and ValidationRun/RunEnding retain explicit terminal accounting;
///   native shared-resource behavior remains external. Real discovery worker scheduling and event
///   delivery remain asynchronous effects.
/// State: An owned temporary directory with ten real CHAT files drives native discovery and uncached worker execution.
/// Concurrency: Four configured workers feed one owned event stream, which is drained through the complete terminal observation.
#[test]
fn pipeline_parallel_validate() {
    let dir = tempfile::tempdir().expect("create temp dir");
    let file_count = 10;
    for i in 0..file_count {
        write_temp_cha(dir.path(), &format!("file_{i}.cha"), VALID_CHAT);
    }

    let config = test_config(FOUR_WORKERS);
    let (events, _cancel) = validate_directory_streaming(
        dir.path(),
        &talkbank_transform::ValidationRun::uncached(config),
    );

    let mut started = false;
    let mut file_complete_count = 0usize;
    let mut finished = false;

    for event in events {
        match event {
            ValidationEvent::Discovering => {}
            ValidationEvent::Started { total_files } => {
                assert_eq!(total_files, file_count, "Should discover all files");
                started = true;
            }
            ValidationEvent::FileComplete(_) => {
                file_complete_count += 1;
            }
            ValidationEvent::Finished(RunEnding::Complete(stats)) => {
                let stats = stats.snapshot();
                finished = true;
                assert_eq!(
                    stats.total_files().get(),
                    file_count,
                    "Final stats should reflect all files"
                );
            }
            // A healthy parallel run must cover every file it discovered and
            // must not die. Every other terminal is named explicitly rather
            // than swallowed by a wildcard, so a regression that starts
            // losing files under concurrency fails HERE instead of passing as
            // "well, it terminated".
            ValidationEvent::Finished(RunEnding::Stopped { stats, reason, .. }) => {
                let unprocessed = stats.missing_files();
                panic!("nobody stopped this run, yet {unprocessed} files were left ({reason:?})");
            }
            ValidationEvent::Finished(RunEnding::Incomplete { stats, .. }) => {
                let lost_files = stats.missing_files();
                let stats = stats.snapshot();
                panic!(
                    "parallel run lost {lost_files} of {} files",
                    stats.total_files().get()
                );
            }
            ValidationEvent::Finished(RunEnding::Aborted(reason)) => {
                panic!("parallel run aborted: {reason:?}");
            }
            ValidationEvent::Finished(RunEnding::NothingFound) => {
                panic!("the run found none of the {file_count} files");
            }
        }
    }

    assert!(started, "Should have received Started event");
    assert!(finished, "Should have received Complete event");
    assert_eq!(
        file_complete_count, file_count,
        "Should receive FileComplete for every file"
    );
}

/// Start validation of 10 files and cancel after 3 have completed. The run
/// ends `Stopped` with the caller's reason when files were left, or
/// `Complete` when the one worker had already reached the end: either way
/// it ends, and never as a `Complete` that left files unvalidated.
/// Guards: requested cancellation ends Stopped or fully accounted Complete without lost files
/// Kind: journey
/// Not a type: CacheIdentity namespaces admitted verdicts, CacheScope is closed, NonZeroUsize
///   excludes zero-worker setup, and ValidationRun/RunEnding retain explicit terminal accounting;
///   native shared-resource behavior remains external. The external cancellation/completion race
///   remains legal after typed terminal accounting.
/// State: An owned temporary directory with ten CHAT files and an uncached native run establish actual cancellation effects.
/// Concurrency: One worker and the event consumer race cancellation after three completions; the stream drains to Stopped or fully accounted Complete.
#[test]
fn pipeline_cancel_midway() {
    let dir = tempfile::tempdir().expect("create temp dir");
    let file_count = 10;
    for i in 0..file_count {
        write_temp_cha(dir.path(), &format!("cancel_{i}.cha"), VALID_CHAT);
    }

    // Use 1 job to make cancellation timing more predictable.
    let config = test_config(std::num::NonZeroUsize::MIN);
    let (events, canceller) = validate_directory_streaming(
        dir.path(),
        &talkbank_transform::ValidationRun::uncached(config),
    );

    let mut file_complete_count = 0usize;
    let mut terminal = None;

    for event in events {
        match event {
            ValidationEvent::FileComplete(_) => {
                file_complete_count += 1;
                if file_complete_count == 3 {
                    canceller.cancel();
                }
            }
            ValidationEvent::Discovering | ValidationEvent::Started { .. } => {}
            ValidationEvent::Finished(ending) => terminal = Some(ending),
        }
    }

    match terminal.expect("the run must end with an ending") {
        RunEnding::Stopped { stats, reason } => {
            let unprocessed = stats.missing_files();
            let stats = stats.snapshot();
            assert_eq!(reason, talkbank_transform::CancelReason::Requested);
            assert_eq!(stats.files_accounted_for() + unprocessed.get(), file_count);
        }
        RunEnding::Complete(stats) => {
            let stats = stats.snapshot();
            assert_eq!(stats.files_accounted_for(), file_count);
        }
        other
        @ (RunEnding::NothingFound | RunEnding::Incomplete { .. } | RunEnding::Aborted(_)) => {
            panic!("a cancelled run must be Stopped or Complete, got {other:?}")
        }
    }
}

/// `validate_directory_streaming` on an empty directory. Should get
/// `Started { 0 }` then `NothingFound` immediately.
/// Guards: real empty discovery emits zero start and NothingFound without file events
/// Kind: contract
/// Not a type: CacheIdentity namespaces admitted verdicts, CacheScope is closed, NonZeroUsize
///   excludes zero-worker setup, and ValidationRun/RunEnding retain explicit terminal accounting;
///   native shared-resource behavior remains external. Filesystem absence and the async event
///   stream are native adapter behavior.
/// State: One real empty temporary directory establishes discovery absence for an uncached native run.
/// Concurrency: The local event stream is drained to NothingFound; no shared files or database are mutated.
#[test]
fn pipeline_empty_directory() {
    let dir = tempfile::tempdir().expect("create temp dir");
    let config = test_config(FOUR_WORKERS);
    let (events, _cancel) = validate_directory_streaming(
        dir.path(),
        &talkbank_transform::ValidationRun::uncached(config),
    );

    let mut started_total = None;
    let mut finished = false;

    for event in events {
        match event {
            ValidationEvent::Discovering => {}
            ValidationEvent::Started { total_files } => {
                started_total = Some(total_files);
            }
            ValidationEvent::Finished(ending) => {
                finished = true;
                assert_eq!(ending, RunEnding::NothingFound, "Empty dir finds nothing");
            }
            _ => {
                panic!("Unexpected event for empty directory: {event:?}");
            }
        }
    }

    assert_eq!(
        started_total,
        Some(0),
        "Should receive Started with 0 files"
    );
    assert!(finished, "Should receive Finished event");
}

/// Test data: every third file invalid, the rest valid.
fn every_third_invalid(index: u32) -> talkbank_transform::CacheOutcome {
    match index % 3 {
        0 => talkbank_transform::CacheOutcome::Invalid,
        _ => talkbank_transform::CacheOutcome::Valid,
    }
}
