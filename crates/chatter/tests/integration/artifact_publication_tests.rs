//! Real artifact writers replace a destination name without truncating aliases.

use crate::common::CliHarness;
use std::{fs, process::Command};

#[derive(Clone, Copy, Debug)]
enum Artifact {
    New,
    ToJson,
    FromJson,
    DirectoryJson,
    Redacted,
    Speakers,
    Rediarized,
}

const ARTIFACTS: [Artifact; 7] = [
    Artifact::New,
    Artifact::ToJson,
    Artifact::FromJson,
    Artifact::DirectoryJson,
    Artifact::Redacted,
    Artifact::Speakers,
    Artifact::Rediarized,
];

trait WordField {
    const REFERENCE: &'static str;
    const KEY: &'static str;
}

struct FormField;
struct PosField;

impl WordField for FormField {
    const REFERENCE: &'static str = "corpus/reference/content/words-special-forms.cha";
    const KEY: &'static str = "form_type";
}

impl WordField for PosField {
    const REFERENCE: &'static str = "corpus/reference/word/pos-hint-vocabulary.cha";
    const KEY: &'static str = "part_of_speech";
}

/// The actual successful export and its selected word field remain one owner.
/// Field admission performs discovery once, before exposing specialized edits.
struct WordSeed<Field> {
    json: crate::common::json_output::SuccessfulJson,
    line: usize,
    field: std::marker::PhantomData<Field>,
}

impl<Field: WordField> WordSeed<Field> {
    fn load() -> Self {
        let output = crate::common::chatter_cmd()
            .args(["convert", "to-json"])
            .arg(crate::common::reference_fixture(Field::REFERENCE))
            .output()
            .expect("export authored reference");
        let json = crate::common::json_output::SuccessfulJson::admit(output)
            .expect("completed canonical JSON export");
        let line = json.value()["lines"]
            .as_array()
            .expect("line array")
            .iter()
            .position(|line| {
                line.pointer("/main/content/content/0")
                    .and_then(|word| word.get(Field::KEY))
                    .and_then(serde_json::Value::as_str)
                    .is_some()
            })
            .expect("authored string-valued word field");
        Self {
            json,
            line,
            field: std::marker::PhantomData,
        }
    }

    fn selected_word<'value>(
        &self,
        value: &'value mut serde_json::Value,
    ) -> &'value mut serde_json::Value {
        &mut value["lines"][self.line]["main"]["content"]["content"][0]
    }
}

fn forms() -> &'static WordSeed<FormField> {
    static SEED: std::sync::OnceLock<WordSeed<FormField>> = std::sync::OnceLock::new();
    SEED.get_or_init(WordSeed::load)
}

fn pos_hints() -> &'static WordSeed<PosField> {
    static SEED: std::sync::OnceLock<WordSeed<PosField>> = std::sync::OnceLock::new();
    SEED.get_or_init(WordSeed::load)
}

enum WordFailure {
    CustomLabel,
    PosHint,
    ConflictingSuffix,
}

impl WordFailure {
    fn message(&self) -> &'static str {
        match self {
            Self::CustomLabel => "custom form label",
            Self::PosHint => "word POS tag",
            Self::ConflictingSuffix => "only one '@' suffix",
        }
    }
}

/// Modified raw JSON carries the actual producing seed and its mutation family.
/// No admitted CHAT model is fabricated for a negative wire observation.
struct ImportProbe<'seed, Field> {
    _seed: &'seed WordSeed<Field>,
    wire: serde_json::Value,
    failure: WordFailure,
}

impl WordSeed<FormField> {
    fn invalid_label(&self, label: &str) -> ImportProbe<'_, FormField> {
        let mut wire = self.json.value().clone();
        self.selected_word(&mut wire)["form_type"] = serde_json::json!({ "z": label });
        ImportProbe {
            _seed: self,
            wire,
            failure: WordFailure::CustomLabel,
        }
    }

    fn conflicting_suffix(&self) -> ImportProbe<'_, FormField> {
        let mut wire = self.json.value().clone();
        self.selected_word(&mut wire)["lang"] =
            serde_json::json!({"type": "explicit", "code": "eng"});
        ImportProbe {
            _seed: self,
            wire,
            failure: WordFailure::ConflictingSuffix,
        }
    }
}

