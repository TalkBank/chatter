//! `SpeakerCode` model and validation helpers.
//!
//! Speaker identifiers are interned (`Arc<str>`) for reuse across large corpora.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Speaker_Codes>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Participants_Header>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>

use crate::validation::{Validate, ValidationContext};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use talkbank_derive::{SemanticEq, SpanShift};

/// Interned speaker identifier used by main-tier prefixes and participant headers.
///
/// Speaker codes identify participants in:
/// - main tiers (`*CHI:`)
/// - participant-related headers (`@Participants`, `@ID`, `@Birth of ...`)
///
/// ## Memory Optimization
///
/// This type uses `Arc<str>` with interning for memory efficiency:
/// - All codes are interned through a global interner
/// - Standard codes (CHI, MOT, FAT, etc.) are pre-populated on first use
/// - Cloning is O(1) (atomic reference count increment)
/// - Multiple occurrences of the same code share a single Arc
///
/// This reduces memory usage by 10-50MB for large corpora.
///
/// # Common Usage
///
/// **In main tiers:**
/// - `*CHI:` - Utterance by child participant
/// - `*MOT:` - Utterance by mother
/// - `*FAT:` - Utterance by father
///
/// **In headers:**
/// - `@Participants:` - Lists all speaker codes with names and roles
/// - `@ID:` - Detailed participant information
/// - `@Birth of SPK:` - Participant-specific metadata
/// - `@Language of SPK:` - Participant language
///
/// # CHAT Format Examples
///
/// ```text
/// @Participants: CHI Target_Child, MOT Mother, FAT Father, INV Investigator
/// @ID: eng|Corpus|CHI|2;06.15|male|||Target_Child|||
/// @Birth of CHI: 15-JAN-2015
/// *CHI: I want cookie.
/// *MOT: here you go.
/// *FAT: what do you say?
/// *CHI: thank you!
/// ```
///
/// # Common Codes
///
/// **Family members:**
/// - `CHI` - Target child (primary participant)
/// - `MOT` - Mother
/// - `FAT` - Father
/// - `BRO` - Brother
/// - `SIS` - Sister
/// - `GRA` - Grandmother
/// - `GRF` - Grandfather
///
/// **Research roles:**
/// - `INV` - Investigator/Researcher
/// - `EXP` - Experimenter
/// - `OBS` - Observer
/// - `CAM` - Cameraman
///
/// **Other:**
/// - `TEA` - Teacher
/// - `DOC` - Doctor
/// - `NUR` - Nurse
/// - `UNK` - Unknown speaker
/// - `ENV` - Environment (background noise, etc.)
///
/// # Format Rules (validator)
///
/// - max length: 7 characters
/// - reserved chars: colon (the tier delimiter) and whitespace
/// - other characters remain representable for legacy and international data
///
/// # References
///
/// - [CHAT Manual: Speaker Codes](https://talkbank.org/0info/manuals/CHAT.html#Speaker_Codes)
/// - [Main Tier Format](https://talkbank.org/0info/manuals/CHAT.html#Utterances)
/// - [Participants Header](https://talkbank.org/0info/manuals/CHAT.html#Participants_Header)
#[derive(
    Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq, Hash, SemanticEq, SpanShift,
)]
#[serde(transparent)]
pub struct SpeakerCode(Arc<str>);

impl SpeakerCode {
    /// Construct and intern a speaker identifier.
    ///
    /// Interning keeps repeated speaker codes pointer-shared across the model,
    /// which materially reduces memory footprint for large corpora.
    pub fn new(value: impl AsRef<str>) -> Self {
        let s = value.as_ref();
        Self(crate::model::speaker_interner().intern(s))
    }

    /// Borrow as `&str`.
    ///
    /// This is the preferred accessor for validation and formatting code that
    /// should not depend on the internal `Arc<str>` representation.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl crate::model::WriteChat for SpeakerCode {
    /// Writes the raw speaker identifier exactly as stored.
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_str(&self.0)
    }
}

impl std::fmt::Display for SpeakerCode {
    /// Displays the interned speaker identifier text.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::ops::Deref for SpeakerCode {
    type Target = str;

