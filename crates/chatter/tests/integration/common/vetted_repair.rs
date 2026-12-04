//! The workspace every evidence-driven command test runs in
//! (`drop-redundant-precodes --vetting`, `tag-languages --decisions`,
//! `tag-word-languages --decisions`, `reorder-languages --decisions`): a copy of one authored fixture and an
//! evidence file the test writes, in a directory the test owns, and the
//! command run over them.
//!
//! The evidence is written with the transform's own digest, standing in for
//! the process that writes it (`chatter-languages`, or a reader): what is
//! under test is what the command does with evidence, not how it was made.

use std::{fs, path::PathBuf, process::Output};

use talkbank_parser_tests::test_error::TestError;
use talkbank_transform::language_vetting::SourceDigest;

use super::{CliHarness, reference_fixture};

/// Whether the child only previews or publishes.
#[derive(Clone, Copy)]
pub enum Mode {
    Preview,
    Apply,
}

/// One vetted-repair command and the authored fixture it is run over.
pub struct Command {
    /// The `experimental transform` subcommand.
    pub name: &'static str,
    /// The flag naming the evidence file.
    pub flag: &'static str,
    /// The evidence record's `type`.
    pub record: &'static str,
    /// The directory under `test-fixtures/` holding the fixture.
    pub fixtures: &'static str,
    /// The fixture's file name.
    pub fixture: &'static str,
}

impl Command {
    /// An authored file of this command's fixture directory.
    pub fn authored(&self, name: &str) -> PathBuf {
        reference_fixture(&format!("test-fixtures/{}/{name}", self.fixtures))
    }
}

/// A copy of the fixture and an evidence file, in a directory the test owns.
pub struct Workspace {
    command: Command,
    directory: tempfile::TempDir,
}

impl Workspace {
    /// Copy the fixture and write one evidence record of `items`, judged on
    /// the bytes `judged`, then a summary record.
    pub fn new(
        command: Command,
        judged: &str,
        items: &serde_json::Value,
    ) -> Result<Self, TestError> {
        let mut fields = serde_json::Map::new();
        fields.insert("items".to_owned(), items.clone());
        Self::with_record(command, judged, fields)
    }

    /// Copy the fixture and write one evidence record judged on the bytes
    /// `judged`, whose own fields are `fields`, then a summary record.
    pub fn with_record(
        command: Command,
        judged: &str,
        fields: serde_json::Map<String, serde_json::Value>,
    ) -> Result<Self, TestError> {
        let directory = tempfile::tempdir()?;
        fs::copy(
            command.authored(command.fixture),
            directory.path().join(command.fixture),
        )?;
        let mut record = serde_json::Map::new();
        record.insert("type".to_owned(), command.record.into());
        record.insert("file".to_owned(), command.fixture.into());
        record.insert(
            "source".to_owned(),
            SourceDigest::of(judged).to_string().into(),
        );
        record.extend(fields);
        let record = serde_json::Value::Object(record);
        let summary = serde_json::json!({"type": "summary", "total_files": 1});
        fs::write(
            directory.path().join("evidence.jsonl"),
            format!("{record}\n{summary}\n"),
        )?;
        Ok(Self { command, directory })
    }

    /// The fixture's bytes as they are now.
    pub fn read(&self) -> Result<String, TestError> {
        Ok(fs::read_to_string(
            self.directory.path().join(self.command.fixture),
        )?)
    }

    /// Run the command over the copy.
    pub fn run(&self, harness: &CliHarness, mode: Mode) -> Result<Output, TestError> {
        let mut command = harness.chatter_cmd();
        command
            .args([
                "experimental",
                "transform",
                self.command.name,
                self.command.flag,
            ])
            .arg(self.directory.path().join("evidence.jsonl"));
        match mode {
            Mode::Preview => {}
            Mode::Apply => {
                command.arg("--apply");
            }
        }
        command.arg(self.directory.path().join(self.command.fixture));
        Ok(command.output()?)
    }
}
