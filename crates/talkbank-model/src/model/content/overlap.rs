//! Conversation Analysis overlap-point markers (`⌈⌉⌊⌋`).
//!
//! This module models boundary tokens that mark synchronized overlap regions in
//! speech, including optional numeric disambiguation for concurrent overlaps.
//!
//! # Terminology
//!
//! - **Overlap points** (also called "CA overlaps"): The ⌈⌉⌊⌋ brackets marking speech boundaries
//! - **Overlap markers**: The [>] and [<] postcodes indicating speaker overlap order
//!
//! # Format
//!
//! Overlap points use paired Unicode brackets:
//! - **Top brackets**: ⌈ (begin) and ⌉ (end) - mark one speaker's overlap
//! - **Bottom brackets**: ⌊ (begin) and ⌋ (end) - mark the other speaker's overlap
//!
//! # Simple Overlap Example
//!
//! ```text
//! *MOT: I think ⌈ we should go ⌉ .
//! *CHI:         ⌊ can I come   ⌋ ?
//! ```
//!
//! In this example, the child begins speaking while the mother is still talking.
//! The overlapping portions are "we should go" and "can I come".
//!
//! # Indexed Overlaps
//!
//! For multiple simultaneous overlaps, add single-digit indices (2-9):
//!
//! ```text
//! *MOT: I think ⌈2 we should ⌉2 go ⌈3 now ⌉3 .
//! *CHI:         ⌊2 can I      ⌋2    ⌊3 yes ⌋3 ?
//! *FAT:                           ⌊3 okay ⌋3 .
//! ```
//!
//! Here, two overlaps occur:
//! 1. MOT's "we should" overlaps with CHI's "can I"
//! 2. MOT's "now" overlaps with both CHI's "yes" and FAT's "okay"
//!
//! # Three-Way Overlap Example
//!
//! ```text
//! *MOT: we need to ⌈ go home ⌉ now .
//! *CHI:            ⌊ I'm tired ⌋ .
//! *FAT:            ⌊ me too ⌋ .
//! ```
//!
//! Both CHI and FAT use bottom brackets because they both overlap with MOT.
//!
//! # CHAT Manual Reference
//!
//! - [CA Overlaps (Overlap Points)](https://talkbank.org/0info/manuals/CHAT.html#CA_Overlaps)
//! - [Top Begin Overlap Delimiter](https://talkbank.org/0info/manuals/CHAT.html#TopBeginOverlap_Delimiter)
//! - [Bottom Begin Overlap Delimiter](https://talkbank.org/0info/manuals/CHAT.html#BottomBeginOverlap_Delimiter)
//! - [Overlap Markers [>]/[<]](<https://talkbank.org/0info/manuals/CHAT.html#OverlapPrecedes_Scope>)

use super::WriteChat;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift};

/// Kinds of CA overlap-point boundary markers.
///
/// Top and bottom forms are used in paired lines to delimit concurrent speech.
///
/// # Terminology Note
///
/// This type represents **overlap points** (also called "CA overlaps"), NOT **overlap markers**.
/// - **Overlap points**: ⌈⌉⌊⌋ brackets marking speech boundaries (this type)
/// - **Overlap markers**: `[>]` and `[<]` postcodes indicating speaker order (different type)
///
/// # Point Types
///
/// - **`TopOverlapBegin`** (⌈): Start of top speaker's overlap
/// - **`TopOverlapEnd`** (⌉): End of top speaker's overlap
/// - **`BottomOverlapBegin`** (⌊): Start of bottom speaker's overlap
/// - **`BottomOverlapEnd`** (⌋): End of bottom speaker's overlap
///
/// # Simple Example
///
/// ```
/// use talkbank_model::Location;
/// use talkbank_model::model::{OverlapIndex, OverlapPoint, OverlapPointKind};
///
/// // Mother's overlap points (top)
/// let begin = OverlapPoint::new(Location::Unlocated, OverlapPointKind::TopOverlapBegin, None);
/// let end = OverlapPoint::new(Location::Unlocated, OverlapPointKind::TopOverlapEnd, None);
/// assert_eq!(begin.to_string(), "⌈");
/// assert_eq!(end.to_string(), "⌉");
///
/// // Child's overlap points (bottom)
/// let begin = OverlapPoint::new(Location::Unlocated, OverlapPointKind::BottomOverlapBegin, None);
/// let end = OverlapPoint::new(Location::Unlocated, OverlapPointKind::BottomOverlapEnd, None);
/// assert_eq!(begin.to_string(), "⌊");
/// assert_eq!(end.to_string(), "⌋");
/// ```
///
/// # Indexed Example
///
/// ```
/// use talkbank_model::Location;
/// use talkbank_model::model::{OverlapIndex, OverlapPoint, OverlapPointKind};
///
/// // Further concurrent overlaps carry a single-digit index (2-9)
/// let two = OverlapIndex::FIRST;
/// let overlap1_begin = OverlapPoint::new(Location::Unlocated, OverlapPointKind::TopOverlapBegin, Some(two));
/// let overlap2_begin = OverlapPoint::new(Location::Unlocated, OverlapPointKind::TopOverlapBegin, Some(two.next_in_cycle()));
/// assert_eq!(overlap1_begin.to_string(), "⌈2");
/// assert_eq!(overlap2_begin.to_string(), "⌈3");
/// assert!(OverlapIndex::new(1).is_err());
/// ```
///
/// # CHAT Transcript Example
///
/// ```text
/// *MOT: look at ⌈ the dog ⌉ over there .
/// *CHI:         ⌊ woof    ⌋ !
/// ```
///
/// # CHAT Manual Reference
///
/// - [CA Overlaps](https://talkbank.org/0info/manuals/CHAT.html#CA_Overlaps)
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    Hash,
    Serialize,
    Deserialize,
    JsonSchema,
    SemanticEq,
    SpanShift,
)]
#[serde(rename_all = "snake_case")]
pub enum OverlapPointKind {
    /// `⌈` top begin marker.
    TopOverlapBegin,
    /// `⌉` top end marker.
    TopOverlapEnd,
    /// `⌊` bottom begin marker.
    BottomOverlapBegin,
    /// `⌋` bottom end marker.
    BottomOverlapEnd,
}

