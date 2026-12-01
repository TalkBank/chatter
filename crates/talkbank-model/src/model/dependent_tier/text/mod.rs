//! Text-based dependent tiers for CHAT transcripts.
//!
//! Text tiers provide free-form textual annotations for various purposes:
//! comments, explanations, addressee information, speech acts, situational context, etc.
//!
//! # CHAT Format References
//!
//! - [Comment Tier](https://talkbank.org/0info/manuals/CHAT.html#Comment_Tier)
//! - [Explanation Tier](https://talkbank.org/0info/manuals/CHAT.html#Explanation_Tier)
//! - [Addressee Tier](https://talkbank.org/0info/manuals/CHAT.html#Addressee_Tier)
//! - [Dependent Tiers](https://talkbank.org/0info/manuals/CHAT.html#DependentTiers)

use super::{BulletContent, WriteChat};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift};

macro_rules! define_text_tier {
    ($(#[$meta:meta])* $name:ident, $prefix:expr) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift)]
        pub struct $name {
            /// Tier content with optional inline bullets and picture references.
            pub content: BulletContent,

            /// Source span for error reporting (not serialized to JSON)
            #[serde(skip, default = "crate::Location::unlocated")]
            #[schemars(skip)]
            pub location: crate::Location,
        }

        impl $name {
            /// Constructs a text-dependent tier from parsed bullet-aware content.
            ///
            /// This is the canonical constructor for parser output because it preserves
            /// inline bullet boundaries and media references exactly as parsed.
            pub fn new(location: impl Into<crate::Location>, content: BulletContent) -> Self {
                Self {
                    content,
                    location: location.into(),
                }
            }

            /// Convenience constructor for plain text payloads.
            ///
            /// Use [`Self::new`] when callers already have parsed [`BulletContent`].
            /// This helper is mainly for tests and hand-built model values.
            ///
            /// # Errors
            /// Returns [`super::InvalidBulletText`] for CR, LF or a media
            /// delimiter. Use explicit continuation, bullet or picture segments.
            pub fn from_text(location: impl Into<crate::Location>, text: impl Into<smol_str::SmolStr>) -> Result<Self, super::InvalidBulletText> {
                Ok(Self {
                    content: BulletContent::from_text(text)?,
                    location: location.into(),
                })
            }

            /// Returns `true` when no serializable payload is present.
            ///
            /// Emptiness follows [`BulletContent::is_empty`], so a single empty text
            /// segment is treated the same as a missing payload.
            pub fn is_empty(&self) -> bool {
                self.content.is_empty()
            }

            /// Allocating helper that writes `%tag:\t...` into a `String`.
            ///
            /// Prefer [`WriteChat::write_chat`] in streaming contexts to avoid
            /// intermediate allocation.
            pub fn to_chat(&self) -> String {
                crate::model::ChatString::render(|w| self.write_chat(w))
            }
        }

        impl WriteChat for $name {
            /// Serializes one full dependent-tier line for this tier type.
            ///
            /// The `%tag:\t` prefix is fixed per tier type, and payload emission is
            /// delegated to [`BulletContent`] to preserve inline timing markers.
            fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
                w.write_str(concat!("%", $prefix, ":\t"))?;
                self.content.write_chat(w)
            }
        }
    };
}

define_text_tier!(
    /// Comment tier (%com).
    ///
    /// Free-form comments about the utterance, situation, or transcript.
    /// Used for annotations, clarifications, and contextual notes.
    ///
    /// # CHAT Format Example
    ///
    /// ```text
    /// *CHI: I want cookie .
    /// %com: child is pointing at cookie jar
    /// ```
    ///
    /// # References
    ///
    /// - [Comment Tier](https://talkbank.org/0info/manuals/CHAT.html#Comment_Tier)
    ComTier,
    "com"
);

define_text_tier!(
    /// Explanation/expansion tier (%exp).
    ///
    /// Provides explanations or expansions of the utterance content.
    /// Often used to clarify ambiguous or incomplete speech.
    ///
    /// # CHAT Format Example
    ///
    /// ```text
    /// *CHI: xxx .
    /// %exp: child said something unintelligible about the toy
    /// ```
    ///
    /// # References
    ///
    /// - [Explanation Tier](https://talkbank.org/0info/manuals/CHAT.html#Explanation_Tier)
    ExpTier,
    "exp"
);

