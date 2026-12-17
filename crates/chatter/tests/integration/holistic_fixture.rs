//! Private loopback server, source snapshots and consuming native review phases.
use crate::common::{CliHarness, combined_output, reference_fixture};
use httpmock::{Method::POST, Mock, MockServer};
use std::{collections::BTreeMap, fs};
use talkbank_transform::adjudication::{PendingAdjudications, PendingEntry, PendingKindData};
use talkbank_transform::speaker_id::{DecisionEngine, InsertedRoleSpec, SpeakerAction};

const RESPONSE: &str = r#"{
 "speaker_mapping":{"PAR0":"CHI","PAR1":"adult"},
 "adult_roles":{"PAR1":"INV"}, "sample_type":"confirmed", "merge_applicable":true,
 "confidence":{"mapping":0.95,"roles":0.9,"merge_applicable":0.95},
 "reasoning":"PAR1 produces interviewer prompts; PAR0 gives short child answers."
}"#;
const CONTEXT: &str = r#"{"S01-1":{"sample_type":"clinician interview","declared_roles":["Investigator"],"consent_tier":"video+audio","age_months":52}}"#;

struct Endpoint {
    server: MockServer,
    mock_id: usize,
}
impl Endpoint {
    fn new(labels: &[&str]) -> Self {
        let server = MockServer::start();
        let mock_id = server.mock(|mut when, then| {
            when = when.method(POST).path("/v1/chat/completions");
            for label in labels { when = when.body_includes(*label); }
            then.status(200).header("content-type", "application/json")
                .json_body(serde_json::json!({"choices":[{"message":{"role":"assistant","content":RESPONSE},"finish_reason":"stop"}]}));
        }).id();
        Self { server, mock_id }
    }
    fn url(&self) -> String {
        format!("{}/v1", self.server.base_url())
    }
    fn one_request(&self) {
        Mock::new(self.mock_id, &self.server).assert_calls(1);
    }
}
struct World {
    harness: CliHarness,
    directory: tempfile::TempDir,
    endpoint: Endpoint,
    source: String,
}
impl World {
    fn new(labels: &[&str]) -> Self {
        let source = fs::read_to_string(reference_fixture(
            "corpus/reference/languages/ell-conversation.cha",
        ))
        .unwrap();
        let directory = tempfile::tempdir().unwrap();
        fs::write(directory.path().join("S01-1.cha"), &source).unwrap();
        Self {
            harness: CliHarness::new().unwrap(),
            directory,
            endpoint: Endpoint::new(labels),
            source,
        }
    }
    fn command(&self, pending: &str) -> assert_cmd::Command {
        let mut command = self.harness.chatter_cmd();
        command
            .args([
                "experimental",
                "speakers",
                "suggest",
                "--anchor",
                "CHI",
                "--llm-model",
                "deepseek-v4-flash",
            ])
            .arg("--llm-endpoint")
            .arg(self.endpoint.url())
            .arg("--write-pending")
            .arg(self.directory.path().join(pending))
            .arg(self.directory.path().join("S01-1.cha"));
        command
    }
    fn observe(&self, mut command: assert_cmd::Command, pending: &str) -> PendingEntry {
        let output = command.output().unwrap();
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}",
            combined_output(&output)
        );
        self.endpoint.one_request();
        assert_eq!(
            fs::read_to_string(self.directory.path().join("S01-1.cha")).unwrap(),
            self.source
        );
        let pending = PendingAdjudications::read(&self.directory.path().join(pending))
            .expect("actual native review");
        let [entry]: [PendingEntry; 1] = pending.entries.try_into().expect("exactly one review");
        assert_eq!(entry.session_id, "S01-1");
        assert_eq!(entry.engine, DecisionEngine::Llm);
        let PendingKindData::SpeakerIdLowConfidence { suggested } = &entry.data else {
            panic!("speaker review kind");
        };
        assert_eq!(
            suggested.mapping,
            BTreeMap::from([
                ("PAR0".into(), SpeakerAction::Drop),
                ("PAR1".into(), SpeakerAction::Rename)
            ])
        );
        assert_eq!(
            suggested.adult_roles,
            BTreeMap::from([(
                "PAR1".into(),
                InsertedRoleSpec {
                    code: "INV".into(),
                    tag: talkbank_model::StandardRole::Investigator,
                    specific_role: None
                }
            )])
        );
        let judgment = entry.judgment.as_ref().expect("actual provider provenance");
        assert_eq!(judgment.model.0, "deepseek-v4-flash");
        assert_eq!(judgment.endpoint.0, self.endpoint.url());
        assert!(judgment.merge_applicable);
        assert_eq!(
            judgment.reasoning,
            "PAR1 produces interviewer prompts; PAR0 gives short child answers."
        );
        assert_eq!(
            serde_json::to_value(&judgment.confidence).unwrap(),
            serde_json::json!({"mapping":0.95,"roles":0.9,"merge_applicable":0.95})
        );
        entry
    }
}
pub(super) struct ContextRequest {
    world: World,
}
pub(super) fn context() -> ContextRequest {
    let world = World::new(&[
        "sample_type: clinician interview",
        "declared_adult_roles: Investigator",
        "consent_tier: video+audio",
        "child_age_months: 52",
    ]);
    fs::write(world.directory.path().join("context.json"), CONTEXT).unwrap();
    ContextRequest { world }
}
impl ContextRequest {
    pub(super) fn complete(self) {
        let mut command = self.world.command("pending.toml");
        command
            .arg("--session-context")
            .arg(self.world.directory.path().join("context.json"));
        self.world.observe(command, "pending.toml");
        assert_eq!(
            fs::read_to_string(self.world.directory.path().join("context.json")).unwrap(),
            CONTEXT
        );
    }
}
pub(super) struct CacheRequest {
    world: World,
}
pub(super) struct FlagRun {
    world: World,
    entry: PendingEntry,
}
pub(super) fn cached() -> CacheRequest {
    CacheRequest {
        world: World::new(&[]),
    }
}
impl CacheRequest {
    pub(super) fn fill_through_flag(self) -> FlagRun {
        let mut command = self.world.command("first.toml");
        command
            .arg("--llm-cache")
            .arg(self.world.directory.path().join("cache.json"));
        let entry = self.world.observe(command, "first.toml");
        FlagRun {
            world: self.world,
            entry,
        }
    }
}
impl FlagRun {
    pub(super) fn replay_through_environment(self) {
        let mut command = self.world.command("second.toml");
        command.env(
            "CHATTER_LLM_CACHE",
            self.world.directory.path().join("cache.json"),
        );
        let replay = self.world.observe(command, "second.toml");
        assert_eq!(
            serde_json::to_value(&replay.data).unwrap(),
            serde_json::to_value(&self.entry.data).unwrap()
        );
        assert_eq!(
            serde_json::to_value(&replay.judgment).unwrap(),
            serde_json::to_value(&self.entry.judgment).unwrap()
        );
        assert_eq!(replay.scores, self.entry.scores);
        assert_eq!(replay.margin, self.entry.margin);
        assert_eq!(replay.threshold_used, self.entry.threshold_used);
    }
}
