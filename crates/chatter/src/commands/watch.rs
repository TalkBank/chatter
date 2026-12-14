//! Watch mode - continuously validate CHAT files as they change.
//!
//! Uses the `notify` crate to monitor file system events and re-validate
//! files when they are modified.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use crossbeam_channel::{Sender, select, unbounded};
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use talkbank_transform::paths::{is_chat_transcript_path, walk_transcripts};
use thiserror::Error;

use crate::commands::CacheRefreshMode;
use crate::commands::validate::cache::{CacheInit, initialize_validation_cache};
use crate::commands::validate_parallel::{CachePolicy, validate_watched_files};
use talkbank_transform::{ValidationConfig, ValidationRun};

/// Watch CHAT files for changes and revalidate each changed transcript with
/// the default rules and the shared validation cache.
///
/// File events are debounced (an editor that writes in bursts triggers one
/// validation), and `alignment` is the `--skip-alignment` choice, as for
/// `validate`. A directory is watched with everything below it. Each batch of
/// changed files goes through the validation runner in one parallel run, the
/// one `validate` uses, with the cache opened once when the watch starts.
pub fn watch_files(
    path: &Path,
    parser_kind: talkbank_transform::ParserKind,
    alignment: talkbank_model::validation::AlignmentValidation,
    clear_screen: bool,
) -> crate::exit_codes::CommandResult {
    let scope = WatchScope::admit(path)?;

    // The selected backend and alignment policy enter the same cache identity
    // as `validate`; the cache is opened (and pruned) once, here.
    let config = ValidationConfig {
        alignment,
        parser_kind,
        ..ValidationConfig::default()
    };
    let CacheInit {
        run,
        events: cache_events,
    } = initialize_validation_cache(
        &[],
        CachePolicy::ReadWrite {
            refresh: CacheRefreshMode::ReuseExisting,
        },
        config,
    );
    for event in &cache_events {
        eprintln!("{}", event.sentence());
    }
    let watched = Watched { run, clear_screen };

    let (event_tx, event_rx) = unbounded();
    let (root, mode) = scope.registration();
    let mut watcher = create_watcher(scope.clone(), event_tx)?;
    watcher
        .watch(root, mode)
        .map_err(|source| WatchError::Watch {
            path: root.to_path_buf(),
            source,
        })?;

    // Set up Ctrl+C handler
    let (ctrl_c_tx, ctrl_c_rx) = unbounded();
    ctrlc::set_handler(move || {
        let _ = ctrl_c_tx.send(());
    })
    .map_err(|source| WatchError::CtrlC { source })?;

    outln!("👀 Watching {} for changes...", path.display());
    outln!("   Press Ctrl+C to stop\n");
    if let WatchScope::File { path, .. } = &scope {
        watched.validate(std::slice::from_ref(path))?;
    }

    // Debounce: wait 500ms after last event before validating
    let debounce_duration = Duration::from_millis(500);
    let mut pending: HashMap<PathBuf, Instant> = HashMap::new();
    // A timeout on recv can starve ready paths while unrelated events keep
    // arriving. Give the debounce clock its own place in the select.
    let clock = crossbeam_channel::tick(Duration::from_millis(100));
    // Coalesce missed-event notices from the first request. A continuing
    // flood cannot defer the rescan indefinitely.
    let mut rescan_requested: Option<Instant> = None;

    loop {
        // Check for events or ctrl-c
        select! {
            recv(event_rx) -> msg => {
                match msg {
                    Ok(WatchEvent::Changed(path)) => { pending.insert(path, Instant::now()); }
                    Ok(WatchEvent::Rescan) => { rescan_requested.get_or_insert_with(Instant::now); }
                    Ok(WatchEvent::Fault(source)) => return Err(WatchError::Monitor { source }.into()),
                    Err(_) => return Err(WatchError::Disconnected.into()),
                }
            }
            recv(ctrl_c_rx) -> _ => {
                outln!("\n👋 Stopping watch mode...");
                break;
            }
            recv(clock) -> _ => {
                // Check if any pending files are ready (debounce expired)
                let now = Instant::now();
                if let Some(requested) = rescan_requested
                    && now.duration_since(requested) >= debounce_duration
                {
                    rescan_requested = None;
                    // The notice has already waited a full debounce interval.
                    // Preserve a more recent edit's own deadline.
                    for path in scope.transcripts() {
                        pending.entry(path).or_insert(requested);
                    }
                }
                let ready: Vec<PathBuf> = pending
                    .iter()
                    .filter(|(_, last_event)| now.duration_since(**last_event) >= debounce_duration)
                    .map(|(path, _)| path.clone())
                    .collect();

                if !ready.is_empty() {
                    for file_path in &ready {
                        pending.remove(file_path);
                    }
                    watched.validate(&ready)?;
                }
            }
        }
    }

    Ok(())
}

