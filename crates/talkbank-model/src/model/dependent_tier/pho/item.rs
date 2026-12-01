//! Item-level types for `%pho` and `%mod` dependent tiers.
//!
//! CHAT reference anchors:
//! - [Phonology tier](https://talkbank.org/0info/manuals/CHAT.html#Phonology_Tier)
//! - [Model phonology](https://talkbank.org/0info/manuals/CHAT.html#Model_Phonology)
//! - [IPA usage](https://talkbank.org/0info/manuals/CHAT.html#IPA)

use super::{PhoWord, WriteChat};
use crate::model::{EmptyCollection, NonEmptyVec};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift};

/// Phonological tier content item
///
/// Represents a single item in a %pho or %mod tier, which can be:
/// - A simple phonological word (e.g., `həˈloʊ`)
/// - A compound word (e.g., `foo+bar`)
/// - A phonological group containing multiple words (e.g., `‹a b c›`)
///
/// # Item Types
///
/// **Word**: Single phonological transcription aligning with one main tier word
/// ```text
/// *CHI: hello .
/// %pho: həˈloʊ .
/// ```
///
/// **Group**: Multiple phonological words grouped together using `‹...›` brackets.
/// Used when multiple phonological units correspond to a single orthographic word
/// or when capturing detailed prosodic boundaries.
/// ```text
/// *CHI: wanna .
/// %pho: ‹wɑ nə› .
/// ```
///
/// # Alignment
///
/// Each `PhoItem` aligns with one alignable unit in the main tier:
/// - Words (including annotated words) → `PhoItem::Word` or `PhoItem::Group`
/// - A terminator written on the tier is read as a `PhoItem::Word` like any
///   other token. Under the Phon specification (D8) such a word has no base
///   glyph, so it is refused as a source word (E773), whether or not a Phon
///   companion tier reads this tier.
/// - A main-tier pause → a pause token at the same position (E775 when it
///   stands elsewhere)
/// - Retraces and events → NOT aligned (no corresponding `PhoItem`)
///
/// # CHAT Format Examples
///
/// Simple word:
/// ```text
/// həˈloʊ
/// ```
///
/// Phonological group:
/// ```text
/// ‹wɑ nə›
/// ```
///
/// Multiple items in tier:
/// ```text
/// %pho: aɪ wɑnt ‹θri kʊ kiz› .
/// ```
///
/// # References
///
/// - [Phonology Tier](https://talkbank.org/0info/manuals/CHAT.html#Phonology_Tier)
/// - [Model Phonology](https://talkbank.org/0info/manuals/CHAT.html#Model_Phonology)
/// - [IPA Usage](https://talkbank.org/0info/manuals/CHAT.html#IPA)
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, SemanticEq, SpanShift)]
#[serde(untagged)]
pub enum PhoItem {
    /// Phonological group `‹...›` containing multiple words
    /// Note: Must come FIRST in untagged enum to match arrays before strings
    Group(PhoGroupWords),

    /// Simple phonological word or token
    Word(PhoWord),
}

impl PhoItem {
    /// Where the item was written: a word's own bytes, or a group's from its
    /// first word through its last. A group with an unlocated endpoint is unlocated, never given a guessed extent.
    #[must_use]
    pub fn location(&self) -> crate::Location {
        match self {
            Self::Word(word) => word.location(),
            Self::Group(group) => {
                let words = group.words();
                match (words.first().location(), words.last().location()) {
                    (crate::Location::Located(first), crate::Location::Located(last)) => {
                        crate::Span::new(first.start(), last.end()).into()
                    }
                    (crate::Location::Located(_) | crate::Location::Unlocated, _) => {
                        crate::Location::Unlocated
                    }
                }
            }
        }
    }
}

