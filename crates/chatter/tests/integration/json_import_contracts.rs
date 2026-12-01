//! One exported reference document drives the real JSON import outcomes.

use crate::common::{chatter_cmd, json_output::SuccessfulJson, reference_fixture};
use serde_json::{Map, Value};
use std::{fs, path::PathBuf, process::Output};
use talkbank_parser_tests::test_error::TestError;
use tempfile::TempDir;

const REFERENCE: &str = "corpus/reference/core/basic-conversation.cha";
const SOURCE: &str = include_str!("../../../../corpus/reference/core/basic-conversation.cha");

/// Only a completed successful native export can supply import candidates.
struct ExportedTranscript {
    workspace: TempDir,
    json: SuccessfulJson,
}

impl ExportedTranscript {
    fn export() -> Result<Self, TestError> {
        let json = SuccessfulJson::admit(
            chatter_cmd()
                .args(["convert", "to-json"])
                .arg(reference_fixture(REFERENCE))
                .output()?,
        )?;
        Ok(Self {
            workspace: tempfile::tempdir()?,
            json,
        })
    }

    /// Observe the object, line array and participant slot once, before editing.
    fn admit_edits(&self) -> Result<EditableExport<'_>, TestError> {
        let failure =
            || TestError::Failure("export lacks its reference participant declaration".into());
        let object = self.json.value().as_object().ok_or_else(failure)?;
        let lines = object
            .get("lines")
            .and_then(Value::as_array)
            .ok_or_else(failure)?;
        let participant = lines
            .iter()
            .position(|line| line["header"]["type"] == "participants")
            .ok_or_else(failure)?;
        let comment = lines
            .iter()
            .enumerate()
            .find_map(|(line, value)| {
                (value["header"]["type"] == "comment").then(|| {
                    value
                        .pointer("/header/content/segments/0/text")
                        .and_then(Value::as_str)
                        .map(|text| CommentTextSlot { line, text })
                })?
            })
            .ok_or_else(|| TestError::Failure("export lacks its reference comment text".into()))?;
        Ok(EditableExport {
            export: self,
            envelope: JsonEnvelope(
                object
                    .iter()
                    .filter(|(key, _)| key.as_str() != "lines")
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect(),
            ),
            lines,
            participant: ParticipantSlot(participant),
            comment,
        })
    }
}

/// These borrowed fields retain their exact successful export and workspace.
struct EditableExport<'export> {
    export: &'export ExportedTranscript,
    envelope: JsonEnvelope,
    lines: &'export [Value],
    participant: ParticipantSlot,
    comment: CommentTextSlot<'export>,
}

/// Metadata without lines; candidate encoding never clones a line array it will replace.
struct JsonEnvelope(Map<String, Value>);

/// A participant line selected from this immutable export before candidate edits.
struct ParticipantSlot(usize);

/// A comment and its text selected together from the successful export.
struct CommentTextSlot<'export> {
    line: usize,
    text: &'export str,
}

#[derive(Clone, Copy, Debug)]
enum ImportCase {
    Canonical,
    Malformed,
    MissingParticipants,
    ForbiddenControl,
    UnknownRootField(ExtraRootField),
    Recorded(RecordedFault),
}

#[derive(Clone, Copy, Debug)]
enum ExtraRootField {
    ParticipantCache,
    Recovery,
}

impl ExtraRootField {
    const fn key(self) -> &'static str {
        match self {
            Self::ParticipantCache => "participants",
            Self::Recovery => "recovered",
        }
    }

    fn value(self) -> Value {
        match self {
            Self::ParticipantCache => serde_json::json!({"CHI": {"role": "Target_Child"}}),
            Self::Recovery => serde_json::json!("tool_failure"),
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum RecordedFault {
    Tool,
    Transcript,
}

impl RecordedFault {
    const fn wire(self) -> &'static str {
        match self {
            Self::Tool => "tool_failure",
            Self::Transcript => "unplaced_error",
        }
    }
}

impl EditableExport<'_> {
    fn prepare(&mut self, case: ImportCase) -> Result<PreparedImport<'_>, TestError> {
        let bytes = match case {
            ImportCase::Canonical => self.export.json.stdout().to_vec(),
            ImportCase::Malformed => b"{ invalid json ".to_vec(),
            ImportCase::MissingParticipants => {
                let mut lines = self.lines.to_vec();
                lines.remove(self.participant.0);
                self.encode(lines)?
            }
            ImportCase::ForbiddenControl => {
                let mut lines = self.lines.to_vec();
                let text = lines[self.comment.line]
                    .pointer_mut("/header/content/segments/0/text")
                    .ok_or_else(|| {
                        TestError::Failure("selected comment text disappeared".into())
                    })?;
                *text = Value::String(format!("{}\u{0007}", self.comment.text));
                self.encode(lines)?
            }
            ImportCase::UnknownRootField(extra) => {
                let mut document = self.envelope.0.clone();
                document.insert(extra.key().into(), extra.value());
                serde_json::to_vec(&document)?
            }
            ImportCase::Recorded(fault) => {
                let mut lines = self.lines.to_vec();
                lines.insert(
                    1,
                    serde_json::json!({"line_type": "record", "recovered": fault.wire()}),
                );
                self.encode(lines)?
            }
        };
        Ok(PreparedImport {
            export: self.export,
            case,
            bytes,
        })
    }

    fn encode(&self, lines: Vec<Value>) -> Result<Vec<u8>, TestError> {
        let mut document = self.envelope.0.clone();
        document.insert("lines".into(), Value::Array(lines));
        Ok(serde_json::to_vec(&document)?)
    }
}

