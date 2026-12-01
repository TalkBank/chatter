//! Typed index spaces for `%mor`/`%gra` alignment.
//!
//! Alignment involves several distinct integer "positions" that used to share
//! the same untyped `usize`. Confusing them produces bugs that look like the
//! code is working (the indices are `usize`, they compile, the types match)
//! but silently project to the wrong word on any utterance containing a
//! post-clitic. This module gives each space its own type so the compiler
//! rejects the confusion.
//!
//! How many index spaces there are is deliberately not stated: a number
//! beside the list it counts is a second thing to keep true. The table below
//! is a reader's map, not an inventory; the `zero_indexed_newtype!`
//! invocations are the inventory.
//!
//! | Type | 0- or 1-indexed | Sequence |
//! |------|-----------------|----------|
//! | [`MainWordIndex`] | 0-indexed | alignable words on the main tier |
//! | [`MorItemIndex`] | 0-indexed | [`MorTier::items`](crate::model::MorTier::items) |
//! | [`MorChunkIndex`] | 0-indexed | [`MorTier::chunks()`](crate::model::MorTier::chunks) (items expanded by post-clitics + terminator) |
//! | [`SemanticWordIndex1`] | **1-indexed** | `%gra` relation `index`/`head` fields |
//! | [`GraIndex`] | 0-indexed | [`GraTier::relations`](crate::model::GraTier::relations) |
//! | [`PhoItemIndex`] | 0-indexed | [`PhoTier::items`](crate::model::PhoTier::items) |
//! | [`ModItemIndex`] | 0-indexed | the `%mod` items a Phon companion tier binds |
//! | [`SylWordIndex`] | 0-indexed | the words of a `%modsyl` or `%phosyl` tier |
//! | [`PhoalnWordIndex`] | 0-indexed | the words of a `%phoaln` tier and their binding rows |
//!
//! A `%gra` relation stores its dependent as a [`SemanticWordIndex1`] and its
//! head as a [`GraHeadRef`]: ROOT is a variant, so the authored `0` exists
//! only on the wire and no consumer compares against it. Both are 32-bit on
//! every target, and both parsers admit their digits through
//! [`SemanticWordIndex1::admit_digits`] and [`GraHeadRef::admit_digits`].
//!
//! # References
//!
//! - [Morphological tier](https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier)
//! - [Grammatical relations tier](https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier)

use crate::SpanShift;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::num::NonZeroU32;

/// Error returned when a `%gra` relation's `index` field is zero.
///
/// `index == 0` is not a valid semantic word position, 1 is the first word.
/// The only legal use of `0` in `%gra` is as the ROOT marker for
/// `relation.head`, which callers should route through [`GraHeadRef`]
/// instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("semantic word index must be 1-indexed (1..=N); got 0")]
pub struct SemanticWordIndexError;

macro_rules! zero_indexed_newtype {
    ($(#[$meta:meta])* $name:ident, $doc_unit:literal) => {
        $(#[$meta])*
        #[doc = ""]
        #[doc = concat!("Zero-indexed position into ", $doc_unit, ".")]
        #[derive(
            Clone,
            Copy,
            Debug,
            PartialEq,
            Eq,
            PartialOrd,
            Ord,
            Hash,
            Serialize,
            Deserialize,
            JsonSchema,
        )]
        #[serde(transparent)]
        pub struct $name(usize);

        impl $name {
            /// Construct a new index. No validation, any `usize` is
            /// representable; bounds are a property of the sequence being
            /// indexed, not of the index type.
            #[inline]
            pub const fn new(value: usize) -> Self {
                Self(value)
            }

            /// Return the raw `usize` for slice indexing or FFI.
            #[inline]
            pub const fn as_usize(self) -> usize {
                self.0
            }
        }

        impl From<usize> for $name {
            #[inline]
            fn from(value: usize) -> Self {
                Self::new(value)
            }
        }

        impl From<$name> for usize {
            #[inline]
            fn from(value: $name) -> usize {
                value.0
            }
        }

        impl std::fmt::Display for $name {
            #[inline]
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                self.0.fmt(f)
            }
        }

        // Newtypes wrap a plain integer and carry no source span, so
        // span shifting is a no-op. Required because pair types deriving
        // `SpanShift` recurse into their fields.
        impl SpanShift for $name {
            fn try_map_spans<E>(self, _map: &mut impl FnMut(crate::Span) -> Result<crate::Span, E>) -> Result<Self, E> {
        Ok(self)
    }
}
    };
}