/// Errors returned while setting up or running filesystem watch mode.
///
/// The watch mode is long-running, so each variant includes enough context to correlate with
/// the CLI’s monitoring/uptime guidance in the File Format appendix (e.g., missing paths or
/// watcher limitations reported verbatim to users).
#[derive(Debug, Error)]
pub enum WatchError {
    #[error("Cannot inspect watch path {path}: {source}")]
    Inspect {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("Watch path is not a regular file or directory: {path}")]
    Unsupported { path: PathBuf },
    #[error("Filesystem monitoring failed: {source}")]
    Monitor { source: notify::Error },
    #[error("Filesystem monitoring channel closed")]
    Disconnected,
    #[error("Failed to create file watcher: {source}")]
    CreateWatcher { source: notify::Error },
    #[error("Failed to watch path {path}: {source}")]
    Watch {
        path: PathBuf,
        source: notify::Error,
    },
    #[error("Failed to set Ctrl+C handler: {source}")]
    CtrlC { source: ctrlc::Error },
}

impl From<WatchError> for crate::exit_codes::CommandStop {
    fn from(error: WatchError) -> Self {
        eprintln!("Error: {error}");
        crate::exit_codes::ReportedFailure::Input.into()
    }
}

/// An admitted scope owns both registration and event selection. Files observe
/// their parent so replacement saves cannot detach the watch from the filename.
#[derive(Clone)]
enum WatchScope {
    File { path: PathBuf, parent: PathBuf },
    Directory(PathBuf),
}

impl WatchScope {
    fn admit(path: &Path) -> Result<Self, WatchError> {
        let inspect = |source| WatchError::Inspect {
            path: path.to_path_buf(),
            source,
        };
        let resolved = dunce::canonicalize(path).map_err(inspect)?;
        let metadata = resolved.metadata().map_err(inspect)?;
        if metadata.is_dir() {
            Ok(Self::Directory(resolved))
        } else if metadata.is_file() {
            let parent = resolved
                .parent()
                .ok_or_else(|| WatchError::Unsupported {
                    path: resolved.clone(),
                })?
                .to_path_buf();
            Ok(Self::File {
                path: resolved,
                parent,
            })
        } else {
            Err(WatchError::Unsupported { path: resolved })
        }
    }

    fn registration(&self) -> (&Path, RecursiveMode) {
        match self {
            Self::File { parent, .. } => (parent, RecursiveMode::NonRecursive),
            Self::Directory(path) => (path, RecursiveMode::Recursive),
        }
    }

    /// Every transcript in scope, to revalidate after the monitor said
    /// events were missed. The validation cache makes an unchanged transcript
    /// a cache hit, so revalidating the whole scope costs little and misses
    /// nothing. A file the walk cannot read is said, and the watch goes on.
    fn transcripts(&self) -> Vec<PathBuf> {
        match self {
            Self::File { path, .. } => {
                eprintln!(
                    "Events may have been missed; revalidating {}",
                    path.display()
                );
                vec![path.clone()]
            }
            Self::Directory(root) => {
                eprintln!(
                    "Events may have been missed; revalidating every transcript under {}",
                    root.display()
                );
                let (found, failures) = walk_transcripts(root).into_parts();
                for failure in failures {
                    eprintln!("{failure}");
                }
                found
                    .into_iter()
                    .map(|transcript| transcript.into_stored().into_path())
                    .collect()
            }
        }
    }

    fn accepts(&self, candidate: &Path) -> bool {
        match self {
            Self::File { path, .. } => candidate == path,
            Self::Directory(root) => {
                candidate.starts_with(root) && is_chat_transcript_path(candidate)
            }
        }
    }
}

/// What the monitor callback hands the watch loop.
enum WatchEvent {
    /// A transcript in scope was created, modified or removed.
    Changed(PathBuf),
    /// The monitor says events were missed (notify's `Flag::Rescan`), so
    /// any transcript in scope may have changed unseen.
    Rescan,
    /// The monitor failed.
    Fault(notify::Error),
}

fn forward_event(
    scope: &WatchScope,
    tx: &Sender<WatchEvent>,
    result: Result<Event, notify::Error>,
) {
    match result {
        Err(error) => {
            let _ = tx.send(WatchEvent::Fault(error));
        }
        // A rescan notice comes with any event kind; it is checked first so
        // a lapse is never read as an ordinary event, or dropped.
        Ok(event) if event.need_rescan() => {
            let _ = tx.send(WatchEvent::Rescan);
        }
        Ok(event) => {
            if matches!(
                event.kind,
                EventKind::Modify(_) | EventKind::Create(_) | EventKind::Remove(_)
            ) {
                for path in event.paths {
                    if scope.accepts(&path) {
                        let _ = tx.send(WatchEvent::Changed(path));
                    }
                }
            }
        }
    }
}