impl WordSeed<PosField> {
    fn invalid_hint(&self, hint: &str) -> ImportProbe<'_, PosField> {
        let mut wire = self.json.value().clone();
        self.selected_word(&mut wire)["part_of_speech"] = serde_json::json!(hint);
        ImportProbe {
            _seed: self,
            wire,
            failure: WordFailure::PosHint,
        }
    }
}

impl<Field: WordField> ImportProbe<'_, Field> {
    fn assert_refused(self) {
        let harness = CliHarness::new().expect("isolated import command");
        let root = tempfile::tempdir().expect("import directory");
        let input = root.path().join("input.json");
        let destination = root.path().join("output.cha");
        fs::write(
            &input,
            serde_json::to_vec(&self.wire).expect("modified wire bytes"),
        )
        .expect("wire input");
        fs::write(&destination, b"retained destination bytes").expect("existing output");
        let output = harness
            .streaming_command()
            .args(["convert", "from-json"])
            .arg(&input)
            .arg("--output")
            .arg(&destination)
            .output()
            .expect("native import");
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains(self.failure.message()));
        assert_eq!(
            fs::read(destination).unwrap(),
            b"retained destination bytes"
        );
    }
}

// Test concurrency chatter-artifact-publication-tests-isolation: immutable OnceLock seeds
// initialize at most once per concrete marker. Each synchronous child has an independently owned
// harness and temporary files. No parent environment is mutated.

/// Guards: Custom form import refuses malformed labels before publication
/// Kind: contract
/// Not a type: Private WordSeed<Field> owns an actual successful export and discovers its
///   marker-specific word once. Only that marker exposes its corresponding raw-wire mutation, whose
///   ImportProbe retains the producing seed. Nested FormLabel WordPosTag and WordSuffix
///   constructors already reject malformed scalar bytes and conflicting suffixes.  One actual
///   exported word with a spaced raw label must propagate serde refusal through the real CLI with
///   status one empty stdout and unchanged destination bytes.
/// State: One marker-specific immutable native export is shared with the suffix-conflict contract.
///   This probe owns a separate command environment JSON file and protected destination.
/// Concurrency: [chatter-artifact-publication-tests-isolation]
#[test]
fn invalid_custom_form_json_refuses_chat_publication_without_touching_the_destination() {
    forms().invalid_label("two words").assert_refused();
}

/// Guards: POS hint import refuses syntax bytes before publication
/// Kind: contract
/// Not a type: Private WordSeed<Field> owns an actual successful export and discovers its
///   marker-specific word once. Only that marker exposes its corresponding raw-wire mutation, whose
///   ImportProbe retains the producing seed. Nested FormLabel WordPosTag and WordSuffix
///   constructors already reject malformed scalar bytes and conflicting suffixes.  One actual
///   exported word with a tabbed raw POS hint must propagate its nested constructor refusal through
///   the CLI without producing CHAT or touching the destination.
/// State: The immutable POS export is initialized once. This probe owns its child environment raw
///   JSON file and protected destination. Lower constructor contracts cover the complete scalar
///   byte matrix.
/// Concurrency: [chatter-artifact-publication-tests-isolation]
#[test]
fn invalid_pos_hint_json_refuses_chat_publication_without_touching_the_destination() {
    pos_hints().invalid_hint("n\tv").assert_refused();
}

/// Guards: Conflicting suffix import preserves the existing CHAT destination
/// Kind: contract
/// Not a type: Private WordSeed<Field> owns an actual successful export and discovers its
///   marker-specific word once. Only that marker exposes its corresponding raw-wire mutation, whose
///   ImportProbe retains the producing seed. Nested FormLabel WordPosTag and WordSuffix
///   constructors already reject malformed scalar bytes and conflicting suffixes.  A raw exported
///   form-bearing word with an added language marker must fail the real wire-to-model conversion
///   and leave the existing destination exactly intact.
/// State: The form export is shared read-only with the custom-label probe. The conflicting raw wire
///   command environment and existing destination belong exclusively to this probe.
/// Concurrency: [chatter-artifact-publication-tests-isolation]
#[test]
fn conflicting_word_suffix_json_refuses_chat_publication_without_touching_the_destination() {
    forms().conflicting_suffix().assert_refused();
}