impl OverlapPointKind {
    /// The glyph that spells this kind, without an index.
    #[must_use]
    pub const fn glyph(self) -> &'static str {
        match self {
            Self::TopOverlapBegin => "\u{2308}",
            Self::TopOverlapEnd => "\u{2309}",
            Self::BottomOverlapBegin => "\u{230A}",
            Self::BottomOverlapEnd => "\u{230B}",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, JsonSchema, SemanticEq, SpanShift)]
#[serde(transparent)]
/// Numeric disambiguator for concurrent CA overlap regions: a single digit
/// from 2 to 9 (the range E373 enforces), admitted at construction.
///
/// The range lives here rather than in a later validation pass: a parser
/// that reads `⌈1` reports E373 and builds no point, JSON input crosses the
/// same admission, and every consumer of an [`OverlapPoint`] holds an index
/// Chatter accepts.
///
/// The eight indices form a cycle ([`OverlapIndex::next_in_cycle`]) that a
/// writer numbering successive concurrent sets can follow.
///
/// Reference:
/// - <https://talkbank.org/0info/manuals/CHAT.html#CA_Overlaps>
pub struct OverlapIndex(#[schemars(range(min = 2, max = 9))] u32);

/// A value outside the CA overlap-index range 2 to 9.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("overlap index {0} is not a single digit from 2 to 9")]
pub struct InvalidOverlapIndex(u32);

impl InvalidOverlapIndex {
    /// The refused value.
    #[must_use]
    pub const fn value(self) -> u32 {
        self.0
    }
}

impl OverlapIndex {
    /// The first index, 2: the index a writer gives the first concurrent set
    /// it numbers.
    pub const FIRST: Self = Self(2);

    /// The last index, 9.
    pub const LAST: Self = Self(9);

    /// Admit an index: only 2 to 9.
    ///
    /// # Errors
    /// [`InvalidOverlapIndex`] for any other value.
    pub const fn new(index: u32) -> Result<Self, InvalidOverlapIndex> {
        match index {
            2..=9 => Ok(Self(index)),
            _ => Err(InvalidOverlapIndex(index)),
        }
    }

    /// The index value.
    ///
    /// Matches the `.get()` convention the crate already uses for scalar
    /// newtypes (`MorItemCount`, `MorAlignableWordCount`, `OverlapMarkerIndex`).
    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }

    /// The index after this one in the cycle 2, 3, ..., 9, 2, ...: what a
    /// writer numbering successive concurrent sets gives the next set.
    #[must_use]
    pub const fn next_in_cycle(self) -> Self {
        match self.0 {
            9 => Self::FIRST,
            index => Self(index + 1),
        }
    }
}

/// Whether `character`, written directly after an overlap point's glyph, is
/// read as that point's index: the digits `1` to `9` (`overlap_point` in
/// grammar.js, `[⌈⌉⌊⌋][1-9]?`, and `w_overlap` in lexer.re). `1` is
/// included though no index is 1: both parsers read it as one and report
/// E373. So a written point is never followed by such a digit unless the
/// digit is its index, and a model whose unindexed point is directly followed
/// by one would read back as another model.
#[must_use]
pub const fn is_overlap_index_digit(character: char) -> bool {
    matches!(character, '1'..='9')
}

