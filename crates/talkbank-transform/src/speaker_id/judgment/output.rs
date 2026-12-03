//! Typed parse target for the holistic LLM judgment response.
//!
//! The model returns a single JSON object (design spec
//! `docs/superpowers/specs/2026-06-04-llm-in-the-loop-merge-design.md`, the
//! "holistic judgment call" section). The LLM returns DECISIONS, never CHAT
//! bytes; this module is the boundary where that JSON becomes a validated
//! Rust value. Unknown enum values and missing required fields are parse
//! errors (fail-closed), not silently-tolerated states.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::speaker_id::judgment::session_context::SampleTypeLabel;
use crate::speaker_id::{Confidence, ConfidenceField};

/// An anonymized ASR donor speaker code as it appears in the donor file and
/// in the LLM's `speaker_mapping` keys (e.g. `PAR0`, `PAR1`). A dedicated
/// newtype (rather than reusing `SpeakerCode`) keeps the JSON map-key
/// contract local and `Ord` for `BTreeMap`; the consumption step converts
/// it to a `SpeakerCode` at the boundary.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(transparent)]
pub struct DonorCode(pub String);

/// The admitted verdict for one donor speaker.
///
/// An adult always carries its role and a child or dropped speaker never
/// carries one, so "adult with no role" and "role for a non-adult" are not
/// values of this type. The LLM states verdicts and roles in two separate
/// JSON maps (`speaker_mapping` and `adult_roles`); [`HolisticJudgment`]'s
/// decoder joins them once, refusing any mismatch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeakerVerdict {
    /// This donor speaker IS the child; its donor utterances are dropped
    /// (the child is already hand-coded in the anchor file).
    Child,
    /// This donor speaker is the adult to merge in, renamed per its role.
    Adult(AdultRole),
    /// This donor speaker is noise / a third party; drop it.
    Drop,
}

/// The verdict as the LLM spells it in `speaker_mapping`, before the role
/// map is joined in. Private: it exists only on the decode path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
enum WireVerdict {
    #[serde(rename = "CHI")]
    Child,
    #[serde(rename = "adult")]
    Adult,
    #[serde(rename = "drop")]
    Drop,
}

/// The CHAT speaker code the LLM assigns to a merged adult speaker. Closed
/// set per the spec (`INV` / `SLP` / `MOT` / `FAT`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum AdultRole {
    /// Investigator.
    Inv,
    /// Speech-language pathologist / clinician.
    Slp,
    /// Mother.
    Mot,
    /// Father.
    Fat,
}

impl AdultRole {
    /// Return the uppercase CHAT speaker code for this role, matching the
    /// on-wire serde serialization and the CHAT `@Participants` header format
    /// (e.g. `"INV"`, `"SLP"`, `"MOT"`, `"FAT"`). Used by the prompt renderer
    /// to list declared roles in the user message.
    pub fn as_code(&self) -> &'static str {
        match self {
            Self::Inv => "INV",
            Self::Slp => "SLP",
            Self::Mot => "MOT",
            Self::Fat => "FAT",
        }
    }

    /// The CHAT speaker code and `@ID` role tag for this adult role.
    ///
    /// Tags are drawn from chatter's valid participant-role set so that
    /// merged output passes `chatter validate`:
    ///   - INV -> Investigator
    ///   - SLP -> Therapist  (the only clinical-adult role in the valid set)
    ///   - MOT -> Mother
    ///   - FAT -> Father
    pub fn inserted_role_spec(self) -> crate::speaker_id::InsertedRoleSpec {
        crate::speaker_id::InsertedRoleSpec {
            code: self.as_code().to_string(),
            tag: self.standard_role(),
            specific_role: None,
        }
    }

    /// The standard role this adult role is written with.
    #[must_use]
    pub const fn standard_role(self) -> talkbank_model::StandardRole {
        use talkbank_model::StandardRole;
        match self {
            AdultRole::Inv => StandardRole::Investigator,
            AdultRole::Slp => StandardRole::Therapist,
            AdultRole::Mot => StandardRole::Mother,
            AdultRole::Fat => StandardRole::Father,
        }
    }

    /// The role tag as a name part, for a specific-role label such as
    /// `First_Investigator`: each a literal checked as one word when the
    /// program is compiled.
    #[must_use]
    pub fn tag_name(self) -> talkbank_model::ParticipantName {
        use talkbank_model::{ParticipantName, StandardRole};
        const INV: ParticipantName = ParticipantName::literal(StandardRole::Investigator.as_str());
        const SLP: ParticipantName = ParticipantName::literal(StandardRole::Therapist.as_str());
        const MOT: ParticipantName = ParticipantName::literal(StandardRole::Mother.as_str());
        const FAT: ParticipantName = ParticipantName::literal(StandardRole::Father.as_str());
        match self {
            AdultRole::Inv => INV,
            AdultRole::Slp => SLP,
            AdultRole::Mot => MOT,
            AdultRole::Fat => FAT,
        }
    }
}