define_text_tier!(
    /// Addressee tier (%add).
    ///
    /// Specifies who the utterance is directed to.
    /// Useful in multi-party conversations.
    ///
    /// # CHAT Format Example
    ///
    /// ```text
    /// *MOT: come here !
    /// %add: CHI
    /// ```
    ///
    /// # References
    ///
    /// - [Addressee Tier](https://talkbank.org/0info/manuals/CHAT.html#Addressee_Tier)
    AddTier,
    "add"
);

define_text_tier!(
    /// Speech act tier (%spa).
    ///
    /// Codes the communicative function or speech act of the utterance
    /// (e.g., request, assertion, question, directive).
    ///
    /// # CHAT Format Example
    ///
    /// ```text
    /// *CHI: cookie ?
    /// %spa: $REQ:OBJ
    /// ```
    ///
    /// # References
    ///
    /// - [Speech Act Tier](https://talkbank.org/0info/manuals/CHAT.html#SpeechAct_Tier)
    SpaTier,
    "spa"
);

define_text_tier!(
    /// Situation tier (%sit).
    ///
    /// Describes the situational context or setting of the utterance.
    ///
    /// # CHAT Format Example
    ///
    /// ```text
    /// *MOT: let's eat .
    /// %sit: family sitting at dinner table
    /// ```
    ///
    /// # References
    ///
    /// - [Situation Tier](https://talkbank.org/0info/manuals/CHAT.html#Situation_Tier)
    SitTier,
    "sit"
);

define_text_tier!(
    /// Gesture position extended tier (%gpx).
    ///
    /// Extended gesture position coding for detailed gesture analysis.
    ///
    /// # CHAT Format Example
    ///
    /// ```text
    /// *CHI: that one .
    /// %gpx: pointing with right index finger
    /// ```
    ///
    /// # References
    ///
    /// - [Gesture Position Tier](https://talkbank.org/0info/manuals/CHAT.html#GesturePosition_Tier)
    GpxTier,
    "gpx"
);

define_text_tier!(
    /// Intonation tier (%int).
    ///
    /// Codes intonational contours and prosodic patterns.
    ///
    /// # CHAT Format Example
    ///
    /// ```text
    /// *CHI: really ?
    /// %int: high rising intonation
    /// ```
    ///
    /// # References
    ///
    /// - [Intonational Tier](https://talkbank.org/0info/manuals/CHAT.html#Intonational_Tier)
    IntTier,
    "int"
);

#[cfg(test)]
mod tests {
    use super::*;

