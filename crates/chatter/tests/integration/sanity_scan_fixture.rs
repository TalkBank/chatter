//! Consuming native scan requests with private source and outcome construction.

use crate::common::{CliHarness, combined_output, reference_fixture};
use std::{fs, path::PathBuf, process::Output, sync::OnceLock};
use talkbank_transform::adjudication::{PendingAdjudications, PendingEntry};

const EMPTY_PENDING: &str = "# preserve review evidence\nschema_version = 3\nentries = []\n";
const DECISIONS: &str = r#"schema_version = 3
[session-misclass]
mode = "auto"
adult_roles = { MOT = { code = "MOT", tag = "Mother" } }
mapping = { CHI = "drop", MOT = "rename" }
operator = "pass1-auto"
decided_at = "2026-05-28T11:00:00Z"
engine = "deterministic"
"#;

fn grouped_source() -> &'static str {
    static SOURCE: OnceLock<String> = OnceLock::new();
    SOURCE.get_or_init(|| {
        fs::read_to_string(reference_fixture(
            "corpus/reference/annotation/groups-phonological.cha",
        ))
        .expect("complete authored group-count reference")
    })
}

pub(super) struct Incomplete;
pub(super) struct Ready;
pub(super) enum Aliased {
    Direct,
    Hardlink,
}
pub(super) struct InvalidThreshold {
    raw: &'static str,
}
pub(super) trait Invocation {
    fn configure(&self, command: &mut assert_cmd::Command);
}
impl Invocation for Incomplete {
    fn configure(&self, _command: &mut assert_cmd::Command) {}
}
impl Invocation for Ready {
    fn configure(&self, _command: &mut assert_cmd::Command) {}
}
impl Invocation for Aliased {
    fn configure(&self, _command: &mut assert_cmd::Command) {}
}
impl Invocation for InvalidThreshold {
    fn configure(&self, command: &mut assert_cmd::Command) {
        command.arg(format!("--threshold={}", self.raw));
    }
}

/// Written bytes stay with the actual directory and producing adapter.
struct ProtectedFile {
    path: PathBuf,
    bytes: &'static str,
}
pub(super) struct PreparedScan<'adapter, State> {
    harness: &'adapter CliHarness,
    directory: tempfile::TempDir,
    protected: Vec<ProtectedFile>,
    pending: PathBuf,
    state: State,
}
pub(super) struct ObservedScan<'adapter, State> {
    request: PreparedScan<'adapter, State>,
    output: Output,
}
pub(super) struct PublishedReview<'adapter> {
    _observation: ObservedScan<'adapter, Ready>,
    entry: PendingEntry,
}

impl<'adapter, State> PreparedScan<'adapter, State> {
    fn empty(harness: &'adapter CliHarness, state: State) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let pending = directory.path().join("pending.toml");
        Self {
            harness,
            directory,
            protected: Vec::new(),
            pending,
            state,
        }
    }
    fn protect(&mut self, relative: &str, bytes: &'static str) {
        let path = self.directory.path().join(relative);
        fs::write(&path, bytes).unwrap();
        self.protected.push(ProtectedFile { path, bytes });
    }
    fn assert_preserved(&self) {
        for original in &self.protected {
            assert_eq!(
                fs::read_to_string(&original.path).unwrap(),
                original.bytes,
                "{} must retain every input byte",
                original.path.display()
            );
        }
    }
}
impl<'adapter, State: Invocation> PreparedScan<'adapter, State> {
    pub(super) fn run(self) -> ObservedScan<'adapter, State> {
        let mut command = self.harness.chatter_cmd();
        command
            .args(["experimental", "speakers", "scan"])
            .arg(self.directory.path().join("merged"))
            .arg("--override-file")
            .arg(self.directory.path().join("overrides.toml"))
            .args(["--anchor", "CHI", "--write-pending"])
            .arg(&self.pending);
        self.state.configure(&mut command);
        let output = command.output().unwrap();
        ObservedScan {
            request: self,
            output,
        }
    }
}
impl<'adapter, State> ObservedScan<'adapter, State> {
    fn refusal(self, status: i32, diagnostic: &str) -> PreparedScan<'adapter, State> {
        assert_eq!(
            self.output.status.code(),
            Some(status),
            "{}",
            combined_output(&self.output)
        );
        assert!(self.output.stdout.is_empty());
        assert!(
            String::from_utf8_lossy(&self.output.stderr).contains(diagnostic),
            "{}",
            combined_output(&self.output)
        );
        self.request.assert_preserved();
        self.request
    }
}
impl<'adapter> ObservedScan<'adapter, Ready> {
    pub(super) fn published(self) -> PublishedReview<'adapter> {
        assert_eq!(
            self.output.status.code(),
            Some(4),
            "{}",
            combined_output(&self.output)
        );
        let stdout = std::str::from_utf8(&self.output.stdout).unwrap();
        assert!(
            stdout.contains("1 auto-decided session(s) scanned; 1 flagged"),
            "{stdout}"
        );
        self.request.assert_preserved();
        let pending =
            PendingAdjudications::read(&self.request.pending).expect("actual published review");
        let [entry]: [PendingEntry; 1] = pending.entries.try_into().expect("one flagged session");
        PublishedReview {
            _observation: self,
            entry,
        }
    }
}

