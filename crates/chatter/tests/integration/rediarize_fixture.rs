//! Source-derived timing controls and consuming native command observations.

use crate::common::{CliHarness, reference_fixture};
use std::{borrow::Cow, fs, path::PathBuf, process::Output, sync::OnceLock};
use talkbank_model::ErrorFreeChatFile;
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::test_error::{ParseProductTestExt, TestError};

struct TimedControl {
    source: String,
}

fn replace_at_anchor(source: &str, old: &str, new: &str) -> String {
    let (before, after) = source.split_once(old).expect("authored timing anchor");
    format!("{before}{new}{after}")
}

fn timed_control() -> &'static TimedControl {
    static CONTROL: OnceLock<TimedControl> = OnceLock::new();
    CONTROL.get_or_init(|| {
        let source = fs::read_to_string(reference_fixture(
            "corpus/reference/content/media-bullets.cha",
        ))
        .expect("authored timed reference");
        let parser = TreeSitterParser::new().expect("native parser");
        let original = parser.parse_chat_file(&source).expect_valid();
        let mapping = talkbank_transform::speaker_id::parse_mapping_spec(
            "CHI=PAR0:Participant,MOT=PAR1:Participant",
        )
        .expect("explicit anonymous-track control");
        let mapped = talkbank_transform::speaker_id::apply_mapping_chat(&original, &mapping)
            .expect("source-derived speaker mapping");
        let first = replace_at_anchor(&mapped, "2041689_2042652", "0_1000");
        let second = replace_at_anchor(&first, "5041689_5042652", "1000_2000");
        let body = second
            .strip_suffix("@End\n")
            .expect("terminal authored End");
        let donor = fs::read_to_string(reference_fixture(
            "corpus/reference/core/basic-conversation.cha",
        ))
        .expect("independent authored utterance source");
        let content = donor
            .lines()
            .find_map(|line| line.strip_prefix("*CHI:\t"))
            .expect("authored child utterance anchor");
        let source = format!("{body}*PAR1:\t{content} \u{15}2000_3000\u{15}\n@End\n");
        let syntax = ErrorFreeChatFile::admit(parser.parse_chat_file(&source))
            .expect("derived timing syntax");
        let mut turns = syntax.utterances();
        for expected in ["PAR0", "PAR1", "PAR1"] {
            assert_eq!(
                turns
                    .next()
                    .expect("three source-derived turns")
                    .main
                    .speaker
                    .as_str(),
                expected
            );
        }
        assert!(turns.next().is_none());
        TimedControl { source }
    })
}

pub(super) struct NoSummary;
pub(super) struct WithSummary {
    path: PathBuf,
}

mod sealed {
    pub trait Summary {}
}
impl sealed::Summary for NoSummary {}
impl sealed::Summary for WithSummary {}

pub(super) trait SummaryPlan: sealed::Summary {
    fn configure(&self, command: &mut std::process::Command);
}
impl SummaryPlan for NoSummary {
    fn configure(&self, _command: &mut std::process::Command) {}
}
impl SummaryPlan for WithSummary {
    fn configure(&self, command: &mut std::process::Command) {
        command.arg("--summary-json").arg(&self.path);
    }
}

enum ChatDestination {
    Stdout,
    File(PathBuf),
}

pub(super) struct Request<'adapter, Summary> {
    harness: &'adapter CliHarness,
    directory: tempfile::TempDir,
    source: &'static str,
    turns: Cow<'static, str>,
    chat: ChatDestination,
    summary: Summary,
    contested: Option<&'static str>,
}

/// The input file, named after the media the timed controls declare.
const INPUT: &str = "media-bullets.cha";
/// The `-o` destination, beside it under the same name.
pub(super) const OUTPUT: &str = "out/media-bullets.cha";

fn prepare<'adapter>(
    harness: &'adapter CliHarness,
    source: &'static str,
    turns: impl Into<Cow<'static, str>>,
) -> Result<Request<'adapter, NoSummary>, TestError> {
    let directory = tempfile::tempdir()?;
    let turns = turns.into();
    // Both files are named after the timed reference's media, since the
    // rewritten transcript is validated under the name of the file written
    // (and the input's when it goes to stdout).
    fs::write(directory.path().join(INPUT), source)?;
    fs::write(directory.path().join("turns.json"), turns.as_bytes())?;
    fs::create_dir(directory.path().join("out"))?;
    let chat = ChatDestination::File(directory.path().join(OUTPUT));
    Ok(Request {
        harness,
        directory,
        source,
        turns,
        chat,
        summary: NoSummary,
        contested: None,
    })
}

pub(super) fn undercounted(
    harness: &CliHarness,
    turns: impl Into<Cow<'static, str>>,
) -> Result<Request<'_, NoSummary>, TestError> {
    prepare(harness, &timed_control().source, turns)
}

