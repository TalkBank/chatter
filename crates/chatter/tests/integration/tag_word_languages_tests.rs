//! `chatter experimental transform tag-word-languages`: preview, publication
//! and refusal through the real binary, over the authored fixtures in
//! `test-fixtures/tag-word-languages/`, in the shared vetted-repair workspace
//! (`common::vetted_repair`).

use crate::common::vetted_repair::{Command, Mode, Workspace};
use crate::common::{CliHarness, assert_success, combined_output, stdout_string};
use std::fs;
use talkbank_parser_tests::test_error::TestError;

// Test state chatter-tag-word-languages-tests-state: one isolated CliHarness and one owned
// temporary directory holding a copy of the authored fixture and a decisions file written by the
// test; the native child edits only those copies, which are read back after it completes.

const COMMAND: Command = Command {
    name: "tag-word-languages",
    flag: "--decisions",
    record: "word_decisions",
    fixtures: "tag-word-languages",
    fixture: "words.cha",
};

/// Guards: the preview lists, by line with each word's old and new marker and the reason, the
///   Turkish word that loses its `@s` and the two retraced Spanish words that get `@s:spa`
///   (undeclared, `@Languages` untouched), and the line left because its decided word is not
///   there, without touching the file; `--apply` then writes exactly the authored expected
///   transcript; and the same decisions run again over the changed bytes are refused by name,
///   exit 1, and change nothing.
/// Kind: journey
/// Not a type: which word a person decided is in which language lives in a decisions file
///   outside the program and names lines in bytes that may change; the claims are what lands
///   on disk and that only the digest compared at run time keeps stale decisions off.
/// State: [chatter-tag-word-languages-tests-state]
/// Concurrency: [chatter-primary-language-tests-isolation]
#[test]
fn preview_apply_then_stale_decisions_are_refused() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let source = fs::read_to_string(COMMAND.authored(COMMAND.fixture))?;
    let reason = "read in context";
    let workspace = Workspace::new(
        COMMAND,
        &source,
        &serde_json::json!([
            {"line": 7, "word": "yaparsa", "occurrence": 1, "language": "tur", "reason": reason},
            {"line": 8, "word": "a", "occurrence": 1, "language": "spa", "reason": reason},
            {"line": 8, "word": "quien", "occurrence": 1, "language": "spa", "reason": reason},
            {"line": 9, "word": "evet", "occurrence": 2, "language": "tur", "reason": reason},
        ]),
    )?;

    let preview = workspace.run(&harness, Mode::Preview)?;
    assert_success(&preview, "preview");
    let report = stdout_string(&preview);
    for expected in [
        "Would write the language of 3 word(s) on 2 line(s) in 1 file(s); left 1 line(s)",
        ":7: yaparsa: @s -> no marker (tur): read in context",
        ":8: a: @s -> @s:spa (spa): read in context; quien: @s -> @s:spa (spa): read in context",
        ":9: left, NOTHING written on this line: evet (occurrence 2): no such word",
    ] {
        assert!(report.contains(expected), "{expected}\n{report}");
    }
    assert_eq!(workspace.read()?, source, "preview writes nothing");

    let applied = workspace.run(&harness, Mode::Apply)?;
    assert_success(&applied, "applied");
    assert!(
        stdout_string(&applied).contains("Wrote the language of 3 word(s)"),
        "{}",
        combined_output(&applied)
    );
    let expected = fs::read_to_string(COMMAND.authored("words-expected.cha"))?;
    assert_eq!(workspace.read()?, expected);

    let stale = workspace.run(&harness, Mode::Apply)?;
    assert_eq!(stale.status.code(), Some(1), "{}", combined_output(&stale));
    let report = stdout_string(&stale);
    assert!(report.contains("REFUSED 1 file(s)"), "{report}");
    assert!(
        report.contains("not in the decisions file as it is now"),
        "{report}"
    );
    assert_eq!(workspace.read()?, expected, "refused file unchanged");
    Ok(())
}