zero_indexed_newtype!(
    /// Position of an alignable word on the main tier.
    ///
    /// "Alignable" excludes pauses, events, terminator punctuation, and
    /// similar non-word content, see the [`TierDomain`](super::TierDomain)
    /// gating used by counters. The main tier is the source side of the
    /// main↔`%mor`/`%pho`/`%sin`/`%wor` alignments.
    MainWordIndex,
    "the alignable-word sequence of the main tier"
);

zero_indexed_newtype!(
    /// Position of a `%mor` item in [`MorTier::items`](crate::model::MorTier::items).
    ///
    /// One `%mor` item corresponds to one alignable main-tier word. An
    /// item's chunk count may exceed 1 when it carries post-clitics, but
    /// its main↔`%mor` alignment is still 1:1 on items, callers
    /// projecting from `%gra` chunks to the main tier must first collapse
    /// chunks to items via
    /// [`MorTier::item_index_of_chunk`](crate::model::MorTier::item_index_of_chunk).
    MorItemIndex,
    "the item sequence of a `%mor` tier"
);

zero_indexed_newtype!(
    /// Position of a chunk in the `%mor` chunk sequence (main + post-clitics
    /// + terminator).
    ///
    /// This is the alignment unit for `%gra`: each chunk gets one `%gra`
    /// relation. Chunk 1 of `pron|it~aux|be` is the `aux|be` post-clitic,
    /// which *shares the main-tier host word* with chunk 0, projecting a
    /// chunk to its host item goes through
    /// [`MorTier::item_index_of_chunk`](crate::model::MorTier::item_index_of_chunk).
    MorChunkIndex,
    "the chunk sequence of a `%mor` tier"
);

zero_indexed_newtype!(
    /// Position of a relation in [`GraTier::relations`](crate::model::GraTier::relations).
    ///
    /// This is the *array position*, not the 1-indexed semantic word
    /// position written inside the relation's triple. Use
    /// [`SemanticWordIndex1`] when the value is the author-written position.
    GraIndex,
    "the relation sequence of a `%gra` tier"
);

zero_indexed_newtype!(
    /// Position of an item in [`PhoTier::items`](crate::model::PhoTier::items).
    ///
    /// A position in the `%pho` tier and nothing else: the target side of
    /// the main↔`%pho` alignment and the actual side of a Phon companion
    /// binding. A `%mod` position is a [`ModItemIndex`].
    PhoItemIndex,
    "the item sequence of a `%pho` tier"
);

zero_indexed_newtype!(
    /// Position of an item in the `%mod` tier: the target side of the
    /// main↔`%mod` alignment and the model side of a Phon companion binding.
    ///
    /// `%phoaln` binds each of its words to a `%mod` item and a `%pho` item
    /// at once, and the two positions differ whenever one side holds a pause
    /// the other lacks. Giving the `%mod` side its own type keeps the two
    /// from being swapped, and keeps either from being read as a main-tier
    /// word position. The `%pho` side is [`PhoItemIndex`].
    ModItemIndex,
    "the item sequence of a `%mod` tier"
);

zero_indexed_newtype!(
    /// Position of a word in a `%modsyl` or `%phosyl` tier
    /// ([`SylTier::words`](crate::model::dependent_tier::SylTier::words)).
    SylWordIndex,
    "the word sequence of a `%modsyl` or `%phosyl` tier"
);

zero_indexed_newtype!(
    /// Position of a word in a `%phoaln` tier
    /// ([`PhoalnTier::words`](crate::model::dependent_tier::PhoalnTier::words)).
    ///
    /// The same position names the word's binding row
    /// ([`PhoalnBindings::row`](super::PhoalnBindings::row)): rows are one
    /// per authored word, so a reader takes the word and its row with one
    /// typed index and never indexes either by a bare integer.
    PhoalnWordIndex,
    "the word sequence of a `%phoaln` tier"
);

