//! `%sin` dependent-tier model for gesture and sign annotations.
//!
//! CHAT reference anchors:
//! - [Gestures](https://talkbank.org/0info/manuals/CHAT.html#Gestures)
//! - [Sign language coding](https://talkbank.org/0info/manuals/CHAT.html#SignLanguage)

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift};

use super::super::WriteChat;
use super::SinItem;
use crate::model::NonEmptyVec;
use crate::validation::Validate;

/// Gesture and sign annotation tier (%sin).
///
/// Records gestures, pointing, and sign language that accompany speech.
/// Each token corresponds to one word in the main tier, capturing the
/// non-verbal communication that occurs simultaneously with speech.
///
/// # Alignment
///
/// The %sin tier aligns 1-to-1 with alignable main tier content:
/// - One sign slot per eligible word, action or sign group
/// - Use `0` for words without gestures
///
/// # Token Format
///
/// Gesture codes follow the pattern `g:referent:type`:
/// - **g**: Gesture marker
/// - **referent**: Object/person the gesture refers to (e.g., "ball", "mom", "toy")
/// - **type**: Gesture type (e.g., "dpoint" for deictic point, "hold", "give")
///
/// Multiple gestures for one word use special brackets: `〔g:x g:y〕`
///
/// # Research Applications
///
/// - **Child development**: Track gesture-speech integration
/// - **Communication disorders**: Document gestural compensation
/// - **Sign language**: Record sign-speech bilingualism
/// - **Multimodal analysis**: Study gesture-speech timing and meaning
///
/// # CHAT Manual Reference
///
/// - [Gesture Coding](https://talkbank.org/0info/manuals/CHAT.html#Gestures)
///
/// # Examples
///
/// ```
/// use talkbank_model::Location;
/// use talkbank_model::model::{NonEmptyVec, SinItem, SinTier, SinToken};
///
/// // Child points to ball while saying "ball"
/// let item = SinItem::Token(SinToken::new("g:ball:dpoint").expect("nonempty gesture token"));
/// let sin = SinTier::new(Location::Unlocated, NonEmptyVec::new(item, []));
/// ```
///
/// **CHAT format:**
/// ```text
/// *CHI: ball .
/// %sin: g:ball:dpoint
/// ```
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
pub struct SinTier {
    /// Gesture/sign items aligned with main tier.
    ///
    /// Each item represents the gesture(s) accompanying one word:
    /// - `SinItem::Token` - Single gesture or no gesture ("0")
    /// - `SinItem::SinGroup` - Multiple gestures
    ///
    /// Item order matches main tier word order.
    pub items: NonEmptyVec<SinItem>,

    /// Source span for error reporting (not serialized to JSON)
    #[serde(skip, default = "crate::Location::unlocated")]
    #[schemars(skip)]
    pub location: crate::Location,
}

impl SinTier {
    /// Constructs a `%sin` tier from a nonempty sequence of gesture/sign items.
    pub fn new(location: impl Into<crate::Location>, items: NonEmptyVec<SinItem>) -> Self {
        Self {
            items,
            location: location.into(),
        }
    }

    /// Number of alignment slots represented in this tier.
    #[must_use]
    pub fn item_count(&self) -> usize {
        self.items.len()
    }

    /// The item at a position in this tier's own index space, such as a
    /// main-tier alignment hands out. `None` past the end.
    #[must_use]
    pub fn item(&self, index: crate::alignment::SinItemIndex) -> Option<&SinItem> {
        self.items.get(index.as_usize())
    }
}

impl WriteChat for SinTier {
    /// Serializes one full `%sin` line.
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_str("%sin:\t")?;
        for (i, item) in self.items.iter().enumerate() {
            if i > 0 {
                w.write_char(' ')?;
            }
            item.write_chat(w)?;
        }
        Ok(())
    }
}

impl Validate for SinTier {
    /// Validate deserialized token text with this tier's source location.
    fn validate(
        &self,
        context: &crate::validation::ValidationContext,
        errors: &impl crate::ErrorSink,
    ) {
        let tier_context = context.clone().with_field_location(self.location);
        for item in &self.items {
            item.validate(&tier_context, errors);
        }
    }
}
