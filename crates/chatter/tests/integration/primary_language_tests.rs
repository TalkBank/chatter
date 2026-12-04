//! `chatter experimental transform primary-language`: preview, publication and
//! refusal through the real binary, over the authored fixtures in
//! `test-fixtures/primary-language/`.

use crate::common::{
    CliHarness, assert_success, combined_output, reference_fixture, stdout_string,
};
use std::{fs, path::PathBuf, process::Output};
use talkbank_parser_tests::test_error::TestError;

// Test state chatter-primary-language-tests-state: one isolated CliHarness and one owned temporary
// directory holding copies of the authored fixtures; each native child edits only those copies,
// which are read back from disk after it completes. No network or live clock is required.

// Test concurrency chatter-primary-language-tests-isolation: each test owns its temporary
// directory and harness (isolated HOME and cache), and every child runs to completion before its
// files are read. No process-wide environment is mutated.

/// Whether the child only previews or publishes.
#[derive(Clone, Copy)]
enum Mode {
    Preview,
    Apply,
}

/// Copies of authored fixtures in a directory the test owns.
struct Workspace {
    directory: tempfile::TempDir,
}

impl Workspace {
    fn with(names: &[&str]) -> Result<Self, TestError> {
        let directory = tempfile::tempdir()?;
        for name in names {
            fs::copy(Self::authored(name), directory.path().join(name))?;
        }
        Ok(Self { directory })
    }

    fn authored(name: &str) -> PathBuf {
        reference_fixture(&format!("test-fixtures/primary-language/{name}"))
    }

    fn path(&self, name: &str) -> PathBuf {
        self.directory.path().join(name)
    }

    fn read(&self, name: &str) -> Result<String, TestError> {
        Ok(fs::read_to_string(self.path(name))?)
    }

    fn run(&self, harness: &CliHarness, mode: Mode, names: &[&str]) -> Result<Output, TestError> {
        let mut command = harness.chatter_cmd();
        command.args([
            "experimental",
            "transform",
            "primary-language",
            "--to",
            "deu",
        ]);
        match mode {
            Mode::Preview => {}
            Mode::Apply => {
                command.arg("--apply");
            }
        }
        for name in names {
            command.arg(self.path(name));
        }
        Ok(command.output()?)
    }
}

/// Guards: the preview reports the promotion, the removed precode and the
///   reinterpreted shortcut word without touching the file; `--apply` then writes
///   exactly the authored expected transcript, which `chatter validate`
///   accepts without the W780 warnings the source carried.
/// Kind: journey
/// Not a type: The claim spans argument parsing, in-place publication on a
///   real filesystem and a second process validating the published bytes; the
///   transform's types end at the model and cannot witness the file on disk.
/// State: [chatter-primary-language-tests-state]
/// Concurrency: [chatter-primary-language-tests-isolation]
#[test]
fn preview_then_apply_publishes_the_repaired_transcript() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let workspace = Workspace::with(&["reversed.cha"])?;
    let source = workspace.read("reversed.cha")?;

    let preview = workspace.run(&harness, Mode::Preview, &["reversed.cha"])?;
    assert_success(&preview, "preview");
    let report = stdout_string(&preview);
    assert!(
        report.contains(
            "Would make deu the primary language in 1 file(s): 1 [- deu] precode(s) removed; \
             1 word(s) marked by a bare @s now resolve to a different language."
        ),
        "{report}"
    );
    assert!(report.contains("should be regenerated"), "{report}");
    assert_eq!(
        workspace.read("reversed.cha")?,
        source,
        "preview writes nothing"
    );

    let applied = workspace.run(&harness, Mode::Apply, &["reversed.cha"])?;
    assert_success(&applied, "applied");
    assert!(
        stdout_string(&applied).contains("Made deu the primary language in 1 file(s)"),
        "{}",
        combined_output(&applied)
    );
    assert_eq!(
        workspace.read("reversed.cha")?,
        fs::read_to_string(Workspace::authored("reversed-expected.cha"))?
    );
    let validation = harness.run_validate(&workspace.path("reversed.cha"), &[])?;
    assert_success(&validation, "validation");
    Ok(())
}

/// Guards: in one run an already-primary file is an unchanged success and a
///   file not declaring `--to` is refused by name, both left byte for byte
///   unchanged even under `--apply`, and the refusal makes the run exit 1.
/// Kind: contract
/// Not a type: Exit status, the operator-facing report and the untouched
///   files on disk are process and filesystem effects observed after a real
///   child completes; the closed outcome and refusal enums stop at the model.
/// State: [chatter-primary-language-tests-state]
/// Concurrency: [chatter-primary-language-tests-isolation]
#[test]
fn already_primary_succeeds_and_undeclared_is_refused_unchanged() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let names = ["already-primary.cha", "undeclared.cha"];
    let workspace = Workspace::with(&names)?;

    let output = workspace.run(&harness, Mode::Apply, &names)?;
    assert_eq!(
        output.status.code(),
        Some(1),
        "{}",
        combined_output(&output)
    );
    let report = stdout_string(&output);
    assert!(
        report.contains("deu is already the primary language in 1 file(s), left unchanged."),
        "{report}"
    );
    assert!(report.contains("REFUSED 1 file(s)"), "{report}");
    assert!(
        report.contains("undeclared.cha: language `deu` is not declared in @Languages"),
        "{report}"
    );
    for name in names {
        assert_eq!(
            workspace.read(name)?,
            fs::read_to_string(Workspace::authored(name))?,
            "{name} unchanged"
        );
    }
    Ok(())
}
