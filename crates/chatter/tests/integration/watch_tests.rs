//! Real editor-style replacement saves must not detach a file watch.
#![cfg(unix)]

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use crate::common::file_events::PromptFileEvents;

/// One step of the journey, each naming the output line that ends it. The
/// line a step waits for comes from the step, so a wait cannot pair a step
/// with the wrong line, and a failure names the step that did not finish
/// (several steps wait for the same `is valid` text).
#[derive(Debug, Clone, Copy)]
enum Step {
    /// The verdict printed when the watch starts.
    Initial,
    /// The verdict after a save that leaves the content unchanged.
    UnchangedSave,
    /// The diagnostic after a save that removes a terminator.
    BrokenSave,
    /// The verdict after a save that restores the terminator.
    RepairedSave,
    /// The farewell after SIGINT.
    Stop,
}

impl Step {
    fn ending_line(self) -> &'static str {
        match self {
            Self::Initial | Self::UnchangedSave | Self::RepairedSave => "is valid",
            Self::BrokenSave => "E305",
            Self::Stop => "Stopping watch mode",
        }
    }
}

/// A live `chatter watch` child, its merged output lines, and the hold on
/// prompt file-event delivery that the journey depends on.
struct RunningWatch {
    child: Child,
    lines: Receiver<String>,
    _events: PromptFileEvents,
}

impl Drop for RunningWatch {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl RunningWatch {
    /// Spawn the watch and drain its stdout and stderr on private threads.
    /// Starting one requires the file-event hold, so no test in this process
    /// can flood the pipeline while the watch waits on it.
    fn start(mut command: Command, events: PromptFileEvents) -> Self {
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take().unwrap();
        let (tx, lines) = channel();
        for reader in [
            Box::new(stdout) as Box<dyn std::io::Read + Send>,
            Box::new(stderr),
        ] {
            let tx = tx.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(reader).lines() {
                    if tx.send(line.unwrap()).is_err() {
                        break;
                    }
                }
            });
        }
        Self {
            child,
            lines,
            _events: events,
        }
    }

    /// Wait up to 20 s for the line that ends `step`, and return it. A
    /// failure is reported at the caller's line, naming the step.
    #[track_caller]
    fn wait_for(&self, step: Step) -> String {
        let needle = step.ending_line();
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut seen = Vec::new();
        loop {
            match self
                .lines
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            {
                Ok(line) if line.contains(needle) => return line,
                Ok(line) => seen.push(line),
                Err(RecvTimeoutError::Timeout) => panic!(
                    "{step:?}: no line containing {needle:?} within 20 s; lines since the previous step: {seen:?}"
                ),
                Err(RecvTimeoutError::Disconnected) => panic!(
                    "{step:?}: the watch closed its output before a line containing {needle:?}; lines since the previous step: {seen:?}"
                ),
            }
        }
    }

    fn stop(mut self) {
        assert!(
            Command::new("kill")
                .args(["-INT", &self.child.id().to_string()])
                .status()
                .unwrap()
                .success()
        );
        self.wait_for(Step::Stop);
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                assert!(status.success());
                break;
            }
            assert!(Instant::now() < deadline, "watch did not exit");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

// Test concurrency chatter-watch-tests-isolation: each journey owns its child, pipes, reader
// threads and files. The one shared resource is the operating system's file-event pipeline: the
// journey holds PromptFileEvents for its whole life, which excludes any FloodedPopulation in this
// process (see common::file_events for the measured 39 s delay that made this necessary). Every
// wait is bounded.

// Test state chatter-watch-tests-state: each journey owns a CliHarness (private home and cache)
// and a private directory holding the watched file. The child's environment and working directory
// are set on the child only. The measured effects are the child's output lines and exit status.

/// Guards: The primary watch survives inode-replacing saves and exits on SIGINT
/// Kind: journey
/// Not a type: whether the operating system's notifications of an editor's
///   rename-over save reach the watch, and whether SIGINT ends it cleanly, can
///   only be observed on a real file system with a real process.
/// State: [chatter-watch-tests-state]
/// Concurrency: [chatter-watch-tests-isolation]
#[test]
fn watch_survives_repeated_replacement_saves_and_ctrl_c() {
    replacement_save_journey(WatchChoice::Default);
}

/// Guards: The re2c watch survives inode-replacing saves and exits on SIGINT
/// Kind: journey
/// Not a type: as for the primary parser; in addition, the verdict cached by
///   the other parser must not satisfy this one, which only the real cache
///   shows.
/// State: [chatter-watch-tests-state]
/// Concurrency: [chatter-watch-tests-isolation]
#[test]
fn re2c_watch_survives_repeated_replacement_saves_and_ctrl_c() {
    replacement_save_journey(WatchChoice::Re2c);
}

enum WatchChoice {
    Default,
    Re2c,
}

fn replacement_save_journey(parser: WatchChoice) {
    let harness = crate::common::CliHarness::new().unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join("selected.cha");
    let valid = std::fs::read_to_string(crate::common::reference_fixture(
        "corpus/reference/core/basic-conversation.cha",
    ))
    .unwrap();
    std::fs::write(&path, &valid).unwrap();
    // A prior verdict from the other backend must not satisfy this watch.
    let (arguments, other): (&[&str], &str) = match parser {
        WatchChoice::Default => (&[], "re2c"),
        WatchChoice::Re2c => (&["--parser", "re2c"], "tree-sitter"),
    };
    harness
        .chatter_cmd()
        .arg("validate")
        .arg(&path)
        .args(["--parser", other, "--quiet"])
        .assert()
        .success();
    let mut command = harness.streaming_command();
    command.arg("watch").arg(&path);
    command.args(arguments);
    let watch = RunningWatch::start(command, PromptFileEvents::acquire());
    let initial = watch.wait_for(Step::Initial);
    assert!(
        !initial.contains("(cached)"),
        "wrong-backend cache hit: {initial}"
    );
    let replacement = scratch.path().join("replacement.tmp");
    std::fs::write(&replacement, &valid).unwrap();
    std::fs::rename(&replacement, &path).unwrap();
    let unchanged = watch.wait_for(Step::UnchangedSave);
    assert!(
        unchanged.contains("(cached)"),
        "same-backend cache was not reused: {unchanged}"
    );
    std::fs::write(&replacement, valid.replace("cookies .", "cookies")).unwrap();
    std::fs::rename(&replacement, &path).unwrap();
    watch.wait_for(Step::BrokenSave);
    std::fs::write(&replacement, &valid).unwrap();
    std::fs::rename(&replacement, &path).unwrap();
    watch.wait_for(Step::RepairedSave);
    watch.stop();
}
