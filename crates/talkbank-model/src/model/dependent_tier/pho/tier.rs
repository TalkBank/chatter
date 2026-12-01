//! `%pho`/`%mod` tier model and container types.
//!
//! CHAT reference anchors:
//! - [Phonology tier](https://talkbank.org/0info/manuals/CHAT.html#Phonology_Tier)
//! - [Model phonology](https://talkbank.org/0info/manuals/CHAT.html#Model_Phonology)

use super::{PhoItem, WriteChat};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::ops::Deref;
use talkbank_derive::{SemanticEq, SpanShift};

/// Content and source location of a `%pho` or `%mod` tier.
///
/// The enclosing [`DependentTier`](crate::DependentTier) variant owns identity.
/// This body cannot choose a CHAT prefix or an alignment diagnostic family.
/// Main-to-phonology membership is defined by the shared Pho positional domain;
/// companion reconstruction uses the separate admitted Phon source projection.
///
/// ```
/// use talkbank_model::{DependentTier, Location, PhoItem, PhoTier, PhoWord, WriteChat};
/// let word = PhoWord::new(Location::Unlocated, "fwi").expect("one phonological word");
/// let body = PhoTier::new(Location::Unlocated, vec![PhoItem::Word(word)]);
/// let tier = DependentTier::Pho(body);
/// assert_eq!(tier.to_chat_string(), "%pho:\tfwi");
/// ```
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
#[serde(deny_unknown_fields)]
pub struct PhoTier {
    /// Phonological content items aligned with main tier.
    ///
    /// Each item (word or group) aligns with alignable main tier content.
    /// Item order matches main tier word order.
    pub items: PhoItems,

    /// Source span for error reporting (not serialized to JSON)
    #[serde(skip, default = "crate::Location::unlocated")]
    #[schemars(skip)]
    pub location: crate::Location,
}

impl PhoTier {
    /// Constructs a body; wrap it in `DependentTier::Pho` or `::Mod` for identity.
    pub fn new(location: impl Into<crate::Location>, items: Vec<PhoItem>) -> Self {
        Self {
            items: items.into(),
            location: location.into(),
        }
    }

    /// Number of alignment slots represented in this tier.
    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` when the tier carries no items.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Write tier content only (items), without the tier prefix (%pho:\t).
    ///
    /// This is used for roundtrip testing against golden data that contains
    /// content-only, and for the `TreeSitterParser` API which expects content-only input.
    pub fn write_content<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        for (i, item) in self.items.iter().enumerate() {
            if i > 0 {
                w.write_char(' ')?;
            }
            item.write_chat(w)?;
        }
        Ok(())
    }

    /// Allocating helper that writes content-only payload into a `String`.
    #[must_use]
    pub fn to_content(&self) -> String {
        crate::model::ChatString::render(|w| self.write_content(w))
    }
}

/// Ordered phonological items for one `%pho`/`%mod` tier line.
///
/// # Reference
///
/// - [Phonology tier](https://talkbank.org/0info/manuals/CHAT.html#Phonology_Tier)
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
#[serde(transparent)]
#[schemars(transparent)]
pub struct PhoItems(Vec<PhoItem>);

crate::collection_newtype_ops!(PhoItems, PhoItem);

impl PhoItems {
    /// Wraps ordered `%pho/%mod` items without reinterpreting alignment.
    pub const fn new(items: Vec<PhoItem>) -> Self {
        Self(items)
    }

    /// Returns `true` when this item list is empty.
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Deref for PhoItems {
    type Target = Vec<PhoItem>;

    /// Exposes the underlying items for read-only collection operations.
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl From<Vec<PhoItem>> for PhoItems {
    /// Wraps a raw item vector as `PhoItems`.
    fn from(items: Vec<PhoItem>) -> Self {
        Self(items)
    }
}