/// Candidate bytes and producing export retain the exclusive fixture loan through execution.
struct PreparedImport<'export> {
    export: &'export ExportedTranscript,
    case: ImportCase,
    bytes: Vec<u8>,
}

impl<'export> PreparedImport<'export> {
    fn run(self) -> Result<CompletedImport<'export>, TestError> {
        let directory = self.export.workspace.path();
        // The mutable preparation loan prevents another candidate from reusing this input slot
        // until its completed observation has been consumed.
        let input = directory.join("input.json");
        let destination = directory.join(format!("{:?}.cha", self.case));
        fs::write(&input, &self.bytes)?;
        let output = chatter_cmd()
            .args(["convert", "from-json"])
            .arg(input)
            .arg("--output")
            .arg(&destination)
            .output()?;
        Ok(CompletedImport {
            candidate: self,
            output,
            destination,
        })
    }
}

struct CompletedImport<'export> {
    candidate: PreparedImport<'export>,
    output: Output,
    destination: PathBuf,
}

/// Fixture expectations describe the wire contract independently of the implementation.
enum Expectation {
    Artifact,
    Refusal {
        status: RefusalStatus,
        output: RefusalOutput,
    },
}

#[derive(Clone, Copy)]
#[repr(i32)]
enum RefusalStatus {
    Input = 1,
    Tool = 3,
}

enum RefusalOutput {
    InvalidRecord(&'static str),
    Stderr(&'static str),
}

impl ImportCase {
    const fn expectation(self) -> Expectation {
        match self {
            Self::Canonical => Expectation::Artifact,
            Self::Malformed => Expectation::Refusal {
                status: RefusalStatus::Input,
                output: RefusalOutput::Stderr("JSON"),
            },
            Self::MissingParticipants => Expectation::Refusal {
                status: RefusalStatus::Input,
                output: RefusalOutput::InvalidRecord("E504"),
            },
            Self::ForbiddenControl => Expectation::Refusal {
                status: RefusalStatus::Input,
                output: RefusalOutput::InvalidRecord("E315"),
            },
            Self::UnknownRootField(field) => Expectation::Refusal {
                status: RefusalStatus::Input,
                output: RefusalOutput::Stderr(field.key()),
            },
            Self::Recorded(RecordedFault::Tool) => Expectation::Refusal {
                status: RefusalStatus::Tool,
                output: RefusalOutput::Stderr("the tool failed while parsing"),
            },
            Self::Recorded(RecordedFault::Transcript) => Expectation::Refusal {
                status: RefusalStatus::Input,
                output: RefusalOutput::Stderr("must be fixed in the CHAT source"),
            },
        }
    }
}

impl CompletedImport<'_> {
    fn verify(self) -> Result<(), TestError> {
        let case = self.candidate.case;
        match case.expectation() {
            Expectation::Artifact => {
                assert_eq!(
                    self.output.status.code(),
                    Some(0),
                    "{case:?}: {}",
                    String::from_utf8_lossy(&self.output.stderr)
                );
                assert_eq!(fs::read_to_string(self.destination)?, SOURCE);
                assert!(self.output.stdout.is_empty());
            }
            Expectation::Refusal { status, output } => {
                assert_eq!(self.output.status.code(), Some(status as i32), "{case:?}");
                assert!(!self.destination.exists(), "{case:?}: no CHAT artifact");
                match output {
                    RefusalOutput::InvalidRecord(expected_code) => {
                        let record: Value = serde_json::from_slice(&self.output.stdout)?;
                        assert_eq!(record["type"], "file");
                        assert_eq!(record["status"], "invalid");
                        assert!(
                            record["errors"].as_array().is_some_and(|errors| errors
                                .iter()
                                .any(|error| error["code"] == expected_code)),
                            "{record}"
                        );
                    }
                    RefusalOutput::Stderr(says) => {
                        assert!(self.output.stdout.is_empty(), "{case:?}: no CHAT stdout");
                        let stderr = String::from_utf8_lossy(&self.output.stderr);
                        assert!(stderr.contains(says), "{case:?}: {stderr}");
                    }
                }
            }
        }
        Ok(())
    }
}

/// Guards: a canonical export imports without changing CHAT; malformed JSON, missing participants
/// and a forbidden control injected into comment text exit 1, recorded tool failures exit 3, and
/// every refusal publishes no CHAT. Extra root keys are unreadable input, including keys
/// that previously held a participant cache or a file-level record. The control checks
/// source-free lexical validation.
/// Kind: journey
/// Not a type: SuccessfulJson admits the export; EditableExport admits line shape and participant
/// selection once, and PreparedImport consumes source-bound bytes into CompletedImport. Arbitrary
/// external JSON can alter written text; complete document validation must inspect the resulting
/// CHAT. The real executable must still choose its status and withhold the destination.
/// State: one authored reference, one completed export, one TempDir and eight real import children.
/// The same native export drives every semantic edit; no production data, network or fake parser.
/// Concurrency: private paths and the shared isolated CLI test cache; no parent environment edits.
#[test]
fn exported_reference_drives_json_import_outcomes() -> Result<(), TestError> {
    let exported = ExportedTranscript::export()?;
    let mut edits = exported.admit_edits()?;
    for case in [
        ImportCase::Canonical,
        ImportCase::Malformed,
        ImportCase::MissingParticipants,
        ImportCase::ForbiddenControl,
        ImportCase::UnknownRootField(ExtraRootField::ParticipantCache),
        ImportCase::UnknownRootField(ExtraRootField::Recovery),
        ImportCase::Recorded(RecordedFault::Tool),
        ImportCase::Recorded(RecordedFault::Transcript),
    ] {
        edits.prepare(case)?.run()?.verify()?;
    }
    Ok(())
}
