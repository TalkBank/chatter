//! `chatter experimental transform tag-languages`: preview, publication and
//! refusal through the real binary, over the authored fixtures in
//! `test-fixtures/tag-languages/`, in the shared vetted-repair workspace
//! (`common::vetted_repair`).

use crate::common::vetted_repair::{Command, Mode, Workspace};
use crate::common::{CliHarness, assert_success, combined_output, stdout_string};
use std::fs;
use talkbank_parser_tests::test_error::TestError;

// Test state chatter-tag-languages-tests-state: one isolated CliHarness and one owned temporary
// directory holding a copy of the authored fixture and a decisions file written by the test; the
// native child edits only those copies, which are read back after it completes.

const COMMAND: Command = Command {
    name: "tag-languages",
    flag: "--decisions",
    record: "read_decisions",
    fixtures: "tag-languages",
    fixture: "untagged.cha",
};

/// Decisions on `read` bytes: line 7 kept, lines 8 and 11 tagged Italian, line 9 unclear
/// although the detector read it as Italian; line 10 is precoded and has no decision.
fn workspace(read: &str) -> Result<Workspace, TestError> {
    Workspace::new(
        COMMAND,
        read,
        &serde_json::json!([
            {"line": 7, "decision": "keep", "reason": "the mother in German",
             "detector": "in_force"},
            {"line": 8, "decision": {"tag": "ita"}, "reason": "the child in Italian",
             "detector": {"declared": "ita"}},
            {"line": 9, "decision": "unclear", "reason": "no in both languages",
             "detector": {"declared": "ita"}},
            {"line": 11, "decision": {"tag": "ita"}, "reason": "the child in Italian",
             "detector": null},
        ]),
    )
}

/// Guards: the preview lists, by line with the reader's reason and the detector's evidence, the
///   two unmarked utterances it would tag `[- ita]` and the kept and unclear ones it leaves (the
///   unclear one although the detector read it as Italian), without touching the file;
///   `--apply` then writes exactly the authored expected transcript: only the two lines
///   decided Italian gain a precode.
/// Kind: journey
/// Not a type: which unmarked utterances a person read as another language lives in a
///   decisions file outside the program; the claim is that only those gain a precode on disk.
/// State: [chatter-tag-languages-tests-state]
/// Concurrency: [chatter-primary-language-tests-isolation]
#[test]
fn preview_then_apply_tags_only_the_read_tag_decisions() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let source = fs::read_to_string(COMMAND.authored(COMMAND.fixture))?;
    let workspace = workspace(&source)?;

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
        fs::read_to_string(COMMAND.authored("untagged-expected.cha"))?
    );
    Ok(())
}

/// Guards: a file whose bytes are not the ones read is refused by name and left unchanged
///   even under `--apply`, and the refusal makes the run exit 1: a line number in a decision
///   never applies to other bytes.
/// Kind: contract
/// Not a type: reading decisions name lines in bytes that may have changed since they were
///   made; only the digest compared at run time can notice, and the refusal is an exit status.
/// State: [chatter-tag-languages-tests-state]
/// Concurrency: [chatter-primary-language-tests-isolation]
#[test]
fn bytes_not_read_are_refused_unchanged() -> Result<(), TestError> {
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
        report.contains("not in the decisions file as it is now"),
        "{report}"
    );
    assert_eq!(workspace.read()?, source, "refused file unchanged");
    Ok(())
}