/// The LLM's verdict on the declared sample type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SampleTypeVerdict {
    /// The declared sample type is correct.
    Confirmed,
    /// The declared sample type is wrong; the LLM's corrected label.
    /// Free vocabulary, matching the free-vocabulary declared sample
    /// type from the session-context file.
    Corrected(SampleTypeLabel),
    /// The LLM cannot determine the sample type.
    Uncertain,
}

impl<'de> Deserialize<'de> for SampleTypeVerdict {
    /// Parse the spec's tagged-string form: `"confirmed"`, `"uncertain"`,
    /// or `"corrected:<type>"` where `<type>` is a non-empty free-text
    /// sample-type label.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        const CORRECTED_PREFIX: &str = "corrected:";
        const CONFIRMED: &str = "confirmed";
        const UNCERTAIN: &str = "uncertain";
        let raw = String::deserialize(deserializer)?;
        if raw == CONFIRMED {
            return Ok(Self::Confirmed);
        }
        if raw == UNCERTAIN {
            return Ok(Self::Uncertain);
        }
        if let Some(rest) = raw.strip_prefix(CORRECTED_PREFIX) {
            let label = SampleTypeLabel::try_from(rest.trim().to_string()).map_err(|_| {
                serde::de::Error::custom("corrected: requires a non-empty sample-type label")
            })?;
            return Ok(Self::Corrected(label));
        }
        Err(serde::de::Error::custom(format!(
            "expected confirmed | uncertain | corrected:<type>, got {raw:?}"
        )))
    }
}

/// The full structured judgment returned by one holistic LLM call.
///
/// Fields are private and the only constructor is deserialization, which
/// decodes the LLM's JSON (the private `WireJudgment`) and then admits it: every
/// `adult` verdict must have an `adult_roles` entry, every `adult_roles`
/// entry must belong to a speaker ruled `adult`, and `merge_applicable`
/// may be true only when some speaker is an adult. A value of this type has
/// therefore passed all three checks, and consumers never re-check them.
#[derive(Debug, Clone, PartialEq)]
pub struct HolisticJudgment {
    speaker_mapping: BTreeMap<DonorCode, SpeakerVerdict>,
    sample_type: SampleTypeVerdict,
    merge_applicable: bool,
    confidence: BTreeMap<ConfidenceField, Confidence>,
    reasoning: String,
}

impl HolisticJudgment {
    /// Per-donor-speaker verdict; an adult verdict carries its role.
    pub fn speaker_mapping(&self) -> &BTreeMap<DonorCode, SpeakerVerdict> {
        &self.speaker_mapping
    }

    /// Verdict on the declared sample type (from the session-context
    /// input, when one was supplied).
    pub fn sample_type(&self) -> &SampleTypeVerdict {
        &self.sample_type
    }

    /// Whether an adult merge applies at all (false for monologic samples).
    /// When true, at least one verdict in [`Self::speaker_mapping`] is an
    /// adult.
    pub fn merge_applicable(&self) -> bool {
        self.merge_applicable
    }

    /// Per-field confidence in `0.0..=1.0`.
    pub fn confidence(&self) -> &BTreeMap<ConfidenceField, Confidence> {
        &self.confidence
    }

    /// One- or two-sentence model rationale.
    pub fn reasoning(&self) -> &str {
        &self.reasoning
    }
}

/// The JSON object exactly as the prompt asks the LLM to write it: verdicts
/// and adult roles in two maps keyed by donor code. Private, so the only way
/// to obtain a [`HolisticJudgment`] is through [`WireJudgment::admit`].
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireJudgment {
    speaker_mapping: BTreeMap<DonorCode, WireVerdict>,
    adult_roles: BTreeMap<DonorCode, AdultRole>,
    sample_type: SampleTypeVerdict,
    merge_applicable: bool,
    confidence: BTreeMap<ConfidenceField, Confidence>,
    reasoning: String,
}