pub(super) fn media(
    harness: &CliHarness,
    turns: impl Into<Cow<'static, str>>,
) -> Result<Request<'_, NoSummary>, TestError> {
    prepare(
        harness,
        include_str!("../../../../corpus/reference/content/media-bullets.cha"),
        turns,
    )
}

pub(super) fn basic(harness: &CliHarness) -> Result<Request<'_, NoSummary>, TestError> {
    prepare(
        harness,
        include_str!("../../../../corpus/reference/core/basic-conversation.cha"),
        r#"{"turns":[]}"#,
    )
}

impl<Summary> Request<'_, Summary> {
    pub(super) fn path(&self, name: &str) -> PathBuf {
        self.directory.path().join(name)
    }
    pub(super) fn input(&self) -> PathBuf {
        self.path(INPUT)
    }
    pub(super) fn turns(&self) -> PathBuf {
        self.path("turns.json")
    }

    pub(super) fn chat_to(mut self, path: PathBuf) -> Self {
        self.chat = ChatDestination::File(path);
        self
    }
    pub(super) fn stdout(mut self) -> Self {
        self.chat = ChatDestination::Stdout;
        self
    }
    pub(super) fn contested(mut self, threshold: &'static str) -> Self {
        self.contested = Some(threshold);
        self
    }
}

impl<'adapter> Request<'adapter, NoSummary> {
    pub(super) fn summary(self, path: PathBuf) -> Request<'adapter, WithSummary> {
        Request {
            harness: self.harness,
            directory: self.directory,
            source: self.source,
            turns: self.turns,
            chat: self.chat,
            summary: WithSummary { path },
            contested: self.contested,
        }
    }
}

pub(super) struct Observed<'adapter, Summary> {
    request: Request<'adapter, Summary>,
    output: Output,
}

pub(super) struct Published<'adapter, Summary>(Observed<'adapter, Summary>);
pub(super) struct Refused<'adapter, Summary>(Observed<'adapter, Summary>);

impl<'adapter, Summary: SummaryPlan> Request<'adapter, Summary> {
    pub(super) fn run(self) -> Result<Observed<'adapter, Summary>, TestError> {
        let mut command = self.harness.streaming_command();
        command
            .args(["experimental", "speakers", "rediarize"])
            .arg(self.input())
            .arg("--turns")
            .arg(self.turns());
        match &self.chat {
            ChatDestination::Stdout => {}
            ChatDestination::File(path) => {
                command.arg("-o").arg(path);
            }
        }
        self.summary.configure(&mut command);
        if let Some(threshold) = self.contested {
            command.args(["--contested-at", threshold]);
        }
        let output = command.output()?;
        Ok(Observed {
            request: self,
            output,
        })
    }
}

impl<'adapter, Summary> Observed<'adapter, Summary> {
    fn qualify(self, status: i32) -> Self {
        assert_eq!(self.output.status.code(), Some(status), "{:?}", self.output);
        assert_eq!(
            fs::read_to_string(self.request.input()).expect("source readback"),
            self.request.source
        );
        assert_eq!(
            fs::read_to_string(self.request.turns()).expect("turns readback"),
            self.request.turns
        );
        self
    }
    pub(super) fn success(self) -> Published<'adapter, Summary> {
        Published(self.qualify(0))
    }
    pub(super) fn input_refusal(self) -> Refused<'adapter, Summary> {
        Refused::admit(self.qualify(1))
    }
    pub(super) fn precondition_refusal(self) -> Refused<'adapter, Summary> {
        Refused::admit(self.qualify(2))
    }
}

impl<Summary> Published<'_, Summary> {
    pub(super) fn chat(&self) -> Cow<'_, str> {
        match &self.0.request.chat {
            ChatDestination::Stdout => {
                Cow::Borrowed(std::str::from_utf8(&self.0.output.stdout).expect("CHAT UTF-8"))
            }
            ChatDestination::File(path) => {
                Cow::Owned(fs::read_to_string(path).expect("published CHAT"))
            }
        }
    }
    pub(super) fn stderr(&self) -> Cow<'_, str> {
        String::from_utf8_lossy(&self.0.output.stderr)
    }
}
impl Published<'_, WithSummary> {
    pub(super) fn summary(&self) -> serde_json::Value {
        serde_json::from_slice(&fs::read(&self.0.request.summary.path).expect("published summary"))
            .expect("summary JSON")
    }
}
impl<'adapter, Summary> Refused<'adapter, Summary> {
    fn admit(observed: Observed<'adapter, Summary>) -> Self {
        assert!(
            observed.output.stdout.is_empty(),
            "refusal precedes stdout publication"
        );
        Self(observed)
    }
    pub(super) fn stderr(&self) -> Cow<'_, str> {
        String::from_utf8_lossy(&self.0.output.stderr)
    }
}

impl<'adapter> Refused<'adapter, WithSummary> {
    pub(super) fn retry_with_summary(self, path: PathBuf) -> Request<'adapter, WithSummary> {
        let mut request = self.0.request;
        request.summary.path = path;
        request
    }
}