zero_indexed_newtype!(
    /// Position of a token in [`SinTier::items`](crate::model::SinTier::items).
    ///
    /// `%sin` aligns 1:1 with main-tier words (same structural rules as
    /// `%pho`); this newtype separates its indexing from the other tiers'
    /// so a future typed `AlignmentPair<MainWordIndex, SinItemIndex>`
    /// rejects cross-space confusion at compile time.
    SinItemIndex,
    "the item sequence of a `%sin` tier"
);

/// A 1-indexed semantic word position as used by `%gra` relations.
///
/// `%gra` writes relations like `2|1|AUX` where `2` is the dependent's
/// 1-indexed position in the `%mor` chunk sequence and `1` is the head's
/// position. `0` is not a valid dependent position; it is the ROOT
/// sentinel for `relation.head` only, represented by [`GraHeadRef::Root`].
///
/// Conversion: call [`Self::to_chunk_index`] to get the 0-indexed
/// [`MorChunkIndex`] for slice indexing.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(transparent)]
pub struct SemanticWordIndex1(NonZeroU32);

impl SemanticWordIndex1 {
    /// Construct from a raw 1-indexed value. Returns an error if `value == 0`.
    #[inline]
    pub fn new(value: u32) -> Result<Self, SemanticWordIndexError> {
        NonZeroU32::new(value)
            .map(Self)
            .ok_or(SemanticWordIndexError)
    }

    /// Construct from a [`NonZeroU32`] directly; zero is unrepresentable.
    #[inline]
    #[must_use]
    pub const fn from_nonzero(value: NonZeroU32) -> Self {
        Self(value)
    }

    /// Admit the decimal digits of a `%gra` dependent field.
    ///
    /// This is the single admission edge both parser backends share, so the
    /// numeric bound is the same on every target: a `%gra` position is a
    /// word's place in one utterance and is held as a 32-bit value
    /// everywhere, native and Wasm alike.
    pub fn admit_digits(digits: &str) -> Result<Self, GraIndexRejection> {
        NonZeroU32::new(parse_gra_digits(digits)?)
            .map(Self)
            .ok_or(GraIndexRejection::Zero)
    }

    /// Raw 1-indexed value.
    #[inline]
    #[must_use]
    pub const fn get(self) -> u32 {
        self.0.get()
    }

    /// Raw 1-indexed value widened for slice arithmetic.
    #[inline]
    #[must_use]
    pub const fn as_usize(self) -> usize {
        // Lossless: every supported target has at least 32-bit pointers.
        self.0.get() as usize
    }

    /// Convert to a 0-indexed [`MorChunkIndex`] without underflow.
    ///
    /// This changes the numbering convention, not sequence membership. Pass
    /// the result's `as_usize()` to [`MorTier::chunk_at`](crate::model::MorTier::chunk_at)
    /// for checked lookup; a positive semantic index can still exceed a tier's
    /// chunk count.
    #[inline]
    #[must_use]
    pub const fn to_chunk_index(self) -> MorChunkIndex {
        MorChunkIndex::new(self.as_usize() - 1)
    }

    /// The 1-indexed position of a 0-indexed MOR chunk, when it fits the
    /// `%gra` number range. `None` only for a tier of more than `u32::MAX`
    /// chunks, which no `%gra` tier could address.
    #[inline]
    pub fn from_chunk_index(chunk: MorChunkIndex) -> Option<Self> {
        u32::try_from(chunk.as_usize())
            .ok()
            .and_then(|zero_based| zero_based.checked_add(1))
            .and_then(NonZeroU32::new)
            .map(Self)
    }
}

/// Why the digits of a `%gra` numeric field could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum GraDigitRejection {
    /// The field is not a run of ASCII decimal digits.
    #[error("not a decimal number")]
    NotDigits,
    /// The digits exceed the `%gra` range (`u32::MAX`) on every target.
    #[error("exceeds the largest %gra position, {}", u32::MAX)]
    Overflow,
}

/// Why the digits of a `%gra` dependent index were not admitted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum GraIndexRejection {
    /// The digits could not be read.
    #[error(transparent)]
    Digits(#[from] GraDigitRejection),
    /// `0`, which is meaningful only as a ROOT head.
    #[error("index cannot be 0 (indices are 1-indexed)")]
    Zero,
}

