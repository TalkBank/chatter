//! `chatter experimental transform tag-languages`: preview, publication and
//! refusal through the real binary, over the authored fixtures in
//! `test-fixtures/tag-languages/`.
//!
//! The decisions file each test passes is written by the test with the
//! transform's own digest, standing in for a reader's recorded decisions.

use crate::common::{
    CliHarness, assert_success, combined_output, reference_fixture, stdout_string,
};
use std::{fs, path::PathBuf, process::Output};
use talkbank_parser_tests::test_error::TestError;
use talkbank_transform::language_vetting::SourceDigest;

// Test state chatter-tag-languages-tests-state: one isolated CliHarness and one owned temporary
// directory holding a copy of the authored fixture and a decisions file written by the test; the
// native child edits only those copies, which are read back after it completes.

const FIXTURE: &str = "untagged.cha";

/// Whether the child only previews or publishes.
#[derive(Clone, Copy)]
enum Mode {
    Preview,
    Apply,
}

/// A copy of the authored fixture and decisions, in a directory the test owns.
struct Workspace {
    directory: tempfile::TempDir,
}

impl Workspace {
    /// Copy the fixture and write decisions on `read` bytes: line 7 kept, lines 8 and 11 tagged
    /// Italian, line 9 unclear although the detector read it as Italian; line 10 is precoded
    /// and has no decision.
    fn with_decisions_on(read: &str) -> Result<Self, TestError> {
        let directory = tempfile::tempdir()?;
        fs::copy(Self::authored(FIXTURE), directory.path().join(FIXTURE))?;
        let record = serde_json::json!({
            "type": "read_decisions",
            "file": FIXTURE,
            "source": SourceDigest::of(read).to_string(),
            "decisions": [
                {"line": 7, "decision": "keep", "reason": "the mother in German",
                 "detector": "in_force"},
                {"line": 8, "decision": {"tag": "ita"}, "reason": "the child in Italian",
                 "detector": {"declared": "ita"}},
                {"line": 9, "decision": "unclear", "reason": "no in both languages",
                 "detector": {"declared": "ita"}},
                {"line": 11, "decision": {"tag": "ita"}, "reason": "the child in Italian",
                 "detector": null},
            ],
        });
        let summary = serde_json::json!({"type": "summary", "total_files": 1});
        fs::write(
            directory.path().join("decisions.jsonl"),
            format!("{record}\n{summary}\n"),
        )?;
        Ok(Self { directory })
    }

    fn authored(name: &str) -> PathBuf {
        reference_fixture(&format!("test-fixtures/tag-languages/{name}"))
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
            .args(["experimental", "transform", "tag-languages", "--decisions"])
            .arg(self.path("decisions.jsonl"));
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

/// Guards: the preview lists, by line with the reader's reason and the detector's evidence, the
///   two unmarked utterances it would tag `[- ita]` and the kept and unclear ones it leaves (the
///   unclear one although the detector read it as Italian), without touching the file;
///   `--apply` then writes exactly the authored expected transcript: only the two lines
///   decided Italian gain a precode.
/// Kind: journey
/// Not a type: the claim spans reading a vetting file, in-place publication on a real
///   filesystem and the operator-facing report; the transform's types end at the model.
/// State: [chatter-tag-languages-tests-state]
/// Concurrency: [chatter-primary-language-tests-isolation]
#[test]
fn preview_then_apply_tags_only_the_read_tag_decisions() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let source = fs::read_to_string(Workspace::authored(FIXTURE))?;
    let workspace = Workspace::with_decisions_on(&source)?;

    let preview = workspace.run(&harness, Mode::Preview)?;
    assert_success(&preview, "preview");
    let report = stdout_string(&preview);
    assert!(
        report.contains("Would tag 2 unmarked utterance(s) in 1 file(s); left 2 untagged"),
        "{report}"
    );
    assert!(
        report.contains(":7: left: kept: the mother in German"),
        "{report}"
    );
    assert!(
        report.contains(":8: tagged [- ita] (detector: ita): the child in Italian"),
        "{report}"
    );
    assert!(
        report.contains(":9: left: unclear: no in both languages"),
        "{report}"
    );
    assert!(
        report.contains(":11: tagged [- ita] (detector: no reading): the child in Italian"),
        "{report}"
    );
    assert!(
        !report.contains(":10:"),
        "a precoded utterance is not reported: {report}"
    );
    assert_eq!(workspace.read()?, source, "preview writes nothing");

    let applied = workspace.run(&harness, Mode::Apply)?;
    assert_success(&applied, "applied");
    assert!(
        stdout_string(&applied).contains("Tagged 2 unmarked utterance(s) in 1 file(s)"),
        "{}",
        combined_output(&applied)
    );
    assert_eq!(
        workspace.read()?,
        fs::read_to_string(Workspace::authored("untagged-expected.cha"))?
    );
    Ok(())
}

/// Guards: a file whose bytes are not the ones read is refused by name and left unchanged
///   even under `--apply`, and the refusal makes the run exit 1: a line number in a decision
///   never applies to other bytes.
/// Kind: contract
/// Not a type: the binding is a digest of bytes on disk compared at run time; exit status and
///   the untouched file are process and filesystem effects.
/// State: [chatter-tag-languages-tests-state]
/// Concurrency: [chatter-primary-language-tests-isolation]
#[test]
fn bytes_not_read_are_refused_unchanged() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let workspace = Workspace::with_decisions_on("other bytes")?;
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
        report.contains("not in the decisions file as it is now"),
        "{report}"
    );
    assert_eq!(workspace.read()?, source, "refused file unchanged");
    Ok(())
}