fn create_watcher(
    scope: WatchScope,
    tx: Sender<WatchEvent>,
) -> Result<RecommendedWatcher, WatchError> {
    notify::recommended_watcher(move |result| forward_event(&scope, &tx, result))
        .map_err(|source| WatchError::CreateWatcher { source })
}

/// What every validation in one watch shares.
struct Watched {
    /// The runner's configuration (default rules, the watch's alignment) and
    /// the cache opened for it once for the whole watch.
    run: ValidationRun,
    /// Whether to clear the screen before each batch.
    clear_screen: bool,
}

impl Watched {
    /// Clear the screen if asked, then validate the batch through the runner
    /// in one parallel run. Each file's header, diagnostics or failure, and
    /// passed line are printed as it completes, as `validate --quiet` prints
    /// them; a file that cannot be read (renamed or locked mid-edit) is said,
    /// and the watch goes on.
    fn validate(&self, paths: &[PathBuf]) -> crate::exit_codes::CommandResult {
        if paths.is_empty() {
            return Ok(());
        }
        if self.clear_screen {
            // ANSI escape: clear screen and move cursor to top-left
            out!("\x1B[2J\x1B[1;1H");
        }
        // One parallel run for the batch; the renderer says each file's own
        // result as it completes, in whatever order that is.
        validate_watched_files(paths.to_vec(), &self.run)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards: selected create/remove events, rescan notices and monitor faults survive while
    ///   foreign paths are ignored
    /// Kind: contract
    /// Not a type: WatchScope admits canonical scope and registration mode once; closed WatchEvent
    ///   retains selected changes or native monitor failure. Actual scope canonicalization and
    ///   notify callback values require adapter admission.
    /// State: One temporary real file supplies canonical path identity; notify event policy uses
    ///   typed callback observations and a local channel, not an OS watcher.
    /// Concurrency: Owned file/channel, no shared monitor or global state.
    #[test]
    fn selected_path_events_and_monitor_errors_are_preserved() {
        let directory = tempfile::tempdir().expect("watch scope");
        let path = directory.path().join("selected.cha");
        std::fs::write(&path, "").expect("file");
        let scope = WatchScope::admit(&path).expect("admit");
        let selected = dunce::canonicalize(&path).expect("resolved path");
        let (root, mode) = scope.registration();
        assert_eq!(root, selected.parent().expect("parent"));
        assert_eq!(mode, RecursiveMode::NonRecursive);
        let (tx, rx) = unbounded();
        forward_event(
            &scope,
            &tx,
            Ok(
                Event::new(EventKind::Create(notify::event::CreateKind::File))
                    .add_path(root.join("other.cha")),
            ),
        );
        assert!(rx.try_recv().is_err());
        for kind in [
            EventKind::Remove(notify::event::RemoveKind::File),
            EventKind::Create(notify::event::CreateKind::File),
        ] {
            forward_event(&scope, &tx, Ok(Event::new(kind).add_path(selected.clone())));
            assert!(matches!(rx.try_recv(), Ok(WatchEvent::Changed(path)) if path == selected));
        }
        // A rescan notice is kept whatever its kind, even on a path the
        // scope would otherwise ignore.
        forward_event(
            &scope,
            &tx,
            Ok(Event::new(EventKind::Other)
                .set_flag(notify::event::Flag::Rescan)
                .add_path(root.join("other.cha"))),
        );
        assert!(matches!(rx.try_recv(), Ok(WatchEvent::Rescan)));
        forward_event(&scope, &tx, Err(notify::Error::generic("monitor failed")));
        assert!(
            matches!(rx.try_recv(), Ok(WatchEvent::Fault(error)) if error.to_string().contains("monitor failed"))
        );
    }

    /// Guards: after a rescan notice a directory watch revalidates every transcript below its
    ///   root, nested ones included, and nothing that is not a transcript
    /// Kind: contract
    /// Not a type: which files exist under the root is filesystem state the walk reads at the
    ///   moment of the rescan; WatchEvent::Rescan already makes the notice impossible to drop.
    /// State: One temporary directory with a top-level transcript, a nested transcript and a
    ///   non-transcript file; no OS watcher.
    /// Concurrency: Owned directory, no shared state.
    #[test]
    fn a_rescan_covers_every_transcript_in_a_directory_scope() {
        let directory = tempfile::tempdir().expect("watch scope");
        std::fs::create_dir(directory.path().join("nested")).expect("nested");
        for name in ["top.cha", "nested/inner.cha", "notes.txt"] {
            std::fs::write(directory.path().join(name), "").expect("file");
        }
        let scope = WatchScope::admit(directory.path()).expect("admit");
        let WatchScope::Directory(root) = &scope else {
            panic!("a directory is admitted as a directory scope");
        };
        let mut found = scope.transcripts();
        found.sort();
        assert_eq!(
            found,
            vec![root.join("nested").join("inner.cha"), root.join("top.cha")]
        );
    }
}
