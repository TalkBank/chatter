//! Turn a holistic LLM judgment into a pending adjudication entry. The LLM
//! is an advisor; per the pre-calibration trust posture every LLM-influenced
//! decision lands in `pending.toml` for human review, stamped engine=llm.

use std::collections::BTreeMap;

use crate::adjudication::{PendingEntry, PendingKindData, SuggestedSpeakerIdMapping};
use crate::speaker_id::{
    DecisionEngine, EndpointUrl, InsertedRoleSpec, JudgmentProvenance, ModelId, PromptVersion,
    SpeakerAction,
};

use super::output::{AdultRole, HolisticJudgment, SpeakerVerdict};

/// Endpoint, model, and prompt identity stamped onto the provenance block of
/// the resulting pending entry.
#[derive(Debug, Clone)]
pub struct ProvenanceMeta {
    /// Model identifier (e.g. `deepseek-v4-flash`).
    pub model: ModelId,
    /// Endpoint base URL the judgment was made against.
    pub endpoint: EndpointUrl,
    /// Prompt-template version that produced the judgment.
    pub prompt_version: PromptVersion,
}

/// Build a `SpeakerIdLowConfidence` pending entry from a holistic judgment,
/// stamped `engine = "llm"` with the full provenance block.
///
/// Every LLM-influenced decision is routed to `pending.toml` (the
/// human-review path) rather than auto-applied; this function is the
/// pre-calibration trust posture's enforcement point.
///
/// The `session_id` identifies the CHAT session; `judgment` is the parsed
/// holistic response; `meta` carries the model/endpoint/prompt identity;
/// `created_at` is the creation timestamp recorded in the pending entry.
///
/// Infallible: a [`HolisticJudgment`] is admitted at decode, so every adult
/// already carries its role and a merge that applies already names an
/// adult. There is nothing left here to refuse.
pub fn judgment_to_pending(
    session_id: &str,
    judgment: &HolisticJudgment,
    meta: &ProvenanceMeta,
    created_at: crate::recorded_time::RecordedTime,
) -> PendingEntry {
    let mut mapping: BTreeMap<String, SpeakerAction> = BTreeMap::new();
    // Collect every adult (donor code + assigned role), in the
    // BTreeMap's alphabetical donor-code traversal order; multiple
    // adults are supported (the LLM may assign distinct roles per
    // adult speaker).
    let mut adults: Vec<(String, AdultRole)> = Vec::new();

    for (code, verdict) in judgment.speaker_mapping() {
        let action = match verdict {
            SpeakerVerdict::Adult(role) => {
                adults.push((code.0.clone(), *role));
                SpeakerAction::Rename
            }
            // Both CHI and drop verdicts produce a Drop action: CHI utterances
            // are already in the anchor file and need no merge contribution;
            // drop means noise or a third party.
            SpeakerVerdict::Child | SpeakerVerdict::Drop => SpeakerAction::Drop,
        };
        mapping.insert(code.0.clone(), action);
    }

    // Empty when there is no adult (the legitimate merge_applicable == false
    // case): the suggested mapping is all-Drop, so there is no adult to assign
    // a role to and no placeholder is emitted.
    let adult_roles = disambiguate_adult_roles(adults);

    let suggested = SuggestedSpeakerIdMapping {
        mapping,
        adult_roles,
    };

    let provenance = JudgmentProvenance {
        model: meta.model.clone(),
        endpoint: meta.endpoint.clone(),
        prompt_version: meta.prompt_version.clone(),
        confidence: judgment.confidence().clone(),
        merge_applicable: judgment.merge_applicable(),
        reasoning: judgment.reasoning().to_string(),
    };

    PendingEntry {
        session_id: session_id.to_string(),
        created_at,
        data: PendingKindData::SpeakerIdLowConfidence { suggested },
        scores: BTreeMap::new(),
        margin: None,
        threshold_used: None,
        engine: DecisionEngine::Llm,
        judgment: Some(provenance),
    }
}