/// Why a decoded judgment is self-contradictory. Reported to the caller as
/// the deserialization error's message, so a contradictory response is a
/// malformed response, never a partly applied one.
#[derive(Debug, thiserror::Error)]
enum JudgmentShapeError {
    /// A speaker ruled `adult` has no entry in `adult_roles`.
    #[error("adult speaker {0} missing from adult_roles")]
    AdultRoleMissing(String),
    /// `adult_roles` names a speaker that `speaker_mapping` did not rule
    /// `adult` (a child, a dropped speaker, or an unknown code).
    #[error("adult_roles names speaker {0}, which speaker_mapping did not rule adult")]
    RoleWithoutAdultVerdict(String),
    /// The judgment says a merge applies but rules no speaker an adult.
    #[error("judgment has merge_applicable=true but no adult speaker")]
    NoAdultButMergeApplicable,
}

impl WireJudgment {
    /// Join the role map into the verdicts, refusing every mismatch.
    fn admit(self) -> Result<HolisticJudgment, JudgmentShapeError> {
        let WireJudgment {
            speaker_mapping,
            mut adult_roles,
            sample_type,
            merge_applicable,
            confidence,
            reasoning,
        } = self;
        let mut verdicts = BTreeMap::new();
        for (code, wire) in speaker_mapping {
            let verdict = match wire {
                // Removing the role as it is used leaves `adult_roles`
                // holding only the entries no adult claimed.
                WireVerdict::Adult => match adult_roles.remove(&code) {
                    Some(role) => SpeakerVerdict::Adult(role),
                    None => return Err(JudgmentShapeError::AdultRoleMissing(code.0)),
                },
                WireVerdict::Child => SpeakerVerdict::Child,
                WireVerdict::Drop => SpeakerVerdict::Drop,
            };
            verdicts.insert(code, verdict);
        }
        if let Some((stray, _)) = adult_roles.pop_first() {
            return Err(JudgmentShapeError::RoleWithoutAdultVerdict(stray.0));
        }
        let has_adult = verdicts
            .values()
            .any(|verdict| matches!(verdict, SpeakerVerdict::Adult(_)));
        if merge_applicable && !has_adult {
            return Err(JudgmentShapeError::NoAdultButMergeApplicable);
        }
        Ok(HolisticJudgment {
            speaker_mapping: verdicts,
            sample_type,
            merge_applicable,
            confidence,
            reasoning,
        })
    }
}

