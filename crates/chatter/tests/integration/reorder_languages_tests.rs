//! `chatter experimental transform reorder-languages`: preview, publication and
//! refusal through the real binary, over the authored fixture in
//! `test-fixtures/reorder-languages/`, in the shared evidence workspace
//! (`common::vetted_repair`).

use crate::common::vetted_repair::{Command, Mode, Workspace};
use crate::common::{CliHarness, assert_success, combined_output, stdout_string};
use std::fs;
use talkbank_parser_tests::test_error::TestError;

const COMMAND: Command = Command {
    name: "reorder-languages",
    flag: "--decisions",
    record: "order_decision",
    fixtures: "reorder-languages",
    fixture: "reversed.cha",
};

/// A decision of `order` made on the bytes `assessed`.
fn workspace(assessed: &str, order: &[&str]) -> Result<Workspace, TestError> {
    let mut fields = serde_json::Map::new();
    fields.insert("order".to_owned(), serde_json::json!(order));
    fields.insert(
        "reason".to_owned(),
        "the lines without a precode are English".into(),
    );
    Workspace::with_record(COMMAND, assessed, fields)
}

/// Guards: the preview reports the reorder with its effects (two utterances now claimed
///   English, the `[- eng]` precode now redundant and kept, the bare `pelota@s` now Spanish)
///   without touching the file; `--apply` then writes the source with only the `@Languages`
///   line changed, and a second run refuses the file, whose bytes are no longer the ones
///   decided on.
/// Kind: journey
/// Not a type: which order a person decided lives in a decisions file outside the program;
///   the claim is that on disk exactly one line moved and the decision binds only the bytes
///   it was made on.
/// State: [chatter-tag-languages-tests-state]
/// Concurrency: [chatter-primary-language-tests-isolation]
#[test]
fn preview_then_apply_rewrites_only_the_languages_line() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let source = fs::read_to_string(COMMAND.authored(COMMAND.fixture))?;
    let workspace = workspace(&source, &["eng", "spa"])?;

    let preview = workspace.run(&harness, Mode::Preview)?;
    assert_success(&preview, "preview");
    let report = stdout_string(&preview);
    assert!(
        report.contains("Would reorder @Languages in 1 file(s); no other line changes."),
        "{report}"
    );
    assert!(
        report.contains(
            "@Languages spa, eng -> eng, spa (the lines without a precode are English): \
             2 utterance(s) without a precode now claim eng; 1 [- eng] precode(s) now repeat \
             the first language (W780, kept); 1 word(s) marked by a bare @s now resolve \
             differently"
        ),
        "{report}"
    );
    assert_eq!(workspace.read()?, source, "preview writes nothing");

    let applied = workspace.run(&harness, Mode::Apply)?;
    assert_success(&applied, "applied");
    assert!(
        stdout_string(&applied).contains("Reordered @Languages in 1 file(s)"),
        "{}",
        combined_output(&applied)
    );
    assert_eq!(
        workspace.read()?,
        source.replace("@Languages:\tspa, eng\n", "@Languages:\teng, spa\n")
    );

    let again = workspace.run(&harness, Mode::Apply)?;
    assert_eq!(again.status.code(), Some(1), "{}", combined_output(&again));
    assert!(
        stdout_string(&again).contains("not in the decisions file as it is now"),
        "{}",
        combined_output(&again)
    );
    Ok(())
}

/// Guards: a decided order that is not the declared codes reordered is refused by name with
///   both lists and leaves the file unchanged even under `--apply`, and the refusal makes the
///   run exit 1.
/// Kind: contract
/// Not a type: whether an order is a reordering of a particular file's header is decided
///   against that file at run time; the refusal is an exit status and an untouched file.
/// State: [chatter-tag-languages-tests-state]
/// Concurrency: [chatter-primary-language-tests-isolation]
#[test]
fn an_order_that_is_not_a_reordering_is_refused_unchanged() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let source = fs::read_to_string(COMMAND.authored(COMMAND.fixture))?;
    let workspace = workspace(&source, &["eng", "deu"])?;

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
        report.contains("the decided order eng, deu is not a reordering of the declared spa, eng"),
        "{report}"
    );
    assert_eq!(workspace.read()?, source, "refused file unchanged");
    Ok(())
}