/// Build the on-disk `adult_roles` map from `(donor_code, AdultRole)`
/// pairs, auto-disambiguating any `AdultRole` shared by 2+ donor codes
/// per the CHAT manual's `CHI1`/`CHI2` convention (numbered speaker
/// codes, a `First_`/`Second_`/... specific-role label, the shared
/// standard role tag unchanged). Codes within a colliding group keep
/// their existing (already-alphabetical, from the BTreeMap traversal in
/// `judgment_to_pending`) input order, so the first donor code gets
/// `First_`.
///
/// This function is total and never panics: a same-role group larger
/// than the named ordinals falls back to a plain 1-based numeral label
/// (`5_Investigator`) rather than failing, and the numbered code is
/// always `<CODE><n>` regardless of group size.
fn disambiguate_adult_roles(
    adults: Vec<(String, AdultRole)>,
) -> BTreeMap<String, InsertedRoleSpec> {
    // Human-readable ordinal labels for the common small collisions;
    // positions beyond this fall back to a bare numeral (see below).
    // Literals checked as one word when the program is compiled.
    use talkbank_model::ParticipantName;
    const ORDINALS: [ParticipantName; 4] = [
        ParticipantName::literal("First"),
        ParticipantName::literal("Second"),
        ParticipantName::literal("Third"),
        ParticipantName::literal("Fourth"),
    ];

    // Group donor codes by their assigned role code, preserving the
    // input (alphabetical) order within each group.
    let mut by_role: BTreeMap<&'static str, Vec<(String, AdultRole)>> = BTreeMap::new();
    for (code, role) in adults {
        by_role
            .entry(role.as_code())
            .or_default()
            .push((code, role));
    }

    let mut result: BTreeMap<String, InsertedRoleSpec> = BTreeMap::new();
    for group in by_role.into_values() {
        // A group of one is the ordinary single-adult-per-role case: no
        // numbering, no disambiguation label. A group of 2+ collides and
        // needs the CHI1/CHI2 treatment.
        let shared = group.len() >= 2;
        for (position, (donor_code, role)) in group.into_iter().enumerate() {
            let tag = role.inserted_role_spec().tag;
            let spec = if shared {
                // `position` is 0-based; CHAT codes and ordinals are 1-based.
                let ordinal = match ORDINALS.get(position) {
                    Some(word) => word.clone(),
                    None => ParticipantName::from_number(position + 1),
                };
                let ordinal_label = ParticipantName::joined(&ordinal, &role.tag_name());
                InsertedRoleSpec {
                    code: format!("{}{}", role.as_code(), position + 1),
                    tag,
                    specific_role: Some(ordinal_label),
                }
            } else {
                InsertedRoleSpec {
                    code: role.as_code().to_string(),
                    tag,
                    specific_role: None,
                }
            };
            result.insert(donor_code, spec);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use crate::adjudication::{PendingAdjudications, PendingKindData};
    use crate::speaker_id::judgment::output::{AdultRole, HolisticJudgment};
    use crate::speaker_id::{
        Confidence, ConfidenceField, DecisionEngine, EndpointUrl, ModelId, PromptVersion,
        SpeakerAction,
    };

    use super::{ProvenanceMeta, judgment_to_pending};

    // -----------------------------------------------------------------------
    // Fixtures
    // -----------------------------------------------------------------------

    fn test_meta() -> ProvenanceMeta {
        ProvenanceMeta {
            model: ModelId("test-model-v1".to_string()),
            endpoint: EndpointUrl("https://api.example.com/v1".to_string()),
            prompt_version: PromptVersion("v1".to_string()),
        }
    }

    /// Decode a judgment the only way one can be made: from the LLM's JSON.
    fn decode(wire: serde_json::Value) -> HolisticJudgment {
        serde_json::from_value(wire).expect("fixture is a consistent judgment")
    }

    fn test_judgment_with_one_adult() -> HolisticJudgment {
        decode(serde_json::json!({
            "speaker_mapping": { "PAR0": "CHI", "PAR1": "adult", "PAR2": "drop" },
            "adult_roles": { "PAR1": "INV" },
            "sample_type": "confirmed",
            "merge_applicable": true,
            "confidence": { "mapping": 0.9, "roles": 0.85, "merge_applicable": 0.95 },
            "reasoning": "PAR0 produces child-like short turns; PAR1 prompts."
        }))
    }

    fn fixed_ts() -> crate::recorded_time::RecordedTime {
        "2026-06-06T10:00:00Z".parse().unwrap()
    }

    // -----------------------------------------------------------------------
    // Tests
    // -----------------------------------------------------------------------

    /// PAR0=Child -> Drop, PAR1=Adult(INV) -> Rename, PAR2=Drop -> Drop.
    /// The inserted_role should be INV / Investigator.
    /// Guards: Speaker advice routes adults to rename and child or noise verdicts to drop.
    /// Kind: boundary
    /// Not a type: HolisticJudgment decoding privately admits each adult together with its required
    ///   role. The conversion projects this completed judgment into the closed pending-review kind
    ///   while preserving its supplied provenance. The admitted PAR0 child PAR1 INV adult and PAR2
    ///   drop response must produce exact pending actions and the sole unnumbered Investigator
    ///   role.
    /// State: none
    /// Concurrency: none
    #[test]
    fn adult_verdict_becomes_rename_child_and_drop_become_drop() {
        let judgment = test_judgment_with_one_adult();
        let entry = judgment_to_pending("sess-001", &judgment, &test_meta(), fixed_ts());

        let PendingKindData::SpeakerIdLowConfidence { suggested } = &entry.data else {
            panic!("expected SpeakerIdLowConfidence kind; got something else");
        };

        assert_eq!(
            suggested.mapping.get("PAR0"),
            Some(&SpeakerAction::Drop),
            "Child verdict must map to Drop"
        );
        assert_eq!(
            suggested.mapping.get("PAR1"),
            Some(&SpeakerAction::Rename),
            "Adult verdict must map to Rename"
        );
        assert_eq!(
            suggested.mapping.get("PAR2"),
            Some(&SpeakerAction::Drop),
            "Drop verdict must map to Drop"
        );

        let role = suggested
            .adult_roles
            .get("PAR1")
            .expect("PAR1 (the sole adult) must have a role entry");
        assert_eq!(role.code, "INV", "role code must be INV for AdultRole::Inv");
        assert_eq!(
            role.tag,
            talkbank_model::StandardRole::Investigator,
            "role tag must be Investigator for AdultRole::Inv"
        );
        assert!(
            role.specific_role.is_none(),
            "a single adult needs no disambiguation label"
        );
    }

    /// Two adult verdicts with two DIFFERENT roles must both appear in
    /// `adult_roles` (an earlier version refused multiple adults).
    /// Guards: Distinct adult roles remain separate unnumbered rename suggestions.
    /// Kind: boundary
    /// Not a type: HolisticJudgment decoding privately admits each adult together with its required
    ///   role. The conversion projects this completed judgment into the closed pending-review kind
    ///   while preserving its supplied provenance. The actual two-adult INV and FAT JSON verdicts
    ///   must produce both rename actions and their Investigator/Father role labels.
    /// State: none
    /// Concurrency: none
    #[test]
    fn two_adults_with_different_roles_both_map_to_rename() {
        let judgment = decode(serde_json::json!({
            "speaker_mapping": { "PAR0": "adult", "PAR1": "adult" },
            "adult_roles": { "PAR0": "INV", "PAR1": "FAT" },
            "sample_type": "confirmed",
            "merge_applicable": true,
            "confidence": {},
            "reasoning": "two adults, different roles"
        }));

        let entry = judgment_to_pending("sess-two-adults", &judgment, &test_meta(), fixed_ts());

        let PendingKindData::SpeakerIdLowConfidence { suggested } = &entry.data else {
            panic!(
                "expected SpeakerIdLowConfidence; got: {:?}",
                entry.data.kind()
            );
        };
        assert_eq!(suggested.mapping.get("PAR0"), Some(&SpeakerAction::Rename));
        assert_eq!(suggested.mapping.get("PAR1"), Some(&SpeakerAction::Rename));
        assert_eq!(
            suggested
                .adult_roles
                .get("PAR0")
                .map(|r| (r.code.as_str(), r.tag.as_str())),
            Some(("INV", "Investigator")),
        );
        assert_eq!(
            suggested
                .adult_roles
                .get("PAR1")
                .map(|r| (r.code.as_str(), r.tag.as_str())),
            Some(("FAT", "Father")),
        );
        assert!(
            suggested
                .adult_roles
                .get("PAR0")
                .unwrap()
                .specific_role
                .is_none(),
            "distinct-role adults need no specific-role disambiguation label"
        );
    }

    /// Two adult verdicts assigned the SAME role must auto-disambiguate:
    /// numbered codes (INV1/INV2) and specific-role labels
    /// (First_Investigator/Second_Investigator), per the CHAT manual's
    /// CHI1/CHI2 convention. Disambiguation order follows BTreeMap
    /// iteration order over the donor codes (alphabetical: PAR0 before
    /// PAR1), so PAR0 becomes "First".
    /// Guards: Same-role adult collisions receive ordered distinct CHAT codes and role labels.
    /// Kind: boundary
    /// Not a type: HolisticJudgment decoding privately admits each adult together with its required
    ///   role. The conversion projects this completed judgment into the closed pending-review kind
    ///   while preserving its supplied provenance. Two admitted INV verdicts must project to INV1
    ///   First_Investigator and INV2 Second_Investigator in donor-code order.
    /// State: none
    /// Concurrency: none
    #[test]
    fn two_adults_with_same_role_auto_disambiguate() {
        let judgment = decode(serde_json::json!({
            "speaker_mapping": { "PAR0": "adult", "PAR1": "adult" },
            "adult_roles": { "PAR0": "INV", "PAR1": "INV" },
            "sample_type": "confirmed",
            "merge_applicable": true,
            "confidence": {},
            "reasoning": "two adults, same role"
        }));

        let entry = judgment_to_pending("sess-same-role", &judgment, &test_meta(), fixed_ts());

        let PendingKindData::SpeakerIdLowConfidence { suggested } = &entry.data else {
            panic!(
                "expected SpeakerIdLowConfidence; got: {:?}",
                entry.data.kind()
            );
        };
        let par0 = suggested
            .adult_roles
            .get("PAR0")
            .expect("PAR0 must have a role");
        let par1 = suggested
            .adult_roles
            .get("PAR1")
            .expect("PAR1 must have a role");
        assert_eq!(par0.code, "INV1");
        assert_eq!(par1.code, "INV2");
        assert_eq!(par0.tag, talkbank_model::StandardRole::Investigator);
        assert_eq!(par1.tag, talkbank_model::StandardRole::Investigator);
        assert_eq!(par0.specific_role.as_deref(), Some("First_Investigator"));
        assert_eq!(par1.specific_role.as_deref(), Some("Second_Investigator"));
    }

    /// merge_applicable=false with no adult succeeds (not an error) and
    /// produces an all-Drop mapping with an empty `adult_roles` map (no
    /// adult means nothing to assign a role to; there is no placeholder).
    /// Guards: A nonmergeable judgment retains all-drop advice without inventing adult roles.
    /// Kind: boundary
    /// Not a type: HolisticJudgment decoding privately admits each adult together with its required
    ///   role. The conversion projects this completed judgment into the closed pending-review kind
    ///   while preserving its supplied provenance. The admitted no-adult JSON must preserve false
    ///   applicability and verbatim monologic reasoning while every action drops and the role map
    ///   stays empty.
    /// State: none
    /// Concurrency: none
    #[test]
    fn merge_not_applicable_with_no_adult_yields_empty_adult_roles() {
        let judgment = decode(serde_json::json!({
            "speaker_mapping": { "PAR0": "drop", "PAR1": "CHI" },
            "adult_roles": {},
            "sample_type": "confirmed",
            "merge_applicable": false,
            "confidence": {},
            "reasoning": "monologic, no adult"
        }));

        let entry = judgment_to_pending("sess-nma-ok", &judgment, &test_meta(), fixed_ts());

        let provenance = entry
            .judgment
            .as_ref()
            .expect("retained judgment provenance");
        assert!(!provenance.merge_applicable);
        assert_eq!(provenance.reasoning, "monologic, no adult");
        let PendingKindData::SpeakerIdLowConfidence { suggested } = &entry.data else {
            panic!(
                "expected SpeakerIdLowConfidence; got: {:?}",
                entry.data.kind()
            );
        };

        // All verdicts are Drop/Child, so all actions must be Drop.
        for (code, action) in &suggested.mapping {
            assert_eq!(
                action,
                &SpeakerAction::Drop,
                "speaker {code} must map to Drop when merge_applicable=false and no adult"
            );
        }

        // No adult was named, so adult_roles must be empty, not a
        // placeholder entry (there is no speaker to assign a role to;
        // mapping is all-Drop).
        assert!(
            suggested.adult_roles.is_empty(),
            "adult_roles must be empty when there is no adult, not a placeholder entry"
        );
    }

    /// AdultRole::Slp.inserted_role_spec() must map to tag "Therapist", the
    /// only clinical-adult role in chatter's valid participant-role set.
    /// Guards: The supported clinician role maps to the CHAT Therapist label.
    /// Kind: boundary
    /// Not a type: HolisticJudgment decoding privately admits each adult together with its required
    ///   role. The conversion projects this completed judgment into the closed pending-review kind
    ///   while preserving its supplied provenance. AdultRole Slp must project to the exact SLP code
    ///   and Therapist tag under the adopted insertion policy.
    /// State: none
    /// Concurrency: none
    #[test]
    fn slp_maps_to_therapist() {
        let spec = AdultRole::Slp.inserted_role_spec();
        assert_eq!(spec.code, "SLP", "SLP inserted_role code must be 'SLP'");
        assert_eq!(
            spec.tag,
            talkbank_model::StandardRole::Therapist,
            "SLP inserted_role tag must be 'Therapist' (the valid chatter role for a clinician)"
        );
    }

    /// Round-trip: build a PendingEntry via judgment_to_pending, wrap it in a
    /// PendingAdjudications, serialize to TOML, confirm `engine = "llm"` and a
    /// reasoning field are present, and confirm it parses back equal to the
    /// original entry.
    /// Guards: Pending advice preserves its LLM origin and complete judgment evidence through TOML.
    /// Kind: boundary
    /// Not a type: HolisticJudgment decoding privately admits each adult together with its required
    ///   role. The conversion projects this completed judgment into the closed pending-review kind
    ///   while preserving its supplied provenance. The actual wire output must retain llm engine
    ///   reasoning applicability session identity model endpoint prompt version and mapping score
    ///   0.9.
    /// State: none
    /// Concurrency: none
    #[test]
    fn round_trip_pending_adjudications_contains_llm_engine_and_reasoning() {
        let judgment = test_judgment_with_one_adult();
        let entry = judgment_to_pending("sess-rt", &judgment, &test_meta(), fixed_ts());

        let doc = PendingAdjudications {
            entries: vec![entry],
        };

        let toml_str = toml::to_string_pretty(&doc).expect("PendingAdjudications must serialize");

        assert!(
            toml_str.contains("engine = \"llm\""),
            "serialized TOML must contain 'engine = \"llm\"'; got:\n{toml_str}"
        );
        assert!(
            toml_str.contains("reasoning"),
            "serialized TOML must contain a 'reasoning' field; got:\n{toml_str}"
        );

        let back: PendingAdjudications =
            toml::from_str(&toml_str).expect("serialized TOML must parse back");

        assert_eq!(
            back.entries.len(),
            1,
            "round-tripped document must have exactly one entry"
        );

        let back_entry = &back.entries[0];
        assert_eq!(
            back_entry.engine,
            DecisionEngine::Llm,
            "engine must round-trip as Llm"
        );
        assert_eq!(
            back_entry.judgment.as_ref().map(|p| p.reasoning.as_str()),
            Some("PAR0 produces child-like short turns; PAR1 prompts."),
            "reasoning must round-trip verbatim"
        );
        assert_eq!(
            back_entry.judgment.as_ref().map(|p| p.merge_applicable),
            Some(true),
            "merge_applicable must round-trip (true for the standard one-adult fixture)"
        );
        assert_eq!(
            back_entry.session_id, "sess-rt",
            "session_id must round-trip unchanged"
        );
        let provenance = back_entry.judgment.as_ref().expect("LLM wire evidence");
        assert_eq!(provenance.model.0, "test-model-v1");
        assert_eq!(provenance.endpoint.0, "https://api.example.com/v1");
        assert_eq!(provenance.prompt_version.0, "v1");
        assert_eq!(
            provenance.confidence.get(&ConfidenceField::Mapping),
            Some(&Confidence(0.9))
        );
    }
}