const PREVIOUS: &[u8] = b"previous artifact";

/// One reusable native world moves through preparation, completion and checks.
struct ArtifactFixture {
    harness: CliHarness,
    directory: tempfile::TempDir,
}

enum ProbeKind {
    HardLink,
    #[cfg(unix)]
    WriteLimit,
}

enum ProbeState {
    HardLink {
        sibling: std::path::PathBuf,
    },
    #[cfg(unix)]
    WriteLimited,
}

struct PreparedArtifact {
    fixture: ArtifactFixture,
    artifact: Artifact,
    state: ProbeState,
    command: Command,
}

struct ObservedArtifact {
    fixture: ArtifactFixture,
    artifact: Artifact,
    state: ProbeState,
    output: std::process::Output,
}

impl ArtifactFixture {
    fn new() -> Self {
        let harness = CliHarness::new().unwrap();
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        fs::create_dir(root.join("inputs")).unwrap();
        fs::create_dir(root.join("outputs")).unwrap();
        fs::write(
            root.join("inputs/media-bullets.cha"),
            include_str!("../../../../corpus/reference/content/media-bullets.cha"),
        )
        .unwrap();
        fs::write(
            root.join("turns.json"),
            r#"{"turns":[{"track":"PAR0","start_ms":0,"end_ms":6000000}]}"#,
        )
        .unwrap();
        harness
            .chatter_cmd()
            .args(["convert", "to-json"])
            .arg(root.join("inputs/media-bullets.cha"))
            .arg("-o")
            .arg(root.join("input.json"))
            .assert()
            .success();
        Self { harness, directory }
    }

    fn command(&self, artifact: Artifact) -> Command {
        let root = self.directory.path();
        let harness = &self.harness;
        let mut command = harness.streaming_command();
        let input = root.join("inputs/media-bullets.cha");
        match artifact {
            Artifact::New => {
                command.arg("new");
            }
            Artifact::ToJson => {
                command.args(["convert", "to-json"]).arg(&input);
            }
            Artifact::FromJson => {
                command
                    .args(["convert", "from-json"])
                    .arg(root.join("input.json"));
            }
            Artifact::DirectoryJson => {
                command
                    .args(["convert", "to-json"])
                    .arg(root.join("inputs"))
                    .arg("--output-dir")
                    .arg(root.join("outputs"))
                    .arg("--rebuild");
                return command;
            }
            Artifact::Redacted => {
                command
                    .args(["experimental", "transform", "redact"])
                    .arg(&input);
            }
            Artifact::Speakers => {
                command
                    .args(["experimental", "speakers", "map"])
                    .arg(&input)
                    .args(["--mapping", "CHI=INV:Investigator"]);
            }
            Artifact::Rediarized => {
                command
                    .args(["experimental", "speakers", "rediarize"])
                    .arg(&input)
                    .arg("--turns")
                    .arg(root.join("turns.json"));
            }
        }
        command
            .arg("-o")
            .arg(root.join("outputs/media-bullets.json"));
        command
    }

    fn output(&self) -> std::path::PathBuf {
        self.directory.path().join("outputs/media-bullets.json")
    }

    // Reason: POSIX terminal and process FFI (openpty, termios, pre_exec) has no safe std wrapper.
    #[allow(unsafe_code)]
    fn prepare(self, artifact: Artifact, kind: ProbeKind) -> PreparedArtifact {
        let output = self.output();
        fs::write(&output, PREVIOUS).unwrap();
        let command = self.command(artifact);
        let (command, state) = match kind {
            ProbeKind::HardLink => {
                let sibling = self.directory.path().join("retained");
                fs::hard_link(output, &sibling).unwrap();
                (command, ProbeState::HardLink { sibling })
            }
            #[cfg(unix)]
            ProbeKind::WriteLimit => {
                use std::os::unix::process::CommandExt;
                let mut command = command;
                // SAFETY: only async-signal-safe libc calls occur before exec.
                unsafe {
                    command.pre_exec(|| {
                        libc::signal(libc::SIGXFSZ, libc::SIG_IGN);
                        let limit = libc::rlimit {
                            rlim_cur: 0,
                            rlim_max: 0,
                        };
                        if libc::setrlimit(libc::RLIMIT_FSIZE, &limit) != 0 {
                            return Err(std::io::Error::last_os_error());
                        }
                        Ok(())
                    });
                }
                (command, ProbeState::WriteLimited)
            }
        };
        PreparedArtifact {
            fixture: self,
            artifact,
            state,
            command,
        }
    }
}