/// Shared digit reader: one place decides syntax and range for both fields.
fn parse_gra_digits(digits: &str) -> Result<u32, GraDigitRejection> {
    // `u32::from_str` admits an optional leading `+`; CHAT does not.
    if digits.starts_with('+') {
        return Err(GraDigitRejection::NotDigits);
    }
    digits.parse::<u32>().map_err(|error| match error.kind() {
        std::num::IntErrorKind::PosOverflow => GraDigitRejection::Overflow,
        std::num::IntErrorKind::Empty
        | std::num::IntErrorKind::InvalidDigit
        | std::num::IntErrorKind::NegOverflow
        | std::num::IntErrorKind::Zero
        | _ => GraDigitRejection::NotDigits,
    })
}

impl std::fmt::Display for SemanticWordIndex1 {
    #[inline]
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.get().fmt(f)
    }
}

impl SpanShift for SemanticWordIndex1 {
    fn try_map_spans<E>(
        self,
        _map: &mut impl FnMut(crate::Span) -> Result<crate::Span, E>,
    ) -> Result<Self, E> {
        Ok(self)
    }
}

impl std::fmt::Display for GraHeadRef {
    /// The CHAT spelling: `0` for ROOT, the position otherwise.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.as_raw().fmt(f)
    }
}

impl crate::model::SemanticEq for SemanticWordIndex1 {
    fn semantic_eq(&self, other: &Self) -> bool {
        self == other
    }
}

impl crate::model::SemanticEq for GraHeadRef {
    fn semantic_eq(&self, other: &Self) -> bool {
        self == other
    }
}

impl SpanShift for GraHeadRef {
    fn try_map_spans<E>(
        self,
        _map: &mut impl FnMut(crate::Span) -> Result<crate::Span, E>,
    ) -> Result<Self, E> {
        Ok(self)
    }
}

/// The head of a `%gra` relation: either ROOT (authored as `0`) or a
/// reference to another semantic word position.
///
/// ROOT is a variant, so no caller compares a head against `0` and none
/// can index a chunk sequence with it.
///
/// Wire format: serializes as the raw integer (`0` for [`Self::Root`],
/// positive for [`Self::Word`]) so JSON consumers can read it as a
/// plain number without branching on a tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GraHeadRef {
    /// The relation's dependent is the root of the dependency tree.
    /// Authored as `0` in the CHAT `%gra` tier.
    Root,
    /// The relation's dependent depends on the word at this semantic
    /// position.
    Word(SemanticWordIndex1),
}

impl Serialize for GraHeadRef {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.as_raw().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for GraHeadRef {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = u32::deserialize(deserializer)?;
        Ok(Self::from_raw(raw))
    }
}

impl JsonSchema for GraHeadRef {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        std::borrow::Cow::Borrowed("GraHeadRef")
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        // Wire as a nonnegative integer: 0 means ROOT, positive is a 1-indexed word.
        <u32 as JsonSchema>::json_schema(generator)
    }
}

impl GraHeadRef {
    /// Classify the raw `%gra` `head` field: `0` → [`Self::Root`],
    /// any positive value → [`Self::Word`].
    #[inline]
    #[must_use]
    pub fn from_raw(value: u32) -> Self {
        match SemanticWordIndex1::new(value) {
            Ok(idx) => Self::Word(idx),
            Err(_) => Self::Root,
        }
    }

    /// Return the underlying semantic position if this is not ROOT.
    #[inline]
    #[must_use]
    pub const fn word(self) -> Option<SemanticWordIndex1> {
        match self {
            Self::Root => None,
            Self::Word(idx) => Some(idx),
        }
    }

    /// Serialize back to the raw `%gra` representation: `0` for ROOT,
    /// positive for a word reference.
    #[inline]
    #[must_use]
    pub const fn as_raw(self) -> u32 {
        match self {
            Self::Root => 0,
            Self::Word(idx) => idx.get(),
        }
    }