    /// Exposes this code as `&str` for generic string APIs.
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl AsRef<str> for SpeakerCode {
    /// Borrows this code as `&str`.
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl From<String> for SpeakerCode {
    /// Interns an owned identifier as a `SpeakerCode`.
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

impl From<&str> for SpeakerCode {
    /// Interns a borrowed identifier as a `SpeakerCode`.
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl std::borrow::Borrow<str> for SpeakerCode {
    /// Supports hashmap/set lookups keyed by `str`.
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl Validate for SpeakerCode {
    /// Enforces CHAT speaker-id constraints used by parser/validator compatibility checks.
    fn validate(&self, _context: &ValidationContext, errors: &impl crate::ErrorSink) {
        crate::validation::check_speaker_id(self.as_str(), crate::Location::Unlocated, errors);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Test concurrency codes-speaker-isolation: the interner synchronizes access. Tests do not
    // reset it or depend on population size or insertion order.

    // Test state codes-speaker-state: the real synchronized speaker interner provides allocation
    // identity. Diagnostic collectors and tokens are local values.

    /// Direct validation uses the same E307 structural rule as headers and
    /// main tiers instead of assigning unrelated parser/relationship codes.
    /// Guards: Overlong and colon-bearing speaker tokens emit the canonical `InvalidSpeaker` code
    ///   once.
    /// Kind: boundary
    /// Not a type: `SpeakerCode` preserves observed tokens and shared structural validation decides
    ///   whether they are valid speaker identifiers. Raw recovery tokens can remain representable,
    ///   so validator attribution and diagnostic count require observation.
    /// State: [codes-speaker-state]
    /// Concurrency: [codes-speaker-isolation]
    #[test]
    fn direct_validation_reports_canonical_structural_code() {
        for malformed in ["CHILDREN", "CH:I"] {
            let code = SpeakerCode::new(malformed);
            let errors = crate::ErrorCollector::new();

            code.validate(&ValidationContext::default(), &errors);

            let diagnostics = errors.into_vec();
            assert_eq!(
                diagnostics.len(),
                1,
                "unexpected diagnostics: {diagnostics:?}"
            );
            assert_eq!(diagnostics[0].code, crate::ErrorCode::InvalidSpeaker);
        }
    }

    /// Non-ASCII is invalid independently of length. Seven scalar values must
    /// not acquire a second, byte-count-based length error.
    /// Guards: A non-ASCII speaker token emits the ASCII diagnostic without a spurious length
    ///   error.
    /// Kind: policy
    /// Not a type: `SpeakerCode` preserves observed tokens and shared structural validation decides
    ///   whether they are valid speaker identifiers. Failure precedence over actual Unicode input
    ///   is a semantic choice.
    /// State: [codes-speaker-state]
    /// Concurrency: [codes-speaker-isolation]
    #[test]
    fn direct_validation_rejects_unicode_without_inventing_a_length_error() {
        let code = SpeakerCode::new("ÄBCDEFG");
        let errors = crate::ErrorCollector::new();

        code.validate(&ValidationContext::default(), &errors);

        let diagnostics = errors.into_vec();
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].code, crate::ErrorCode::InvalidSpeaker);
        assert!(diagnostics[0].message.contains("ASCII"));
    }

    /// Standard speaker codes are interned to shared allocations.
    ///
    /// This verifies pre-seeded interner behavior for the most frequent labels.
    /// Guards: Repeated CHI tokens share one backing allocation.
    /// Kind: measurement
    /// Not a type: `SpeakerCode` preserves observed tokens and shared structural validation decides
    ///   whether they are valid speaker identifiers. An Arc field cannot prove that two constructor
    ///   calls reuse the same allocation.
    /// State: [codes-speaker-state]
    /// Concurrency: [codes-speaker-isolation]
    #[test]
    fn test_standard_codes_are_interned() {
        let chi1 = SpeakerCode::new("CHI");
        let chi2 = SpeakerCode::new("CHI");

        // Same Arc (pointer equality)
        assert!(Arc::ptr_eq(&chi1.0, &chi2.0));
        assert_eq!(chi1.as_str(), "CHI");
    }

    /// Unknown speaker codes are also interned after first insertion.
    ///
    /// Runtime-added values should still preserve pointer-sharing semantics.
    /// Guards: Repeated custom XYZ tokens share storage.
    /// Kind: measurement
    /// Not a type: `SpeakerCode` preserves observed tokens and shared structural validation decides
    ///   whether they are valid speaker identifiers. Custom keys exercise actual interner insertion
    ///   and reuse beyond prepopulated names.
    /// State: [codes-speaker-state]
    /// Concurrency: [codes-speaker-isolation]
    #[test]
    fn test_custom_codes_are_interned() {
        let custom1 = SpeakerCode::new("XYZ");
        let custom2 = SpeakerCode::new("XYZ");

        // Same Arc (runtime interned)
        assert!(Arc::ptr_eq(&custom1.0, &custom2.0));
        assert_eq!(custom1.as_str(), "XYZ");
    }

    /// Different speaker codes must remain distinct interned values.
    ///
    /// This avoids accidental aliasing between unrelated participants.
    /// Guards: CHI and MOT retain distinct values and backing storage.
    /// Kind: measurement
    /// Not a type: `SpeakerCode` preserves observed tokens and shared structural validation decides
    ///   whether they are valid speaker identifiers. Correct key lookup and distinct allocation
    ///   identity remain actual interner observations.
    /// State: [codes-speaker-state]
    /// Concurrency: [codes-speaker-isolation]
    #[test]
    fn test_different_codes() {
        let chi = SpeakerCode::new("CHI");
        let mot = SpeakerCode::new("MOT");

        // Different Arcs
        assert!(!Arc::ptr_eq(&chi.0, &mot.0));
        assert_ne!(chi, mot);
    }

    /// `From<String>` delegates to the same interning path as `new`.
    ///
    /// Owned-string callers should observe identical behavior to borrowed input.
    /// Guards: The owned speaker conversion preserves CHI.
    /// Kind: boundary
    /// Not a type: `SpeakerCode` preserves observed tokens and shared structural validation decides
    ///   whether they are valid speaker identifiers. The From adapter still needs to preserve the
    ///   supplied raw token.
    /// State: [codes-speaker-state]
    /// Concurrency: [codes-speaker-isolation]
    #[test]
    fn test_from_string() {
        let code = SpeakerCode::from("CHI".to_string());
        assert_eq!(code.as_str(), "CHI");
    }

    /// `From<&str>` constructs interned speaker codes from literals.
    ///
    /// This keeps tests and hand-built fixtures concise and consistent.
    /// Guards: The borrowed speaker conversion preserves MOT.
    /// Kind: boundary
    /// Not a type: `SpeakerCode` preserves observed tokens and shared structural validation decides
    ///   whether they are valid speaker identifiers. Borrowed input must pass through the correct
    ///   public token adapter.
    /// State: [codes-speaker-state]
    /// Concurrency: [codes-speaker-isolation]
    #[test]
    fn test_from_str() {
        let code = SpeakerCode::from("MOT");
        assert_eq!(code.as_str(), "MOT");
    }
}
