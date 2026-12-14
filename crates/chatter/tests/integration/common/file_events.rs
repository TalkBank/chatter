//! The operating system's file-event pipeline, as a resource tests share.
//!
//! # Why tests must coordinate on it
//!
//! A file watch learns about a save only when the operating system delivers
//! the event. Measured on 2026-12-08 on a loaded macOS host: while
//! `force_refresh_scale_tests` wrote and then removed 6,000 files in this same
//! test process, the two watch journeys received the events of an editor save
//! about 39 seconds after the save, instead of about one second, and timed
//! out. Nothing was lost and `chatter watch` behaved correctly; the events
//! were late.
//!
//! The working model, which that measurement supports but which was not
//! itself observed: FSEvents feeds every stream on a volume from one system
//! daemon, in order, so one directory's events queue behind every other
//! directory's.
//!
//! So two kinds of test conflict:
//!
//! - a test that WAITS for prompt delivery of file events (a watch journey)
//!   holds [`PromptFileEvents`]; any number may hold it together;
//! - a test that FLOODS the pipeline (writes and removes a file population in
//!   the thousands) owns a [`FloodedPopulation`], which holds the pipeline
//!   exclusively from before its first file is written until the pipeline
//!   has delivered past its last removal.
//!
//! Removing the files is not the end of a flood: their events are still
//! queued, and a watch started then waits behind them. So before the hold is
//! released, a drain watches a fresh directory, writes one sentinel file into
//! it, and waits for that file's event. Strictly, the sentinel shows only that
//! the drain's own stream has caught up; under the working model the other
//! streams on the volume have too. Where events are not queued volume-wide
//! (inotify on Linux, ReadDirectoryChangesW on Windows) the sentinel arrives
//! at once, and the only cost is that the flood and the watches run one at a
//! time.
//!
//! # What the types do and do not enforce
//!
//! The journey helper in `watch_tests` starts a watch only from a
//! [`PromptFileEvents`], and the bulk population exists only inside a
//! [`FloodedPopulation`]. Neither route is closed: another test can spawn
//! `chatter watch` through `CliHarness::streaming_command` without the hold,
//! or flood the pipeline with a loop of its own writes. Both must go through
//! these types instead; only review enforces that.
//!
//! The lock is a static of the test binary, so the exclusion holds within one
//! test process only. Under a one-process-per-test runner (nextest), or with
//! two `cargo test` runs at once, it excludes nothing.
//!
//! A thread that holds a [`PromptFileEvents`] and then writes a
//! [`FloodedPopulation`] deadlocks on itself; nothing does that.

use std::path::Path;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::time::{Duration, Instant};

use notify::{RecursiveMode, Watcher};

use talkbank_parser_tests::test_error::TestError;
use tempfile::{TempDir, tempdir};

/// The one pipeline per test process. It guards no data: the lock is the
/// resource. A holder that panicked leaves nothing inconsistent behind, so a
/// poisoned lock is taken as it is.
static PIPELINE: RwLock<()> = RwLock::new(());

/// A shared hold on prompt file-event delivery, for a test that waits on it.
pub struct PromptFileEvents {
    _guard: RwLockReadGuard<'static, ()>,
}

impl PromptFileEvents {
    /// Wait until no flood is in progress, then hold delivery shared.
    pub fn acquire() -> Self {
        Self {
            _guard: PIPELINE.read().unwrap_or_else(PoisonError::into_inner),
        }
    }
}

/// A directory of generated files large enough to back up the file-event
/// pipeline, held exclusively for the whole life of the files.
///
/// End it with [`FloodedPopulation::finish`], which reports a drain that did
/// not complete. Dropping it instead (a panicking test) still removes the
/// files and drains before releasing: Rust drops fields in declaration order,
/// so `dir` removes every file, then `drain` waits, and only then does
/// `_hold` release the pipeline.
pub struct FloodedPopulation {
    dir: TempDir,
    drain: PipelineDrain,
    _hold: RwLockWriteGuard<'static, ()>,
}

impl FloodedPopulation {
    /// Take the pipeline exclusively, then write `count` files into a fresh
    /// temporary directory, each named by `name` and holding `content`.
    pub fn write(
        count: usize,
        name: impl Fn(usize) -> String,
        content: &str,
    ) -> Result<Self, TestError> {
        let hold = PIPELINE.write().unwrap_or_else(PoisonError::into_inner);
        let dir = tempdir()?;
        for index in 0..count {
            std::fs::write(dir.path().join(name(index)), content)?;
        }
        Ok(Self {
            dir,
            drain: PipelineDrain,
            _hold: hold,
        })
    }

