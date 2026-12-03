//! `chatter experimental transform drop-redundant-precodes`: preview,
//! publication and refusal through the real binary, over the authored
//! fixtures in `test-fixtures/drop-redundant-precodes/`.
//!
//! The vetting each test passes is written by the test with the transform's
//! own digest, standing in for `chatter-languages --format precodes` (a
//! separate binary): what is under test here is what the command does with a
//! vetting, not how the detector reads the words.

use crate::common::{
    CliHarness, assert_success, combined_output, reference_fixture, stdout_string,
};
use std::{fs, path::PathBuf, process::Output};
use talkbank_parser_tests::test_error::TestError;
use talkbank_transform::redundant_precode::SourceDigest;

// Test state chatter-drop-precodes-tests-state: one isolated CliHarness and one owned temporary
// directory holding a copy of the authored fixture and a vetting file written by the test; the
// native child edits only those copies, which are read back after it completes.

// Test concurrency chatter-drop-precodes-tests-isolation: each test owns its temporary directory
// and harness (isolated HOME and cache), and every child runs to completion before its files are
// read. No process-wide environment is mutated.

const FIXTURE: &str = "redundant.cha";

/// Whether the child only previews or publishes.
#[derive(Clone, Copy)]
enum Mode {
    Preview,
    Apply,
}

/// A copy of the authored fixture and a vetting, in a directory the test owns.
struct Workspace {
    directory: tempfile::TempDir,
}

impl Workspace {
    /// Copy the fixture and write a vetting of `vetted` bytes: line 8 confirmed, line 9
    /// unjudged, line 10 (a switching precode) confirmed.
    fn with_vetting_of(vetted: &str) -> Result<Self, TestError> {
        let directory = tempfile::tempdir()?;
        fs::copy(Self::authored(FIXTURE), directory.path().join(FIXTURE))?;
        let record = serde_json::json!({
            "type": "precodes",
            "file": FIXTURE,
            "source": SourceDigest::of(vetted).to_string(),
            "precodes": [
                {"line": 8, "code": "eng", "evidence": "confirmed"},
                {"line": 9, "code": "eng", "evidence": "unjudged"},
                {"line": 10, "code": "spa", "evidence": "confirmed"},
            ],
        });
        let summary = serde_json::json!({"type": "summary", "total_files": 1});
        fs::write(
            directory.path().join("vetting.jsonl"),
            format!("{record}\n{summary}\n"),
        )?;
        Ok(Self { directory })
    }

    fn authored(name: &str) -> PathBuf {
        reference_fixture(&format!("test-fixtures/drop-redundant-precodes/{name}"))
    }

    fn path(&self, name: &str) -> PathBuf {
        self.directory.path().join(name)
    }

    fn read(&self) -> Result<String, TestError> {
        Ok(fs::read_to_string(self.path(FIXTURE))?)
    }

    fn run(&self, harness: &CliHarness, mode: Mode) -> Result<Output, TestError> {
        let mut command = harness.chatter_cmd();
        command
            .args([
                "experimental",
                "transform",
                "drop-redundant-precodes",
                "--vetting",
            ])
            .arg(self.path("vetting.jsonl"));
        match mode {
            Mode::Preview => {}
            Mode::Apply => {
                command.arg("--apply");
            }
        }
        command.arg(self.path(FIXTURE));
        Ok(command.output()?)
    }
}

/// Guards: the preview lists, by line, the confirmed redundant precode it would remove and the
///   unjudged one it keeps, without touching the file; `--apply` then writes exactly the
///   authored expected transcript: only the confirmed precode is gone, the unjudged redundant
///   one and the switching `[- spa]` stay.
/// Kind: journey
/// Not a type: the claim spans reading a vetting file, in-place publication on a real
///   filesystem and the operator-facing report; the transform's types end at the model.
/// State: [chatter-drop-precodes-tests-state]
/// Concurrency: [chatter-drop-precodes-tests-isolation]
#[test]
fn preview_then_apply_removes_only_the_confirmed_precode() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let source = fs::read_to_string(Workspace::authored(FIXTURE))?;
    let workspace = Workspace::with_vetting_of(&source)?;

    let preview = workspace.run(&harness, Mode::Preview)?;
    assert_success(&preview, "preview");
    let report = stdout_string(&preview);
    assert!(
        report.contains(
            "Would remove 1 redundant precode(s) in 1 file(s); kept 1 the detector did not \
             confirm, in 1 file(s) looked at."
        ),
        "{report}"
    );
    assert!(report.contains(":8: removed [- eng]"), "{report}");
    assert!(
        report.contains(":9: kept [- eng]: the detector could not confirm"),
        "{report}"
    );
    assert_eq!(workspace.read()?, source, "preview writes nothing");

    let applied = workspace.run(&harness, Mode::Apply)?;
    assert_success(&applied, "applied");
    assert!(
        stdout_string(&applied).contains("Removed 1 redundant precode(s) in 1 file(s)"),
        "{}",
        combined_output(&applied)
    );
    assert_eq!(
        workspace.read()?,
        fs::read_to_string(Workspace::authored("redundant-expected.cha"))?
    );
    Ok(())
}

/// Guards: a file whose bytes are not the ones vetted (changed since, or never vetted) is
///   refused by name and left unchanged even under `--apply`, and the refusal makes the run
///   exit 1: a line number in the vetting never applies to other bytes.
/// Kind: contract
/// Not a type: the binding is a digest of bytes on disk compared at run time; exit status and
///   the untouched file are process and filesystem effects.
/// State: [chatter-drop-precodes-tests-state]
/// Concurrency: [chatter-drop-precodes-tests-isolation]
#[test]
fn bytes_not_vetted_are_refused_unchanged() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let workspace = Workspace::with_vetting_of("other bytes")?;
    let source = workspace.read()?;

    let output = workspace.run(&harness, Mode::Apply)?;
    assert_eq!(
        output.status.code(),
        Some(1),
        "{}",
        combined_output(&output)
    );
    let report = stdout_string(&output);
    assert!(report.contains("REFUSED 1 file(s)"), "{report}");
    assert!(
        report.contains("not in the vetting as it is now"),
        "{report}"
    );
    assert_eq!(workspace.read()?, source, "refused file unchanged");
    Ok(())
}
