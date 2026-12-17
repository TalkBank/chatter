//! The request and endpoint reply shared by this binary's test modules.

use talkbank_model::SpeakerCode;
use talkbank_transform::speaker_id::{JudgmentRequest, SessionId};

/// The canned holistic JSON the stub returns as the assistant message
/// content. This is exactly the shape `HolisticJudgment` deserializes.
pub(crate) const HOLISTIC_JSON: &str = r#"{
  "speaker_mapping": { "PAR0": "CHI", "PAR1": "adult" },
  "adult_roles": { "PAR1": "INV" },
  "sample_type": "confirmed",
  "merge_applicable": true,
  "confidence": { "mapping": 0.9, "roles": 0.8, "merge_applicable": 0.95 },
  "reasoning": "PAR1 prompts; PAR0 answers."
}"#;

/// Build a minimal `JudgmentRequest`. Empty samples are enough to exercise
/// the HTTP path; the prompt renderer still produces a non-empty system +
/// user message pair.
pub(crate) fn minimal_request() -> JudgmentRequest {
    JudgmentRequest {
        session_id: SessionId("itest_session".into()),
        sample_type: None,
        declared_roles: Vec::new(),
        consent_tier: None,
        age_months: None,
        anchor: SpeakerCode::new("CHI"),
        samples: Vec::new(),
    }
}

/// An endpoint's reply holding [`HOLISTIC_JSON`], stopped for `finish_reason`.
pub(crate) fn completion(finish_reason: &str) -> serde_json::Value {
    serde_json::json!({
        "choices": [{
            "message": { "role": "assistant", "content": HOLISTIC_JSON },
            "finish_reason": finish_reason
        }]
    })
}