    /// The directory holding the population.
    pub fn path(&self) -> &Path {
        self.dir.path()
    }

    /// Remove every file, wait until the pipeline has delivered past the
    /// removals, then release it. A removal or drain that fails is the
    /// caller's error, so a test cannot pass while the drain silently ran
    /// out its bound.
    pub fn finish(self) -> Result<(), TestError> {
        let Self { dir, drain, _hold } = self;
        dir.close()?;
        drain.complete().map_err(TestError::Failure)
        // `_hold` is released here, after the drain.
    }
}

/// How long a drain waits for its sentinel before giving up. Measured on
/// 2026-12-08, the backlog of a 6,000-file population took about 39 s to
/// deliver on a loaded macOS host.
const DRAIN_BOUND: Duration = Duration::from_secs(180);

/// A pending drain of the file-event pipeline (see the module documentation).
/// [`PipelineDrain::complete`] runs it and reports the outcome; dropping it
/// unrun, as on a panic, runs it and can only log a failure.
struct PipelineDrain;

impl PipelineDrain {
    fn complete(self) -> Result<(), String> {
        let outcome = drain();
        // The drain has run; skip the fallback in `Drop`. The type is zero
        // sized, so forgetting it leaks nothing.
        std::mem::forget(self);
        outcome
    }
}

impl Drop for PipelineDrain {
    fn drop(&mut self) {
        // Reached only when the population was not finished, typically while
        // a test unwinds. A drop cannot return an error and must not panic,
        // so a failure is logged and the hold released; a watch journey that
        // then times out names its step.
        if let Err(reason) = drain() {
            eprintln!("file-event pipeline drain incomplete: {reason}");
        }
    }
}

/// Watch a fresh directory, write one sentinel file, and wait for its event.
fn drain() -> Result<(), String> {
    const SENTINEL: &str = "pipeline-drained";
    let directory = tempdir().map_err(|error| format!("sentinel directory: {error}"))?;
    // The OS may report the resolved path (/private/var/...), which the
    // temporary path need not be, so containment is tested against the
    // canonical directory.
    let watched = directory
        .path()
        .canonicalize()
        .map_err(|error| format!("sentinel directory: {error}"))?;
    let (sender, events) = channel();
    let mut watcher = notify::recommended_watcher(move |event| {
        let _ = sender.send(event);
    })
    .map_err(|error| format!("watcher: {error}"))?;
    watcher
        .watch(directory.path(), RecursiveMode::NonRecursive)
        .map_err(|error| format!("watch: {error}"))?;
    let write_sentinel = || std::fs::write(directory.path().join(SENTINEL), b"");
    write_sentinel().map_err(|error| format!("sentinel: {error}"))?;
    // The OS may name the sentinel file, the directory, or either with the
    // resolved `/private` prefix or without it, so all of those forms count.
    // The directory is fresh and watched non-recursively: the sentinel is the
    // only thing that can have changed there.
    let names_sentinel = |path: &Path| {
        path.file_name() == Some(SENTINEL.as_ref())
            || path.starts_with(&watched)
            || path.starts_with(directory.path())
    };
    let deadline = Instant::now() + DRAIN_BOUND;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        // A short wait lets a coalesced or lost event be written again rather
        // than spending the whole bound on one notification that never comes.
        let wait = remaining.min(Duration::from_secs(5));
        match events.recv_timeout(wait) {
            Ok(Ok(event)) if event.paths.iter().any(|path| names_sentinel(path)) => {
                return Ok(());
            }
            Ok(Ok(_)) => {}
            Ok(Err(error)) => return Err(format!("watch event: {error}")),
            Err(RecvTimeoutError::Timeout) => {
                if remaining <= wait {
                    return Err(format!("no sentinel event within {DRAIN_BOUND:?}"));
                }
                write_sentinel().map_err(|error| format!("sentinel: {error}"))?;
            }
            Err(RecvTimeoutError::Disconnected) => {
                return Err("the sentinel watcher closed".to_string());
            }
        }
    }
}