    /// `%com` tier round-trips plain text payloads.
    ///
    /// This guards the macro-generated prefix and payload serializer wiring.
    /// Guards: Comment text serializes with the COM label.
    /// Kind: wire
    /// Not a type: Distinct tier wrappers share admitted `BulletContent` while each owns its emitted
    ///   tier prefix. The This-is-a-comment payload must retain its exact percent-com prefix and
    ///   lexical spacing.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_com_tier() -> Result<(), Box<dyn std::error::Error>> {
        let tier = ComTier::from_text(crate::Location::Unlocated, "This is a comment")
            .map_err(|error| format!("physical-line text: {error:?}"))?;
        assert_eq!(tier.to_chat(), "%com:\tThis is a comment");
        assert!(!tier.is_empty());
        Ok(())
    }

    /// `%exp` tier round-trips plain text payloads.
    ///
    /// This ensures explanations are emitted verbatim with the `%exp` prefix.
    /// Guards: Explanation text serializes with the EXP label.
    /// Kind: wire
    /// Not a type: Distinct tier wrappers share admitted `BulletContent` while each owns its emitted
    ///   tier prefix. The Explanation-text payload must retain its exact percent-exp prefix and
    ///   case.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_exp_tier() -> Result<(), Box<dyn std::error::Error>> {
        let tier = ExpTier::from_text(crate::Location::Unlocated, "Explanation text")
            .map_err(|error| format!("physical-line text: {error:?}"))?;
        assert_eq!(tier.to_chat(), "%exp:\tExplanation text");
        assert!(!tier.is_empty());
        Ok(())
    }

    /// `%add` tier round-trips plain text payloads.
    ///
    /// The test protects the shared macro path for addressee-tier formatting.
    /// Guards: Addressee text serializes with the ADD label.
    /// Kind: wire
    /// Not a type: Distinct tier wrappers share admitted `BulletContent` while each owns its emitted
    ///   tier prefix. The MOT payload must emit the addressee prefix through its generated wrapper.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_add_tier() -> Result<(), Box<dyn std::error::Error>> {
        let tier = AddTier::from_text(crate::Location::Unlocated, "MOT")
            .map_err(|error| format!("physical-line text: {error:?}"))?;
        assert_eq!(tier.to_chat(), "%add:\tMOT");
        assert!(!tier.is_empty());
        Ok(())
    }

    /// `%spa` tier round-trips plain text payloads.
    ///
    /// This confirms speech-act codes are preserved as plain text content.
    /// Guards: Speech-act text serializes with the SPA label.
    /// Kind: wire
    /// Not a type: Distinct tier wrappers share admitted `BulletContent` while each owns its emitted
    ///   tier prefix. The DECL payload must emit the speech-act prefix without reinterpretation.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_spa_tier() -> Result<(), Box<dyn std::error::Error>> {
        let tier = SpaTier::from_text(crate::Location::Unlocated, "DECL")
            .map_err(|error| format!("physical-line text: {error:?}"))?;
        assert_eq!(tier.to_chat(), "%spa:\tDECL");
        assert!(!tier.is_empty());
        Ok(())
    }

    /// `%sit` tier round-trips plain text payloads.
    ///
    /// It verifies that contextual descriptions serialize without transformation.
    /// Guards: Situation text serializes with the SIT label.
    /// Kind: wire
    /// Not a type: Distinct tier wrappers share admitted `BulletContent` while each owns its emitted
    ///   tier prefix. The at-the-table payload must retain its exact situation prefix and spaces.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_sit_tier() -> Result<(), Box<dyn std::error::Error>> {
        let tier = SitTier::from_text(crate::Location::Unlocated, "at the table")
            .map_err(|error| format!("physical-line text: {error:?}"))?;
        assert_eq!(tier.to_chat(), "%sit:\tat the table");
        assert!(!tier.is_empty());
        Ok(())
    }

    /// `%gpx` tier round-trips plain text payloads.
    ///
    /// This keeps gesture-description tier formatting aligned with other macro-generated tiers.
    /// Guards: Gesture text serializes with the GPX label.
    /// Kind: wire
    /// Not a type: Distinct tier wrappers share admitted `BulletContent` while each owns its emitted
    ///   tier prefix. The looks-at-chicken payload must retain its exact gesture-description
    ///   prefix.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_gpx_tier() -> Result<(), Box<dyn std::error::Error>> {
        let tier = GpxTier::from_text(crate::Location::Unlocated, "looks at chicken")
            .map_err(|error| format!("physical-line text: {error:?}"))?;
        assert_eq!(tier.to_chat(), "%gpx:\tlooks at chicken");
        assert!(!tier.is_empty());
        Ok(())
    }

    /// `%int` tier round-trips plain text payloads.
    ///
    /// The test ensures prosodic notes are emitted verbatim with the `%int` prefix.
    /// Guards: Intonation text serializes with the INT label.
    /// Kind: wire
    /// Not a type: Distinct tier wrappers share admitted `BulletContent` while each owns its emitted
    ///   tier prefix. The draws-out-the-letter-h payload must retain its exact intonation prefix.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_int_tier() -> Result<(), Box<dyn std::error::Error>> {
        let tier = IntTier::from_text(crate::Location::Unlocated, "draws out the letter h")
            .map_err(|error| format!("physical-line text: {error:?}"))?;
        assert_eq!(tier.to_chat(), "%int:\tdraws out the letter h");
        assert!(!tier.is_empty());
        Ok(())
    }
}