impl PreparedArtifact {
    fn observe(mut self) -> ObservedArtifact {
        let output = self.command.output().unwrap();
        ObservedArtifact {
            fixture: self.fixture,
            artifact: self.artifact,
            state: self.state,
            output,
        }
    }
}

impl ObservedArtifact {
    fn qualify(self) -> ArtifactFixture {
        let path = self.fixture.output();
        match self.state {
            ProbeState::HardLink { sibling } => {
                assert!(
                    self.output.status.success(),
                    "{:?}: {:?}",
                    self.artifact,
                    self.output
                );
                assert_ne!(fs::read(&path).unwrap(), PREVIOUS);
                assert_eq!(fs::read(&sibling).unwrap(), PREVIOUS, "{:?}", self.artifact);
                // Only the published output remains: no stage beside it.
                assert_eq!(
                    fs::read_dir(self.fixture.directory.path().join("outputs"))
                        .unwrap()
                        .count(),
                    1,
                    "{:?}",
                    self.artifact
                );
                fs::remove_file(sibling).unwrap();
            }
            #[cfg(unix)]
            ProbeState::WriteLimited => {
                assert_eq!(
                    self.output.status.code(),
                    Some(1),
                    "{:?}: {:?}",
                    self.artifact,
                    self.output
                );
                assert_eq!(fs::read(path).unwrap(), PREVIOUS, "{:?}", self.artifact);
                assert_eq!(
                    fs::read_dir(self.fixture.directory.path().join("outputs"))
                        .unwrap()
                        .count(),
                    1
                );
            }
        }
        self.fixture
    }
}

/// Guards: Every native artifact writer replaces its destination without truncating sibling
///   aliases, and leaves no stage beside it
/// Kind: contract
/// Not a type: ArtifactFixture consumes into PreparedArtifact with its exact child command target
///   and closed fault state. Observation consumes that owner into ObservedArtifact. Only completed
///   native qualification returns the fixture for reuse. A hardlink path belongs only to its
///   hardlink state.  Seven actual command routes must publish changed bytes while the previous
///   hardlink inode retains its original bytes. Model construction cannot establish native rename
///   and inode semantics.
/// State: One isolated harness and directory own the committed media reference exported JSON turn
///   bytes output and hardlink. Each of seven commands consumes the world and returns it only after
///   publication readback and link cleanup.
/// Concurrency: The single world is moved serially through the seven commands. Each test owns its
///   directory and child environment. No output or link can be reused before prior qualification.
#[test]
fn artifact_publication_preserves_existing_hard_link_siblings() {
    let mut fixture = ArtifactFixture::new();
    for artifact in ARTIFACTS {
        fixture = fixture
            .prepare(artifact, ProbeKind::HardLink)
            .observe()
            .qualify();
    }
}

#[cfg(unix)]
/// Guards: Every native artifact writer preserves destinations after kernel write refusal
/// Kind: contract
/// Not a type: ArtifactFixture consumes into PreparedArtifact with its exact child command target
///   and closed fault state. Observation consumes that owner into ObservedArtifact. Only completed
///   native qualification returns the fixture for reuse. A hardlink path belongs only to its
///   hardlink state.  Seven real Unix command routes run with child-only RLIMIT_FSIZE zero and
///   SIGXFSZ ignored. Actual status one destination preservation and absent stage files remain
///   kernel and filesystem effects.
/// State: One isolated harness and directory own reference CHAT exported JSON turns and protected
///   output. Each child alone receives the file-size limit. Directory enumeration observes actual
///   stage cleanup.
/// Concurrency: The consuming world serializes all seven child completions and cleanup checks.
///   Limits and signal dispositions are installed only in each child through pre_exec. The parent
///   and concurrent test worlds are unchanged.
#[test]
fn artifact_write_failure_preserves_destination_and_removes_stage() {
    let mut fixture = ArtifactFixture::new();
    for artifact in ARTIFACTS {
        fixture = fixture
            .prepare(artifact, ProbeKind::WriteLimit)
            .observe()
            .qualify();
    }
}