impl<'de> Deserialize<'de> for HolisticJudgment {
    /// Decode the LLM's JSON, then admit it (see `WireJudgment::admit`).
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        WireJudgment::deserialize(deserializer)?
            .admit()
            .map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &str = r#"{
      "speaker_mapping": { "PAR0": "CHI", "PAR1": "adult" },
      "adult_roles": { "PAR1": "INV" },
      "sample_type": "confirmed",
      "merge_applicable": true,
      "confidence": { "mapping": 0.9, "roles": 0.8, "merge_applicable": 0.95 },
      "reasoning": "PAR1 prompts, PAR0 answers."
    }"#;

    /// Guards: Consistent response JSON decodes child and role-bearing adult verdicts with
    ///   confidence.
    /// Kind: boundary
    /// Not a type: HolisticJudgment has private admitted fields and Adult carries its required
    ///   role. Contradictions are refused by decoding before any consumer can inspect a judgment.
    ///   The actual provider-shaped JSON must associate PAR1 with INV and retain confirmed sample
    ///   type and mapping confidence.
    /// State: none
    /// Concurrency: none
    #[test]
    fn parses_a_valid_holistic_response() {
        let j: HolisticJudgment = serde_json::from_str(VALID).expect("parse valid");
        assert_eq!(
            j.speaker_mapping().get(&DonorCode("PAR0".into())),
            Some(&SpeakerVerdict::Child)
        );
        assert_eq!(
            j.speaker_mapping().get(&DonorCode("PAR1".into())),
            Some(&SpeakerVerdict::Adult(AdultRole::Inv))
        );
        assert_eq!(j.sample_type(), &SampleTypeVerdict::Confirmed);
        assert!(j.merge_applicable());
        assert_eq!(
            j.confidence().get(&ConfidenceField::Mapping),
            Some(&crate::speaker_id::Confidence(0.9))
        );
    }

    /// Guards: A corrected sample-type prefix retains its nonblank replacement label.
    /// Kind: boundary
    /// Not a type: HolisticJudgment has private admitted fields and Adult carries its required
    ///   role. Contradictions are refused by decoding before any consumer can inspect a judgment.
    ///   The wire string corrected:reading aloud must decode into the corrected verdict and exact
    ///   free label.
    /// State: none
    /// Concurrency: none
    #[test]
    fn parses_corrected_sample_type_as_free_label() {
        let s = VALID.replace("\"confirmed\"", "\"corrected:reading aloud\"");
        let j: HolisticJudgment = serde_json::from_str(&s).expect("parse corrected");
        assert_eq!(
            j.sample_type(),
            &SampleTypeVerdict::Corrected(
                SampleTypeLabel::try_from("reading aloud".to_string()).expect("nonblank label")
            )
        );
    }

    /// Guards: A corrected prefix requires a nonblank replacement label.
    /// Kind: boundary
    /// Not a type: HolisticJudgment has private admitted fields and Adult carries its required
    ///   role. Contradictions are refused by decoding before any consumer can inspect a judgment.
    ///   The raw corrected: string must fail the shared sample-type label admission.
    /// State: none
    /// Concurrency: none
    #[test]
    fn rejects_empty_corrected_sample_type() {
        let s = VALID.replace("\"confirmed\"", "\"corrected:\"");
        assert!(
            serde_json::from_str::<HolisticJudgment>(&s).is_err(),
            "corrected: with an empty label must be a parse error"
        );
    }

    /// Guards: Judgment decoding requires an explicit merge-applicable decision.
    /// Kind: boundary
    /// Not a type: HolisticJudgment has private admitted fields and Adult carries its required
    ///   role. Contradictions are refused by decoding before any consumer can inspect a judgment.
    ///   Removing merge_applicable from otherwise valid response JSON must fail instead of
    ///   defaulting the decision.
    /// State: none
    /// Concurrency: none
    #[test]
    fn rejects_missing_required_field() {
        let s = VALID.replace("\"merge_applicable\": true,", "");
        assert!(
            serde_json::from_str::<HolisticJudgment>(&s).is_err(),
            "missing merge_applicable must be a parse error"
        );
    }

    /// The decode boundary: verdicts and roles that disagree are refused
    /// here, once, so no consumer of a `HolisticJudgment` can meet them.
    /// Guards: Contradictory adult verdicts and roles cannot issue a HolisticJudgment.
    /// Kind: boundary
    /// Not a type: HolisticJudgment has private admitted fields and Adult carries its required
    ///   role. Contradictions are refused by decoding before any consumer can inspect a judgment.
    ///   Missing adult roles, extra child roles and merge-without-adult wire mutations must retain
    ///   their specific refusal messages.
    /// State: none
    /// Concurrency: none
    #[test]
    fn verdicts_and_roles_that_disagree_are_refused_at_decode() {
        for (from, to, message) in [
            (
                r#""adult_roles": { "PAR1": "INV" }"#,
                r#""adult_roles": {}"#,
                "adult speaker PAR1 missing from adult_roles",
            ),
            (
                r#""adult_roles": { "PAR1": "INV" }"#,
                r#""adult_roles": { "PAR1": "INV", "PAR0": "MOT" }"#,
                "adult_roles names speaker PAR0, which speaker_mapping did not rule adult",
            ),
            (
                r#""PAR1": "adult" },
      "adult_roles": { "PAR1": "INV" }"#,
                r#""PAR1": "drop" },
      "adult_roles": {}"#,
                "judgment has merge_applicable=true but no adult speaker",
            ),
        ] {
            let s = VALID.replace(from, to);
            assert_ne!(s, VALID, "the fixture edit must apply");
            let error = serde_json::from_str::<HolisticJudgment>(&s)
                .expect_err("a contradictory judgment must not decode");
            assert!(
                error.to_string().contains(message),
                "expected {message:?}, got {error}"
            );
        }
    }

    /// Guards: Unrecognized provider verdict text fails judgment decoding.
    /// Kind: boundary
    /// Not a type: HolisticJudgment has private admitted fields and Adult carries its required
    ///   role. Contradictions are refused by decoding before any consumer can inspect a judgment.
    ///   The literal alien token cannot become a supported Child Adult or Drop verdict.
    /// State: none
    /// Concurrency: none
    #[test]
    fn rejects_unknown_speaker_verdict() {
        let s = VALID.replace("\"adult\"", "\"alien\"");
        assert!(serde_json::from_str::<HolisticJudgment>(&s).is_err());
    }
}
