//! A producer can assemble written word leaves without admitting opaque phonetic leaves.

use serde::Serialize;

use super::word_contents::GlueFreeContents;
use super::{
    AdjacentRunLeaves, CADelimiter, CAElement, IndexDigitAfterPoint, UnderlineMarker,
    WordCliticBoundary, WordCompoundMarker, WordContent, WordContents, WordLengthening,
    WordLinkageMarker, WordShortening, WordStressMarker, WordSyllablePause, WordText,
    WordTextRefusal,
};
use crate::model::OverlapPoint;

/// A model leaf admitted from nonempty written text, for the leaf it is:
/// word text (no join) or shortening text. Only `new` makes one, from text,
/// so it never holds a recovery-empty state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct WrittenSegment<Leaf> {
    leaf: Leaf,
}

impl WrittenSegment<WordText> {
    /// Admit the exact written text as word text.
    ///
    /// # Errors
    /// [`WordTextRefusal`], exactly as [`WordText::new`] refuses.
    pub fn new(text: impl AsRef<str>) -> Result<Self, WordTextRefusal> {
        WordText::new(text).map(|leaf| Self { leaf })
    }
}

impl<Leaf: AsRef<str>> AsRef<str> for WrittenSegment<Leaf> {
    fn as_ref(&self) -> &str {
        self.leaf.as_ref()
    }
}

impl<Leaf> WrittenSegment<Leaf> {
    pub(super) fn into_leaf(self) -> Leaf {
        self.leaf
    }
}

/// Written lexical text, without a recovery-empty state.
pub type WrittenWordText = WrittenSegment<WordText>;

/// A body assembled from written leaves. An opaque phonetic leaf can only be
/// introduced later by spelling admission.
pub struct WrittenWordBody(WordContents);

impl WrittenWordBody {
    pub(super) fn into_contents(self) -> WordContents {
        self.0
    }

    /// A body of leaves no written form can glue together, which needs no
    /// producer's checks: [`super::Word::joined`]'s text and joins.
    pub(super) fn glue_free(contents: GlueFreeContents) -> Self {
        Self(contents.into_contents())
    }
}

/// Evidence established as the producer appends admitted lexical segments.
#[derive(Default)]
enum WrittenText {
    #[default]
    Absent,
    Present,
}

/// The states Tree-sitter can reach without a text or shortening contribution.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum WrittenBodyWithoutText {
    /// Lowering recovered no leaves.
    #[error("word body has no leaves")]
    Missing,
    /// Every retained leaf was structural.
    #[error("word body has only structural marks")]
    MarkersOnly,
}

/// Accumulate written pieces and their text evidence in the producer's order.
/// The append API has no operation for inserting a model phonetic leaf.
#[derive(Default)]
pub struct WrittenWordBodyBuilder {
    contents: WordContents,
    text: WrittenText,
}

macro_rules! markers {
    ($($method:ident, $marker:ty, $variant:ident);+ $(;)?) => {
        $(
            #[doc = concat!("Append a written `", stringify!($variant), "` leaf, which delimits runs.")]
            #[inline]
            pub fn $method(&mut self, marker: $marker) {
                self.contents.0.push(WordContent::$variant(marker));
            }
        )+
    };
}

impl WrittenWordBodyBuilder {
    /// Append the text already admitted by the lexical producer. After text
    /// it extends that run: the two are one run as written.
    ///
    /// # Errors
    /// [`IndexDigitAfterPoint`] when the last leaf is an unindexed overlap
    /// point and the text begins with a digit the grammar reads as the
    /// point's index. A lexer reads such a digit into the point, so it never
    /// appends this; a caller assembling leaves itself can, and it would
    /// write a word that reads back as another.
    #[inline]
    pub fn push_text(&mut self, text: WrittenWordText) -> Result<(), IndexDigitAfterPoint> {
        let text = text.into_leaf();
        IndexDigitAfterPoint::appending_text(self.contents.last(), &text, self.contents.len())?;
        self.contents.push_text(text);
        self.text = WrittenText::Present;
        Ok(())
    }

    /// Append a written lengthening.
    ///
    /// # Errors
    /// [`AdjacentRunLeaves`] when the last leaf is a lengthening: `::` is one
    /// run as written (a lexer takes the whole run as one lengthening), so
    /// two adjacent lengthenings would read back as one.
    #[inline]
    pub fn push_lengthening(
        &mut self,
        lengthening: WordLengthening,
    ) -> Result<(), AdjacentRunLeaves> {
        let leaf = WordContent::Lengthening(lengthening);
        AdjacentRunLeaves::appending(self.contents.last(), &leaf, self.contents.len())?;
        self.contents.0.push(leaf);
        Ok(())
    }

    /// Append a shortening, whole: its parentheses always pair.
    #[inline]
    pub fn push_shortening(&mut self, shortening: WordShortening) {
        self.contents.0.push(WordContent::Shortening(shortening));
        self.text = WrittenText::Present;
    }

    markers! {
        push_overlap, OverlapPoint, OverlapPoint;
        push_ca_element, CAElement, CAElement;
        push_ca_delimiter, CADelimiter, CADelimiter;
        push_stress, WordStressMarker, StressMarker;
        push_syllable_pause, WordSyllablePause, SyllablePause;
        push_underline_begin, UnderlineMarker, UnderlineBegin;
        push_underline_end, UnderlineMarker, UnderlineEnd;
        push_compound, WordCompoundMarker, CompoundMarker;
        push_clitic, WordCliticBoundary, CliticBoundary;
        push_linkage, WordLinkageMarker, LinkageMarker;
    }

    /// Complete native lowering, which can keep a marker-only recovery body.
    #[must_use]
    #[inline]
    pub fn finish(self) -> WrittenWordBody {
        WrittenWordBody(self.contents)
    }

    /// Complete lowering when the producer requires text in the written body.
    ///
    /// # Errors
    /// Reports whether recovery produced no leaves or only structural marks.
    /// A shortening meets this edge; spoken tier membership is a later rule.
    #[inline]
    pub fn finish_with_text(self) -> Result<WrittenWordBody, WrittenBodyWithoutText> {
        match self.text {
            WrittenText::Present => Ok(self.finish()),
            WrittenText::Absent if self.contents.is_empty() => Err(WrittenBodyWithoutText::Missing),
            WrittenText::Absent => Err(WrittenBodyWithoutText::MarkersOnly),
        }
    }
}
