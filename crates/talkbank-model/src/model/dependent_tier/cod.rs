//! Coding-tier syntax and admission for research-specific codes.
//!
//! Reference: <https://talkbank.org/0info/manuals/CHAT.html#Coding_Tier>

use super::coding_parts::coding_items;
use super::{BulletContent, CodingItem, WriteChat};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift};

/// The CHAT coding tier (`%cod`).
///
/// The coding view exposes dollar-prefixed tokens and preserves literal text,
/// media bullets and physical-line continuations. A selector such as `<w4>`
/// remains in the text; interpretation of codes and selectors belongs to
/// the research project that supplied them.
///
/// ```
/// use talkbank_model::{Location, model::{CodTier, CodingItem}};
///
/// let tier = CodTier::from_text(Location::Unlocated, "<w4> $LEX $MLU=6")?;
/// for item in tier.items() {
///     if let CodingItem::Code(code) = item {
///         println!("{}", code.as_str());
///     }
/// }
/// # Ok::<(), talkbank_model::model::InvalidBulletText>(())
/// ```
#[talkbank_derive::chat_model(construct("Coding_Tier", "cod_dependent_tier"))]
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
pub struct CodTier {
    /// Coding content with optional word indices and inline bullets.
    content: BulletContent,

    /// Source span for error reporting (not serialized to JSON)
    #[serde(skip, default = "crate::Location::unlocated")]
    #[schemars(skip)]
    pub location: crate::Location,
}

impl CodTier {
    /// Constructs a `%cod` tier from parsed bullet-aware content.
    pub fn new(location: impl Into<crate::Location>, content: BulletContent) -> Self {
        Self {
            content,
            location: location.into(),
        }
    }

    /// Convenience constructor for simple `%cod` text payloads.
    ///
    /// Use [`Self::new`] when callers already have parsed [`BulletContent`].
    ///
    /// # Errors
    /// Returns [`super::InvalidBulletText`] for CR, LF or a media delimiter;
    /// use explicit continuation, bullet or picture segments.
    pub fn from_text(
        location: impl Into<crate::Location>,
        text: impl Into<smol_str::SmolStr>,
    ) -> Result<Self, super::InvalidBulletText> {
        BulletContent::from_text(text).map(|content| Self::new(location, content))
    }

    /// The coding sequence in written order, read from the body on each
    /// call.
    pub fn items(&self) -> impl Iterator<Item = CodingItem<'_>> {
        coding_items(&self.content)
    }

    /// Borrow the underlying bullet-aware body for shared inline validation
    /// and serialization.
    #[must_use]
    pub const fn content(&self) -> &BulletContent {
        &self.content
    }

    /// Returns `true` when no serializable coding payload is present.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.content().is_empty()
    }

    /// Allocating helper that writes `%cod:\t...` into a `String`.
    #[must_use]
    pub fn to_chat(&self) -> String {
        crate::model::ChatString::render(|w| self.write_chat(w))
    }
}

impl WriteChat for CodTier {
    /// Serializes one full `%cod` line.
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_str("%cod:\t")?;
        self.content().write_chat(w)
    }
}