impl<'de> Deserialize<'de> for OverlapIndex {
    /// Wire input crosses the same range-checked admission.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::new(u32::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

impl std::fmt::Display for OverlapIndex {
    /// Formats overlap index as a digit for CHAT serialization.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// An overlap point's spelling, read from the start of some text: a glyph
/// (`⌈⌉⌊⌋`), then an optional index digit.
///
/// The one reader of that spelling. Both parsers read a point with it (the
/// Tree-sitter token, the re2c main-tier token and the re2c word-body
/// scanner), so "the digit right after the glyph is the index, and only 2 to
/// 9 is admitted" has one owner instead of three copies of the rule.
///
/// ```
/// use talkbank_model::model::{OverlapPointKind, OverlapSpelling};
///
/// let read = OverlapSpelling::read("⌊2rest").expect("a glyph").expect("an index");
/// assert_eq!(read.kind(), OverlapPointKind::BottomOverlapBegin);
/// assert_eq!(read.index().map(|index| index.get()), Some(2));
/// assert_eq!(&"⌊2rest"[read.byte_len()..], "rest");
/// assert!(OverlapSpelling::read("x").is_none());
/// assert_eq!(OverlapSpelling::read("⌈1").map(|read| read.map_err(|refused| refused.value())), Some(Err(1)));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OverlapSpelling {
    kind: OverlapPointKind,
    index: Option<OverlapIndex>,
    byte_len: usize,
}

impl OverlapSpelling {
    /// Read the spelling at the start of `source`.
    ///
    /// `None` when `source` does not start with an overlap glyph. An ASCII
    /// digit 1-9 right after the glyph is its index, refused unless it is
    /// admitted ([`OverlapIndex::new`]: only `1` is refused); any other
    /// following character, `0` included, is not part of the spelling.
    ///
    /// # Errors
    /// [`InvalidOverlapIndex`] when the glyph's digit is not an admitted
    /// index.
    pub fn read(source: &str) -> Option<Result<Self, InvalidOverlapIndex>> {
        let glyph = source.chars().next()?;
        let kind = match glyph {
            '\u{2308}' => OverlapPointKind::TopOverlapBegin,
            '\u{2309}' => OverlapPointKind::TopOverlapEnd,
            '\u{230A}' => OverlapPointKind::BottomOverlapBegin,
            '\u{230B}' => OverlapPointKind::BottomOverlapEnd,
            _ => return None,
        };
        let glyph_len = glyph.len_utf8();
        // The one definition of a digit the point takes as its index.
        let digit = source[glyph_len..]
            .chars()
            .next()
            .filter(|&next| is_overlap_index_digit(next))
            .and_then(|next| next.to_digit(10));
        Some(match digit {
            Some(digit) => OverlapIndex::new(digit).map(|index| Self {
                kind,
                index: Some(index),
                byte_len: glyph_len + 1,
            }),
            None => Ok(Self {
                kind,
                index: None,
                byte_len: glyph_len,
            }),
        })
    }

    /// The marker shape the glyph spells.
    #[must_use]
    pub const fn kind(self) -> OverlapPointKind {
        self.kind
    }

    /// The admitted index written after the glyph, if any.
    #[must_use]
    pub const fn index(self) -> Option<OverlapIndex> {
        self.index
    }

    /// How many bytes of the source the spelling takes: the glyph and its
    /// digit, if any.
    #[must_use]
    pub const fn byte_len(self) -> usize {
        self.byte_len
    }
}

#[derive(
    Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
/// Single overlap-point token with optional disambiguation index.
///
/// References:
/// - <https://talkbank.org/0info/manuals/CHAT.html#CA_Overlaps>
/// - <https://talkbank.org/0info/manuals/CHAT.html#TopBeginOverlap_Delimiter>
/// - <https://talkbank.org/0info/manuals/CHAT.html#BottomBeginOverlap_Delimiter>
pub struct OverlapPoint {
    /// Marker shape (`top/bottom` x `begin/end`).
    #[serde(rename = "marker")]
    pub kind: OverlapPointKind,
    /// Optional overlap index for concurrent overlap regions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub index: Option<OverlapIndex>,
    /// Source location metadata for diagnostics.
    #[serde(skip, default = "crate::Location::unlocated")]
    #[schemars(skip)]
    #[semantic_eq(skip)]
    pub location: crate::Location,
}

impl OverlapPoint {
    /// Build an overlap-point token with its source location or explicit absence.
    pub fn new(
        location: impl Into<crate::Location>,
        kind: OverlapPointKind,
        index: Option<OverlapIndex>,
    ) -> Self {
        Self {
            kind,
            index,
            location: location.into(),
        }
    }
}

impl OverlapPoint {
    /// Returns `true` for begin markers (`⌈`/`⌊`).
    ///
    /// Opening overlap markers should NOT have a space after them in serialization.
    /// Example: `⌈very⌉` not `⌈ very⌉`
    #[must_use]
    pub const fn is_opening(&self) -> bool {
        matches!(
            self.kind,
            OverlapPointKind::TopOverlapBegin | OverlapPointKind::BottomOverlapBegin
        )
    }

