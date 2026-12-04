//! `chatter experimental transform drop-redundant-precodes`: preview,
//! publication and refusal through the real binary, over the authored
//! fixtures in `test-fixtures/drop-redundant-precodes/`, in the shared
//! vetted-repair workspace (`common::vetted_repair`).

use crate::common::vetted_repair::{Command, Mode, Workspace};
use crate::common::{CliHarness, assert_success, combined_output, stdout_string};
use std::fs;
use talkbank_parser_tests::test_error::TestError;

// Test state chatter-drop-precodes-tests-state: one isolated CliHarness and one owned temporary
// directory holding a copy of the authored fixture and a vetting file written by the test; the
// native child edits only those copies, which are read back after it completes.

const COMMAND: Command = Command {
    name: "drop-redundant-precodes",
    flag: "--vetting",
    record: "precodes",
    fixtures: "drop-redundant-precodes",
    fixture: "redundant.cha",
};

/// A vetting of `vetted` bytes: line 8 confirmed, line 9 unjudged, line 10 (a switching
/// precode) confirmed.
fn workspace(vetted: &str) -> Result<Workspace, TestError> {
    Workspace::new(
        COMMAND,
        vetted,
        &serde_json::json!([
            {"line": 8, "code": "eng", "evidence": "confirmed"},
            {"line": 9, "code": "eng", "evidence": "unjudged"},
            {"line": 10, "code": "spa", "evidence": "confirmed"},
        ]),
    )
}

/// Guards: the preview lists, by line, the confirmed redundant precode it would remove and the
///   unjudged one it keeps, without touching the file; `--apply` then writes exactly the
///   authored expected transcript: only the confirmed precode is gone, the unjudged redundant
///   one and the switching `[- spa]` stay.
/// Kind: journey
/// Not a type: which W780 precodes a person confirmed lives in a vetting file outside the
///   program; the claim is that the command removes exactly those on disk and reports the rest.
/// State: [chatter-drop-precodes-tests-state]
/// Concurrency: [chatter-primary-language-tests-isolation]
#[test]
fn preview_then_apply_removes_only_the_confirmed_precode() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let source = fs::read_to_string(COMMAND.authored(COMMAND.fixture))?;
    let workspace = workspace(&source)?;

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
        fs::read_to_string(COMMAND.authored("redundant-expected.cha"))?
    );
    Ok(())
}

/// Guards: a file whose bytes are not the ones vetted (changed since, or never vetted) is
///   refused by name and left unchanged even under `--apply`, and the refusal makes the run
///   exit 1: a line number in the vetting never applies to other bytes.
/// Kind: contract
/// Not a type: a precode vetting names lines in bytes that may have changed since it was
///   read; only the digest compared at run time can notice, and the refusal is an exit status.
/// State: [chatter-drop-precodes-tests-state]
/// Concurrency: [chatter-primary-language-tests-isolation]
#[test]
fn bytes_not_vetted_are_refused_unchanged() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let workspace = workspace("other bytes")?;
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