    /// Admit the decimal digits of a `%gra` head field: `0` is ROOT.
    pub fn admit_digits(digits: &str) -> Result<Self, GraDigitRejection> {
        parse_gra_digits(digits).map(Self::from_raw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards: One-based admission refuses zero and subtracts one for chunk indexing.
    /// Kind: boundary
    /// Not a type: Index spaces are distinct newtypes and the semantic index privately holds
    ///   `NonZeroU32`. Raw zero and two must cross the checked constructor and its arithmetic
    ///   conversion.
    /// State: none
    /// Concurrency: none
    #[test]
    fn semantic_word_index_rejects_zero() -> Result<(), Box<dyn std::error::Error>> {
        assert!(SemanticWordIndex1::new(0).is_err());
        let idx = SemanticWordIndex1::new(2).map_err(|error| format!("2 is valid: {error:?}"))?;
        assert_eq!(idx.as_usize(), 2);
        assert_eq!(idx.to_chunk_index(), MorChunkIndex::new(1));
        Ok(())
    }

    /// Guards: Both backends read `%gra` digits through one edge with the same 32-bit bound on
    ///   native and Wasm targets; the November 17 re2c probe found arm64 accepting
    ///   `4294967296` where Wasm refused it.
    /// Kind: boundary
    /// Not a type: The digits are external source text. The admitted values are typed; which
    ///   strings reach them is a lexical decision at this edge.
    /// State: none
    /// Concurrency: none
    #[test]
    fn gra_digit_admission_has_one_portable_bound() {
        assert_eq!(
            SemanticWordIndex1::admit_digits("4294967295").map(SemanticWordIndex1::get),
            Ok(u32::MAX)
        );
        assert_eq!(
            SemanticWordIndex1::admit_digits("4294967296"),
            Err(GraIndexRejection::Digits(GraDigitRejection::Overflow))
        );
        assert_eq!(
            GraHeadRef::admit_digits("4294967296"),
            Err(GraDigitRejection::Overflow)
        );
        assert_eq!(
            SemanticWordIndex1::admit_digits("0"),
            Err(GraIndexRejection::Zero)
        );
        assert_eq!(GraHeadRef::admit_digits("0"), Ok(GraHeadRef::Root));
        assert_eq!(
            GraHeadRef::admit_digits("+3"),
            Err(GraDigitRejection::NotDigits)
        );
        assert_eq!(
            SemanticWordIndex1::admit_digits(""),
            Err(GraIndexRejection::Digits(GraDigitRejection::NotDigits))
        );
    }

    /// Guards: Raw zero becomes the virtual root and positive three becomes a word reference.
    /// Kind: boundary
    /// Not a type: Index spaces are distinct newtypes and the semantic index privately holds
    ///   `NonZeroU32`. External integer classification selects a closed variant before consumers
    ///   receive it.
    /// State: none
    /// Concurrency: none
    #[test]
    fn gra_head_ref_classifies_root_and_word() {
        assert_eq!(GraHeadRef::from_raw(0), GraHeadRef::Root);
        assert_eq!(GraHeadRef::from_raw(0).word(), None);
        assert_eq!(GraHeadRef::from_raw(0).as_raw(), 0);

        let word_ref = GraHeadRef::from_raw(3);
        assert!(matches!(word_ref, GraHeadRef::Word(_)));
        assert_eq!(
            word_ref.word().map(super::SemanticWordIndex1::as_usize),
            Some(3)
        );
        assert_eq!(word_ref.as_raw(), 3);
    }

    /// Serde roundtrip preserves the wire format: newtypes emit raw
    /// integers, `GraHeadRef` emits the raw integer on either branch.
    /// Guards: Index and root variants retain their integer JSON representation.
    /// Kind: wire
    /// Not a type: Index spaces are distinct newtypes and the semantic index privately holds
    ///   `NonZeroU32`. Serde must admit and emit literal JSON integers five zero and four.
    /// State: none
    /// Concurrency: none
    #[test]
    fn serde_roundtrip_preserves_raw_integers() -> Result<(), Box<dyn std::error::Error>> {
        let chunk = MorChunkIndex::new(5);
        let json = serde_json::to_string(&chunk)?;
        assert_eq!(json, "5");
        let round: MorChunkIndex = serde_json::from_str("5")?;
        assert_eq!(round, chunk);

        let root = GraHeadRef::Root;
        assert_eq!(serde_json::to_string(&root)?, "0");

        let word = GraHeadRef::Word(SemanticWordIndex1::new(4)?);
        assert_eq!(serde_json::to_string(&word)?, "4");
        Ok(())
    }
}