#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
#[serde(transparent)]
#[schemars(transparent)]
/// The words of a phonological group `‹...›`: at least one.
///
/// A group with no word has no meaning and no grammar production, so the
/// type cannot hold one. Both parsers build a group from the first word they
/// read and whatever follows it; JSON is a plain array, an empty array is
/// refused on input (with a message that says a group needs a word), and
/// the schema says `minItems: 1`. No reader checks for emptiness, and the
/// type does not dereference to a slice, so `is_empty` is not a question
/// that can be put to it: read the words through [`Self::words`].
///
/// # Reference
///
/// - [Phonology tier](https://talkbank.org/0info/manuals/CHAT.html#Phonology_Tier)
pub struct PhoGroupWords(NonEmptyVec<PhoWord>);

impl PhoGroupWords {
    /// A group of these words, in order. Order is preserved exactly because
    /// serialization and alignment depend on token position.
    ///
    /// The argument is already nonempty, so this cannot fail and cannot
    /// build an empty group. A caller holding a plain `Vec` goes through
    /// `TryFrom`, which refuses the empty one.
    #[must_use]
    pub const fn new(words: NonEmptyVec<PhoWord>) -> Self {
        Self(words)
    }

    /// The words, with the proof that there is at least one: `first()` on
    /// the result is total.
    #[must_use]
    pub const fn words(&self) -> &NonEmptyVec<PhoWord> {
        &self.0
    }

    /// Borrows the words for ELEMENT mutation. A slice, so a word may be
    /// rewritten in place and the group cannot be emptied through it.
    pub fn words_mut(&mut self) -> &mut [PhoWord] {
        self.0.as_mut_slice()
    }

    /// Consumes the group and returns its words.
    #[must_use]
    pub fn into_words(self) -> NonEmptyVec<PhoWord> {
        self.0
    }
}

impl TryFrom<Vec<PhoWord>> for PhoGroupWords {
    type Error = EmptyCollection;

    /// Wraps grouped words without copying; refuses an empty list.
    fn try_from(words: Vec<PhoWord>) -> Result<Self, Self::Error> {
        NonEmptyVec::try_from(words).map(Self)
    }
}

/// A JSON array that is not a phonological group because it has no word.
#[derive(Debug, thiserror::Error)]
#[error("a phonological group needs at least one word; an empty array is not a group")]
struct EmptyGroup;

impl<'de> Deserialize<'de> for PhoItem {
    /// A string is a word and an array is a group.
    ///
    /// Written by hand because a derived untagged enum answers every
    /// failure with "data did not match any variant", which hides the two
    /// things a reader needs to be told: why a word was refused
    /// ([`PhoWordError`](super::PhoWordError)), and that a group needs at
    /// least one word.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ItemVisitor;

        impl<'de> serde::de::Visitor<'de> for ItemVisitor {
            type Value = PhoItem;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str(
                    "a phonological word (a string) or a group (an array of at least one word)",
                )
            }

            fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<PhoItem, E> {
                PhoWord::new(crate::Location::Unlocated, text)
                    .map(PhoItem::Word)
                    .map_err(E::custom)
            }

            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut sequence: A,
            ) -> Result<PhoItem, A::Error> {
                // The first word is the proof that the group is not empty;
                // each word is admitted by its own deserializer.
                let first: PhoWord = sequence
                    .next_element()?
                    .ok_or_else(|| serde::de::Error::custom(EmptyGroup))?;
                let mut rest = Vec::with_capacity(sequence.size_hint().unwrap_or(0));
                while let Some(word) = sequence.next_element()? {
                    rest.push(word);
                }
                Ok(PhoItem::Group(PhoGroupWords::new(NonEmptyVec::new(
                    first, rest,
                ))))
            }
        }

        deserializer.deserialize_any(ItemVisitor)
    }
}

impl WriteChat for PhoItem {
    /// Serializes one `%pho` item (plain word or `‹...›` grouped words).
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        match self {
            Self::Word(word) => word.write_chat(w),
            Self::Group(group) => {
                w.write_char('\u{2039}')?; // ‹
                for (i, word) in group.words().iter().enumerate() {
                    if i > 0 {
                        w.write_char(' ')?;
                    }
                    word.write_chat(w)?;
                }
                w.write_char('\u{203A}') // ›
            }
        }
    }
}