    /// Returns `true` for end markers (`⌉`/`⌋`).
    ///
    /// Closing overlap markers should NOT have a space before them in serialization.
    /// Example: `⌈very⌉` not `⌈very ⌉`
    #[must_use]
    pub const fn is_closing(&self) -> bool {
        matches!(
            self.kind,
            OverlapPointKind::TopOverlapEnd | OverlapPointKind::BottomOverlapEnd
        )
    }

    /// Returns delimiter glyph without numeric suffix.
    const fn base_char(&self) -> &'static str {
        self.kind.glyph()
    }

    /// Returns optional disambiguation index.
    #[must_use]
    pub const fn index(&self) -> Option<OverlapIndex> {
        self.index
    }
}

impl WriteChat for OverlapPoint {
    /// Writes overlap point in CHAT text form (delimiter + optional index).
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_str(self.base_char())?;
        if let Some(idx) = self.index {
            crate::model::WriteChat::write_chat(&idx.get(), w)?;
        }
        Ok(())
    }
}

impl std::fmt::Display for OverlapPoint {
    /// Formats overlap marker exactly as CHAT surface text.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.write_chat(f)
    }
}

#[cfg(test)]
mod overlap_index_admission {
    use super::{OverlapIndex, OverlapPointKind, OverlapSpelling};

    /// Guards: Numeric construction and untrusted wire input admit exactly the CA range 2 to 9.
    /// Kind: wire
    /// Not a type: The private field carries the range forward; this pins the one admitting
    ///   constructor's verdict on every small number and the JSON edge that crosses it.
    /// State: none
    /// Concurrency: none
    #[test]
    fn admission_and_wire_range() -> Result<(), Box<dyn std::error::Error>> {
        for value in 0..=20_u32 {
            let admitted = OverlapIndex::new(value);
            assert_eq!(admitted.is_ok(), (2..=9).contains(&value), "{value}");
            let wire: Result<OverlapIndex, _> = serde_json::from_str(&value.to_string());
            assert_eq!(wire.ok(), admitted.ok(), "{value}");
        }
        assert_eq!(serde_json::to_string(&OverlapIndex::LAST)?, "9");
        Ok(())
    }

    /// Guards: The writer's numbering cycle visits each index once and returns to the first.
    /// Kind: policy
    /// Not a type: The wrap from 9 back to 2 is the cycle a merge numbers successive sets by; the
    ///   type admits every value the cycle produces but not the order.
    /// State: none
    /// Concurrency: none
    #[test]
    fn numbering_cycle_wraps_after_nine() {
        let cycle: Vec<u32> = std::iter::successors(Some(OverlapIndex::FIRST), |index| {
            Some(index.next_in_cycle())
        })
        .take(9)
        .map(OverlapIndex::get)
        .collect();
        assert_eq!(cycle, [2, 3, 4, 5, 6, 7, 8, 9, 2]);
    }

    /// Guards: The spelling reader takes a glyph and at most one ASCII index digit, leaving
    ///   every other byte (a zero, a second digit, a fullwidth digit) to the caller, and
    ///   refuses the digit 1.
    /// Kind: boundary
    /// Not a type: `OverlapSpelling` carries the decoded kind and index; how many source bytes
    ///   the spelling consumes is a byte-level fact about the text, observable only on text.
    /// State: none
    /// Concurrency: none
    #[test]
    fn spelling_takes_a_glyph_and_one_index_digit() -> Result<(), Box<dyn std::error::Error>> {
        for (source, kind, index, rest) in [
            ("⌈2rest", OverlapPointKind::TopOverlapBegin, Some(2), "rest"),
            ("⌉0rest", OverlapPointKind::TopOverlapEnd, None, "0rest"),
            (
                "⌊92rest",
                OverlapPointKind::BottomOverlapBegin,
                Some(9),
                "2rest",
            ),
            (
                "⌋２rest",
                OverlapPointKind::BottomOverlapEnd,
                None,
                "２rest",
            ),
        ] {
            let read = OverlapSpelling::read(source).ok_or("a glyph")??;
            assert_eq!(read.kind(), kind, "{source:?}");
            assert_eq!(read.index().map(OverlapIndex::get), index, "{source:?}");
            assert_eq!(&source[read.byte_len()..], rest, "{source:?}");
        }
        for source in ["", "x", "2⌈"] {
            assert!(OverlapSpelling::read(source).is_none(), "{source:?}");
        }
        for source in ["⌈1", "⌋1", "⌊12"] {
            assert!(
                matches!(OverlapSpelling::read(source), Some(Err(refused)) if refused.value() == 1),
                "{source:?}"
            );
        }
        Ok(())
    }
}