pub(super) enum Missing {
    Directory,
    Decisions,
    Transcript,
}
pub(super) fn missing(harness: &CliHarness, missing: Missing) -> PreparedScan<'_, Incomplete> {
    let mut request = PreparedScan::empty(harness, Incomplete);
    match missing {
        Missing::Directory => request.protect("overrides.toml", "schema_version = 3\n"),
        Missing::Decisions => fs::create_dir(request.directory.path().join("merged")).unwrap(),
        Missing::Transcript => {
            fs::create_dir(request.directory.path().join("merged")).unwrap();
            request.protect("overrides.toml", DECISIONS);
        }
    }
    request.protect("pending.toml", EMPTY_PENDING);
    request
}
pub(super) fn ready(harness: &CliHarness) -> PreparedScan<'_, Ready> {
    let mut request = PreparedScan::empty(harness, Ready);
    fs::create_dir(request.directory.path().join("merged")).unwrap();
    request.protect("merged/session-misclass.cha", grouped_source());
    request.protect("overrides.toml", DECISIONS);
    request
}

pub(super) enum ProtectedInput {
    Decisions,
    Transcript,
}
pub(super) enum Alias {
    Direct,
    Hardlink,
}
impl<'adapter> PreparedScan<'adapter, Ready> {
    pub(super) fn alias(
        self,
        input: ProtectedInput,
        spelling: Alias,
    ) -> PreparedScan<'adapter, Aliased> {
        let source = self.directory.path().join(match input {
            ProtectedInput::Decisions => "overrides.toml",
            ProtectedInput::Transcript => "merged/session-misclass.cha",
        });
        let (pending, state) = match spelling {
            Alias::Direct => (source, Aliased::Direct),
            Alias::Hardlink => {
                let alias = self.directory.path().join("pending-alias.toml");
                fs::hard_link(source, &alias).unwrap();
                (alias, Aliased::Hardlink)
            }
        };
        PreparedScan {
            harness: self.harness,
            directory: self.directory,
            protected: self.protected,
            pending,
            state,
        }
    }
}
impl<'adapter> PreparedScan<'adapter, Aliased> {
    fn restore(self) -> PreparedScan<'adapter, Ready> {
        match self.state {
            Aliased::Direct => {}
            Aliased::Hardlink => fs::remove_file(&self.pending).unwrap(),
        }
        PreparedScan {
            harness: self.harness,
            pending: self.directory.path().join("pending.toml"),
            directory: self.directory,
            protected: self.protected,
            state: Ready,
        }
    }
}

pub(super) fn invalid_threshold(harness: &CliHarness) -> PreparedScan<'_, InvalidThreshold> {
    let mut request = PreparedScan::empty(harness, InvalidThreshold { raw: "NaN" });
    request.protect("pending.toml", EMPTY_PENDING);
    request
}
impl ObservedScan<'_, Incomplete> {
    pub(super) fn missing_refusal(self) {
        let _request = self.refusal(1, "Error preparing scan");
    }
}
impl<'adapter> ObservedScan<'adapter, Aliased> {
    pub(super) fn alias_refusal(self) -> PreparedScan<'adapter, Ready> {
        self.refusal(1, "output aliases input").restore()
    }
}
impl ObservedScan<'_, InvalidThreshold> {
    pub(super) fn threshold_refusal(self) {
        let request = self.refusal(2, "threshold");
        assert!(!request.directory.path().join("merged").exists());
        assert!(!request.directory.path().join("overrides.toml").exists());
    }
}
impl PublishedReview<'_> {
    pub(super) fn entry(&self) -> &PendingEntry {
        &self.entry
    }
}
