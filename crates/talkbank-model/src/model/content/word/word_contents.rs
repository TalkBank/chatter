//! [`WordContents`], ordered sequence of [`WordContent`] elements.
//!
//! This module defines the [`SmallVec`]-backed newtype that holds a word's
//! internal structure. Most words are simple (1 element) or compounds (2-3).
//!
//! # One run, one leaf
//!
//! Two adjacent text leaves have no delimiter between them in CHAT: `ab` is
//! written the same whether it was one leaf or two, and reads back as one.
//! The same holds for two adjacent phonetic leaves. A model that admitted
//! both shapes would hold two values for one written word, and a rewrite
//! that treats each leaf on its own (the sanitizer placing one placeholder
//! per text leaf) would write a word that reads back differently. So no
//! route builds them: [`WordContents::new`] and JSON import refuse an
//! adjacent pair with [`AdjacentRunLeaves`], [`WordContents::single`] holds
//! one leaf, a producer appending written text extends the text run it
//! follows, and [`WordContents::map_runs`] rewrites leaves kind for kind.
//! A lengthening is a run too: `::` is one token of two colons, so two
//! adjacent lengthening leaves are written as one and read back as one.
//!
//! # A digit after an unindexed overlap point
//!
//! The grammar reads a digit `1` to `9` written directly after an overlap
//! point's glyph as the point's index (`⌈2`). So an unindexed point followed
//! by a leaf written as bare text that begins with such a digit (`butt`,
//! `⌈`, `2er`) is written `butt⌈2er` and read back as the indexed point
//! `⌈2` followed by `er`: a different model. Whether a leaf is written bare
//! depends on its word's category: a CA omission writes its text leaves,
//! first through last, inside one pair of parentheses (`⌈(2er)`,
//! [`parenthesized_span`]). So the refusal ([`IndexDigitAfterPoint`]) is
//! the word constructors', which know the category, and the producers'
//! builder's, whose bodies are written bare; a [`WordContents`] alone is not
//! yet a written word. An indexed point followed by a digit is not this
//! case: the index is one digit, so `⌈2` then `3er` is written `⌈23er` and
//! both parsers read it back as written.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use smallvec::SmallVec;
use talkbank_derive::{SemanticEq, SpanShift};

use super::ca::omission::CaOmissionLeaf;
use super::category::TextWriting;
use super::content::{WordContent, WordPhonetic, WordShortening, WordText};

/// The lexical runs a word's leaves form: text, and phonetic transcription.
/// Every other leaf is a marker that delimits a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeafRun {
    /// Plain word text.
    Text,
    /// The phonetic transcription of an `@u` form.
    Phonetic,
    /// Lengthening colons: `::` is one written run, whatever its count.
    Lengthening,
}

impl LeafRun {
    /// The run `leaf` belongs to, or none for a delimiting marker. Listed
    /// variant by variant, so a new leaf kind must say whether it is a run.
    #[must_use]
    pub const fn of(leaf: &WordContent) -> Option<Self> {
        match leaf {
            WordContent::Text(_) => Some(Self::Text),
            WordContent::Phonetic(_) => Some(Self::Phonetic),
            WordContent::Lengthening(_) => Some(Self::Lengthening),
            WordContent::Shortening(_)
            | WordContent::OverlapPoint(_)
            | WordContent::CAElement(_)
            | WordContent::CADelimiter(_)
            | WordContent::StressMarker(_)
            | WordContent::SyllablePause(_)
            | WordContent::UnderlineBegin(_)
            | WordContent::UnderlineEnd(_)
            | WordContent::CompoundMarker(_)
            | WordContent::CliticBoundary(_)
            | WordContent::LinkageMarker(_) => None,
        }
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Phonetic => "phonetic",
            Self::Lengthening => "lengthening",
        }
    }
}

/// A sequence that splits one run into two leaves: the leaf at `second`
/// belongs to the same run as the one before it, with nothing between them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("items {} and {} are adjacent {} leaves; one run is one leaf", .second - 1, .second, .run.name())]
pub struct AdjacentRunLeaves {
    run: LeafRun,
    second: usize,
}

impl AdjacentRunLeaves {
    /// The run that two leaves split.
    #[must_use]
    pub const fn run(&self) -> LeafRun {
        self.run
    }

    /// The position of the second leaf of the pair.
    #[must_use]
    pub const fn second(&self) -> usize {
        self.second
    }

    /// The refusal for appending `next` at position `at` after `last`: the
    /// producers' builder appends a leaf at a time.
    pub(super) fn appending(
        last: Option<&WordContent>,
        next: &WordContent,
        at: usize,
    ) -> Result<(), Self> {
        Self::find([last.and_then(LeafRun::of), LeafRun::of(next)]).map_err(|refusal| Self {
            second: at,
            ..refusal
        })
    }

    /// The first pair of adjacent leaves of one run among `runs`, the run of
    /// each item in order.
    pub(crate) fn find(runs: impl IntoIterator<Item = Option<LeafRun>>) -> Result<(), Self> {
        let mut previous = None;
        for (at, run) in runs.into_iter().enumerate() {
            if let Some(run) = run
                && previous == Some(run)
            {
                return Err(Self { run, second: at });
            }
            previous = run;
        }
        Ok(())
    }
}

/// A word holding an unindexed overlap point directly followed by a leaf
/// written bare (word text, or a phonetic form) that begins with a digit the
/// grammar reads as the point's index ([`crate::model::is_overlap_index_digit`]):
/// it is written `⌈2er` and read back as the indexed point `⌈2` and `er`. See
/// the module documentation.
///
/// Whether a leaf is written bare depends on the word's category (a CA
/// omission writes its text inside parentheses), so this is a refusal of the
/// word's constructors ([`super::Word::from_marked_content`] and the others),
/// which know the category, and of the producers' builder, which writes bare.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error(
    "item {second} begins with {digit:?} right after an unindexed overlap point, which reads the digit as the point's index"
)]
pub struct IndexDigitAfterPoint {
    second: usize,
    digit: char,
}

impl IndexDigitAfterPoint {
    /// The position of the leaf that begins with the digit.
    #[must_use]
    pub const fn second(&self) -> usize {
        self.second
    }

    /// The digit.
    #[must_use]
    pub const fn digit(&self) -> char {
        self.digit
    }

    /// The first such leaf in `content`, written as `writing` writes a
    /// word's text: the one leaf a CA omission's parenthesis precedes (the
    /// first of [`parenthesized_span`]) is not directly after the point.
    pub(crate) fn find(content: &[WordContent], writing: TextWriting) -> Result<(), Self> {
        let opening = parenthesized_span(content, writing).map(|span| *span.start());
        let glued = content
            .iter()
            .zip(content.iter().skip(1))
            .enumerate()
            .find_map(|(at, (previous, next))| {
                let second = at + 1;
                match (is_unindexed_point(previous), opening == Some(second)) {
                    (true, false) => bare_index_digit(next).map(|digit| Self { second, digit }),
                    (false, _) | (true, true) => None,
                }
            });
        match glued {
            Some(refusal) => Err(refusal),
            None => Ok(()),
        }
    }

    /// The refusal for appending `text` at position `at` after `last`, in a
    /// body whose text is written bare: the producers' builder.
    pub(crate) fn appending_text(
        last: Option<&WordContent>,
        text: &WordText,
        at: usize,
    ) -> Result<(), Self> {
        match (last.is_some_and(is_unindexed_point), index_digit(text)) {
            (true, Some(digit)) => Err(Self { second: at, digit }),
            (true, None) | (false, _) => Ok(()),
        }
    }
}

/// The leaves a CA omission's one pair of parentheses encloses: its first
/// text leaf through its last. The writer and admission both read it, so
/// what is written inside the parentheses and what admission treats as
/// protected by them are one answer. `None` for bare writing or a word with
/// no text.
pub(crate) fn parenthesized_span(
    content: &[WordContent],
    writing: TextWriting,
) -> Option<std::ops::RangeInclusive<usize>> {
    match writing {
        TextWriting::Bare => None,
        TextWriting::Parenthesized => {
            let is_text = |leaf: &WordContent| matches!(leaf, WordContent::Text(_));
            let first = content.iter().position(is_text)?;
            let last = content.iter().rposition(is_text)?;
            Some(first..=last)
        }
    }
}

/// A CA omission word's leaves that one pair of parentheses cannot write so
/// that they read back as the same word. The writer puts the leaves from the
/// first text through the last ([`parenthesized_span`]) inside the
/// parentheses, and both parsers read there only a shortening's body (text
/// and a linkage `_`), and beside it only non-lexical markers, which is the
/// shape a CA omission is read in (`⌊(ja)`, `(a):`). So `(a⌈b)` or `(a:b)` is
/// no CHAT, `(a)+` or `(a)(b)` reads as other words, and a word with no text
/// has no parentheses to write.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CaOmissionNotOneSpan {
    /// The word has no text leaf to write inside parentheses.
    #[error("a CA omission has no text to write inside its parentheses")]
    NoText,
    /// A leaf inside the span is neither text nor a linkage.
    #[error(
        "item {at} of a CA omission lies inside its parentheses but is neither text nor a linkage `_`, the only items a shortening's body holds"
    )]
    Interrupted {
        /// The leaf's position.
        at: usize,
    },
    /// A leaf outside the span is lexical material or a shortening, which
    /// a CA omission holds only inside its parentheses.
    #[error(
        "item {at} of a CA omission lies outside its parentheses but is lexical material or a shortening; only non-lexical marks stand beside them"
    )]
    Beside {
        /// The leaf's position.
        at: usize,
    },
}

impl CaOmissionNotOneSpan {
    /// The refusal for `content` written as `writing` writes a word's text:
    /// none for bare writing.
    pub(crate) fn find(content: &[WordContent], writing: TextWriting) -> Result<(), Self> {
        match writing {
            TextWriting::Bare => Ok(()),
            TextWriting::Parenthesized => {
                let span = parenthesized_span(content, writing).ok_or(Self::NoText)?;
                // Inside the parentheses a shortening's body; beside them
                // only what a CA omission is read with (`CaOmissionLeaf`).
                let misplaced = content.iter().enumerate().find_map(|(at, leaf)| {
                    match (span.contains(&at), in_shortening_body(leaf)) {
                        (true, true) => None,
                        (true, false) => Some(Self::Interrupted { at }),
                        (false, _) => match CaOmissionLeaf::of(leaf) {
                            CaOmissionLeaf::Beside => None,
                            CaOmissionLeaf::Shortening | CaOmissionLeaf::Lexical => {
                                Some(Self::Beside { at })
                            }
                        },
                    }
                });
                match misplaced {
                    Some(refusal) => Err(refusal),
                    None => Ok(()),
                }
            }
        }
    }
}

/// Whether a shortening's body can hold `leaf`: text and a linkage join
/// (`(a_b)`), as the grammar's `shortening` reads them.
const fn in_shortening_body(leaf: &WordContent) -> bool {
    match leaf {
        WordContent::Text(_) | WordContent::LinkageMarker(_) => true,
        WordContent::Phonetic(_)
        | WordContent::Shortening(_)
        | WordContent::OverlapPoint(_)
        | WordContent::CAElement(_)
        | WordContent::CADelimiter(_)
        | WordContent::StressMarker(_)
        | WordContent::Lengthening(_)
        | WordContent::SyllablePause(_)
        | WordContent::UnderlineBegin(_)
        | WordContent::UnderlineEnd(_)
        | WordContent::CompoundMarker(_)
        | WordContent::CliticBoundary(_) => false,
    }
}

/// Why a word's leaves have no written form that reads back as the same
/// word, as the word's category writes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum WrittenWordRefusal {
    /// A CA omission's leaves are not one parenthesized body.
    #[error(transparent)]
    CaOmissionNotOneSpan(#[from] CaOmissionNotOneSpan),
    /// A digit right after an unindexed overlap point would be read as its
    /// index.
    #[error(transparent)]
    IndexDigitAfterPoint(#[from] IndexDigitAfterPoint),
}

impl WrittenWordRefusal {
    /// The word constructors' one admission of a word's leaves as `writing`
    /// writes them.
    pub(crate) fn find(content: &[WordContent], writing: TextWriting) -> Result<(), Self> {
        CaOmissionNotOneSpan::find(content, writing)?;
        IndexDigitAfterPoint::find(content, writing)?;
        Ok(())
    }
}

/// An overlap point with no index. An indexed point already ends in its
/// one-digit index, so whatever follows it is read as written.
const fn is_unindexed_point(leaf: &WordContent) -> bool {
    matches!(leaf, WordContent::OverlapPoint(point) if point.index.is_none())
}

/// The index digit a leaf written as bare text begins with, if any.
fn bare_index_digit(leaf: &WordContent) -> Option<char> {
    match leaf {
        WordContent::Text(text) => index_digit(text),
        WordContent::Phonetic(phonetic) => index_digit(phonetic),
        WordContent::Shortening(_)
        | WordContent::OverlapPoint(_)
        | WordContent::CAElement(_)
        | WordContent::CADelimiter(_)
        | WordContent::StressMarker(_)
        | WordContent::Lengthening(_)
        | WordContent::SyllablePause(_)
        | WordContent::UnderlineBegin(_)
        | WordContent::UnderlineEnd(_)
        | WordContent::CompoundMarker(_)
        | WordContent::CliticBoundary(_)
        | WordContent::LinkageMarker(_) => None,
    }
}

/// The first character of `text` when it is a digit the grammar reads as
/// an overlap point's index.
fn index_digit(text: &str) -> Option<char> {
    text.chars()
        .next()
        .filter(|&digit| crate::model::is_overlap_index_digit(digit))
}

/// Word leaves no written form can glue together, so a word takes them
/// without an [`IndexDigitAfterPoint`] refusal ([`super::Word::replace_glue_free`]):
/// one leaf (nothing precedes it), text runs and joins with no overlap point
/// (a generated `%wor` display spelling), or a sequence whose text and
/// phonetic leaves were all rewritten to letters ([`WordContents::map_runs`]).
/// Made only by those routes.
#[derive(Clone, Debug)]
pub struct GlueFreeContents(WordContents);

impl GlueFreeContents {
    /// One leaf.
    pub(crate) fn single(leaf: WordContent) -> Self {
        Self(WordContents::single(leaf))
    }

    /// The leaves.
    pub(crate) fn into_contents(self) -> WordContents {
        self.0
    }
}

/// Text runs and joins, appended in order, with no overlap point: what
/// [`super::Word::joined`] and a generated `%wor` display word are made of.
/// Text after text extends that run, as written.
#[derive(Default)]
pub(crate) struct TextAndJoins(WordContents);

impl TextAndJoins {
    /// Append text.
    pub(crate) fn push_text(&mut self, text: WordText) {
        self.0.push_text(text);
    }

    /// Append a join.
    pub(crate) fn push_join(&mut self, join: super::Join) {
        self.0.push_join(join);
    }

    /// The leaves, which no overlap point can glue.
    pub(crate) fn finish(self) -> GlueFreeContents {
        GlueFreeContents(self.0)
    }
}

/// Ordered sequence of [`WordContent`] elements that make up a word's internal structure.
///
/// A whole text leaf stays inline. Multipart bodies spill to their ordered
/// backing allocation.
/// Dereferences to a slice of [`WordContent`]. No two adjacent leaves belong
/// to one run (see the module documentation).
///
/// References:
/// - <https://talkbank.org/0info/manuals/CHAT.html#Words>
/// - <https://talkbank.org/0info/manuals/CHAT.html#Word_Tier>
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, SemanticEq, SpanShift, Default)]
#[serde(transparent)]
#[schemars(transparent)]
pub struct WordContents(
    #[schemars(with = "Vec<WordContent>")] pub(super) SmallVec<[WordContent; 1]>,
);

impl WordContents {
    /// Admit `content` in order.
    ///
    /// Structural validation (for example empty-content checks) happens
    /// later; this admission holds the one-run-one-leaf invariant. What a
    /// leaf may stand next to in its word's written form (a digit after an
    /// unindexed overlap point) depends on the word's category and is the
    /// word constructors' admission ([`IndexDigitAfterPoint`]).
    ///
    /// # Errors
    /// [`AdjacentRunLeaves`] when two adjacent leaves belong to one run
    /// (text, phonetic or lengthening).
    pub fn new(content: impl IntoIterator<Item = WordContent>) -> Result<Self, AdjacentRunLeaves> {
        let content: SmallVec<[WordContent; 1]> = content.into_iter().collect();
        AdjacentRunLeaves::find(content.iter().map(LeafRun::of))?;
        Ok(Self(content))
    }

    /// Admit `content` as it would be written: a text or phonetic leaf
    /// directly after a leaf of the same run extends that run, since CHAT
    /// writes the two as one and reads them back as one. So a rewrite that
    /// builds a word's leaves (pseudonymization's replacement of a name
    /// component) has no split text run to handle; the model it builds is
    /// the word its written form reads back as.
    ///
    /// # Errors
    /// [`AdjacentRunLeaves`] for two adjacent lengthenings: no parser makes
    /// them, so no rewrite of a parsed word should, and one would write a
    /// single run of colons.
    pub fn as_written(
        content: impl IntoIterator<Item = WordContent>,
    ) -> Result<Self, AdjacentRunLeaves> {
        let mut written: SmallVec<[WordContent; 1]> = SmallVec::new();
        for leaf in content {
            match (written.last_mut(), leaf) {
                (Some(WordContent::Text(run)), WordContent::Text(next)) => {
                    *run = run.followed_by(&next);
                }
                (Some(WordContent::Phonetic(run)), WordContent::Phonetic(next)) => {
                    *run = run.followed_by(&next);
                }
                (_, leaf) => written.push(leaf),
            }
        }
        AdjacentRunLeaves::find(written.iter().map(LeafRun::of))?;
        Ok(Self(written))
    }

    /// One leaf, which no adjacent leaf can split.
    #[must_use]
    pub fn single(leaf: WordContent) -> Self {
        let mut content = SmallVec::new();
        content.push(leaf);
        Self(content)
    }

    /// Append text: after a text leaf it extends that run, since the two are
    /// one run as written; otherwise it is a new leaf. Producers append
    /// admitted written text; the extension of an empty recovery text is
    /// [`WordText::followed_by`]'s. Callers append text only after text, a
    /// join or nothing, never after an overlap point (the producers' builder
    /// checks that case before it gets here).
    pub(super) fn push_text(&mut self, text: WordText) {
        match self.0.last_mut() {
            Some(WordContent::Text(run)) => *run = run.followed_by(&text),
            Some(_) | None => self.0.push(WordContent::Text(text)),
        }
    }

    /// Append a join item, which delimits runs.
    pub(super) fn push_join(&mut self, join: super::Join) {
        self.0.push(join.unlocated_item());
    }

    /// The last leaf, which decides what an appended leaf may be.
    pub(super) fn last(&self) -> Option<&WordContent> {
        self.0.last()
    }

    /// Rewrite every text and phonetic leaf to letters and every shortening
    /// to another, keeping every other leaf as it is. Each leaf keeps its
    /// kind and place, so the result splits no run either; and the new text
    /// and phonetic leaves are ASCII lowercase letters, never a digit, and a
    /// shortening is written inside its parentheses, so nothing can be read
    /// as the index of an overlap point before it: the result is
    /// [`GlueFreeContents`].
    #[must_use]
    pub fn map_runs(
        &self,
        mut text: impl FnMut(&WordText) -> crate::model::AsciiLowercaseText,
        mut phonetic: impl FnMut(&WordPhonetic) -> crate::model::AsciiLowercaseText,
        mut shortening: impl FnMut(&WordShortening) -> WordShortening,
    ) -> GlueFreeContents {
        GlueFreeContents(Self(
            self.0
                .iter()
                .map(|leaf| match leaf {
                    WordContent::Text(leaf) => WordContent::Text(WordText::from(text(leaf))),
                    WordContent::Phonetic(leaf) => WordContent::Phonetic(WordPhonetic::from(
                        phonetic(leaf).as_non_empty().clone(),
                    )),
                    WordContent::Shortening(leaf) => WordContent::Shortening(shortening(leaf)),
                    WordContent::OverlapPoint(_)
                    | WordContent::CAElement(_)
                    | WordContent::CADelimiter(_)
                    | WordContent::StressMarker(_)
                    | WordContent::Lengthening(_)
                    | WordContent::SyllablePause(_)
                    | WordContent::UnderlineBegin(_)
                    | WordContent::UnderlineEnd(_)
                    | WordContent::CompoundMarker(_)
                    | WordContent::CliticBoundary(_)
                    | WordContent::LinkageMarker(_) => leaf.clone(),
                })
                .collect(),
        ))
    }

    /// Returns `true` when this word has no content elements.
    ///
    /// Empty content is usually a parser-recovery artifact and is reported by
    /// validation as `E2xx`/empty-word-content style diagnostics.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Borrow this buffer's ordered leaves.
    pub fn as_slice(&self) -> &[WordContent] {
        self.0.as_slice()
    }

    /// Replace the shortening at `index`, one `CaOmission::inspect` found,
    /// with its body as plain text and linkage items. Any other item there is
    /// left as it is.
    pub(super) fn open_shortening(&mut self, index: usize) {
        if !matches!(self.0.get(index), Some(WordContent::Shortening(_))) {
            return;
        }
        let WordContent::Shortening(shortening) = self.0.remove(index) else {
            return;
        };
        let body = shortening.into_body().into_iter().map(|item| match item {
            super::ShorteningItem::Text(text) => WordContent::Text(text),
            super::ShorteningItem::Linkage(marker) => WordContent::LinkageMarker(marker),
        });
        self.0.insert_many(index, body);
    }
}

impl std::ops::Deref for WordContents {
    type Target = [WordContent];

    /// Borrow the admitted sequence independently of its storage.
    fn deref(&self) -> &Self::Target {
        self.as_slice()
    }
}

impl<'a> IntoIterator for &'a WordContents {
    type Item = &'a WordContent;
    type IntoIter = std::slice::Iter<'a, WordContent>;

    /// Iterates borrowed word-content elements.
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl IntoIterator for WordContents {
    type Item = WordContent;
    type IntoIter = smallvec::IntoIter<[WordContent; 1]>;

    /// Consumes the wrapper and yields owned content elements.
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

/// Read through the one admission: JSON holding two adjacent leaves of one
/// run is refused, never merged.
impl<'de> Deserialize<'de> for WordContents {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let content = Vec::<WordContent>::deserialize(deserializer)?;
        Self::new(content).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AdjacentRunLeaves, CaOmissionNotOneSpan, IndexDigitAfterPoint, LeafRun, WordContents,
        WrittenWordRefusal,
    };
    use crate::model::{
        OverlapIndex, OverlapPoint, OverlapPointKind, Word, WordCategory, WordContent,
        WordLengthening, WordLinkageMarker, WordPhonetic, WordText,
    };

    /// The run and position of an adjacent-run refusal.
    fn split_run(refusal: Option<AdjacentRunLeaves>) -> Option<(LeafRun, usize)> {
        refusal.map(|split| (split.run(), split.second()))
    }

    fn colon() -> WordContent {
        WordContent::Lengthening(WordLengthening::new(crate::Location::Unlocated))
    }

    fn top(index: Option<OverlapIndex>) -> WordContent {
        WordContent::OverlapPoint(OverlapPoint::new(
            crate::Location::Unlocated,
            OverlapPointKind::TopOverlapBegin,
            index,
        ))
    }

    fn text(spelling: crate::WordTextLiteral) -> WordContent {
        WordContent::Text(WordText::from(spelling))
    }

    /// Guards: no admission route stores one text or phonetic run as two adjacent leaves, the
    ///   shape that made the sanitizer write one placeholder per leaf and so a word that read
    ///   back as a different one.
    /// Kind: wire
    /// Not a type: the refusal is the type's own admission; what remains outside the compiler
    ///   is that `new` and the JSON reader actually scan for the pair and that a delimiting
    ///   item between two runs is admitted, over the external JSON bytes a reader receives.
    /// State: none
    /// Concurrency: none
    #[test]
    fn adjacent_leaves_of_one_run_are_refused_on_every_admission()
    -> Result<(), Box<dyn std::error::Error>> {
        let split_text = [text(crate::word_text!("a")), text(crate::word_text!("b"))];
        let refused = WordContents::new(split_text.clone()).err();
        assert_eq!(split_run(refused), Some((LeafRun::Text, 1)));
        // `no` then `:` then `:` is written `no::`, one lengthening of two.
        assert_eq!(
            split_run(WordContents::new([text(crate::word_text!("no")), colon(), colon()]).err()),
            Some((LeafRun::Lengthening, 2))
        );
        let sound = WordPhonetic::from(crate::model::NonEmptyString::new("a")?);
        let split_phonetic = [
            WordContent::Phonetic(sound.clone()),
            WordContent::Phonetic(sound),
        ];
        assert_eq!(
            split_run(WordContents::new(split_phonetic).err()).map(|(run, _)| run),
            Some(LeafRun::Phonetic)
        );
        let delimited = [
            text(crate::word_text!("a")),
            WordContent::LinkageMarker(WordLinkageMarker::new(crate::Location::Unlocated)),
            text(crate::word_text!("b")),
        ];
        let admitted = WordContents::new(delimited)?;
        let wire = serde_json::to_value(&admitted)?;
        assert_eq!(serde_json::from_value::<WordContents>(wire)?, admitted);
        let split_wire = serde_json::to_value(split_text)?;
        assert!(serde_json::from_value::<WordContents>(split_wire).is_err());
        Ok(())
    }

    /// Guards: `as_written` joins touching text and phonetic leaves into the one leaf writing
    ///   makes of them and keeps a delimited pair apart, so the pseudonymizer's rewritten word is
    ///   the word its text reads back as; two adjacent lengthenings, which no parser makes, are
    ///   refused rather than merged.
    /// Kind: policy
    /// Not a type: the type guarantees the result has no split run; that the join keeps the
    ///   spellings in order, joins phonetic runs too and leaves delimited leaves alone is the
    ///   algorithm, which no signature states.
    /// State: none
    /// Concurrency: none
    #[test]
    fn as_written_joins_touching_leaves_of_one_run() -> Result<(), Box<dyn std::error::Error>> {
        let linkage =
            || WordContent::LinkageMarker(WordLinkageMarker::new(crate::Location::Unlocated));
        let sound = |spelling: &str| -> Result<WordContent, Box<dyn std::error::Error>> {
            Ok(WordContent::Phonetic(WordPhonetic::from(
                crate::model::NonEmptyString::new(spelling)?,
            )))
        };
        let written = WordContents::as_written([
            text(crate::word_text!("a")),
            text(crate::word_text!("b")),
            linkage(),
            text(crate::word_text!("c")),
            sound("x")?,
            sound("y")?,
        ])?;
        let expected = WordContents::new([
            text(crate::word_text!("ab")),
            linkage(),
            text(crate::word_text!("c")),
            sound("xy")?,
        ])?;
        assert_eq!(written, expected);
        assert_eq!(
            split_run(
                WordContents::as_written([text(crate::word_text!("no")), colon(), colon()]).err()
            ),
            Some((LeafRun::Lengthening, 2))
        );
        Ok(())
    }

    /// Guards: no route builds a word whose written form puts text beginning with a digit `1`
    ///   to `9` directly after an unindexed overlap point, which reads back as the indexed point
    ///   (`butt⌈2er` is `⌈2` then `er`): the word constructors, given the word's category, and
    ///   the producers' builder refuse it, and a CA omission word's own leaves are refused in a
    ///   word that writes them bare. Admitted: an indexed point before a digit (`⌈23er`), a
    ///   letter after an unindexed point, and a CA omission's parenthesized text (`⌈(2er)`), also
    ///   through JSON.
    /// Kind: wire
    /// Not a type: whether a leaf may follow a point depends on the point's index, the leaf's
    ///   first character and the word's category, three values the leaf types do not relate;
    ///   that each route runs the check is observable only by calling it, over JSON bytes too.
    /// State: none
    /// Concurrency: none
    #[test]
    fn an_index_digit_after_an_unindexed_point_is_refused_on_every_route()
    -> Result<(), Box<dyn std::error::Error>> {
        let unlocated = crate::Location::Unlocated;
        let glued = WordContents::new([
            text(crate::word_text!("butt")),
            top(None),
            text(crate::word_text!("2er")),
        ])?;
        let expected = IndexDigitAfterPoint {
            second: 2,
            digit: '2',
        };
        let refused = Some(WrittenWordRefusal::IndexDigitAfterPoint(expected));
        assert_eq!(Word::from_content(unlocated, glued.clone()).err(), refused);
        let plain = Word::new(unlocated, WordText::from(crate::word_text!("butter")));
        assert_eq!(plain.clone().with_content(glued).err(), refused);
        // A phonetic form is written bare too, and `1` is read as an index
        // (one both parsers refuse).
        let phonetic = WordPhonetic::from(crate::model::NonEmptyString::new("1a")?);
        assert!(matches!(
            Word::from_content(
                unlocated,
                WordContents::new([top(None), WordContent::Phonetic(phonetic)])?
            ),
            Err(WrittenWordRefusal::IndexDigitAfterPoint(refusal)) if refusal.digit() == '1'
        ));
        // The producers' builder refuses the same append.
        let mut body = super::super::WrittenWordBodyBuilder::default();
        body.push_text(super::super::WrittenWordText::new("butt")?)?;
        body.push_overlap(OverlapPoint::new(
            unlocated,
            OverlapPointKind::TopOverlapBegin,
            None,
        ));
        assert_eq!(
            body.push_text(super::super::WrittenWordText::new("2er")?),
            Err(expected)
        );

        // Controls: an indexed point ends in its one digit (`⌈23er`) and a
        // letter is no index (`⌈er`).
        Word::from_content(
            unlocated,
            WordContents::new([
                top(Some(OverlapIndex::FIRST)),
                text(crate::word_text!("3er")),
            ])?,
        )?;
        Word::from_content(
            unlocated,
            WordContents::new([top(None), text(crate::word_text!("er"))])?,
        )?;
        // A CA omission word writes its text in parentheses (`⌈(2er)`), so
        // it is admitted, through JSON too; its leaves are refused in a word
        // that writes them bare, by constructor and by JSON.
        let opened = WordContents::new([top(None), text(crate::word_text!("2er"))])?;
        let ca_word = Word::from_marked_content(
            unlocated,
            opened.clone(),
            Some(WordCategory::CAOmission),
            None,
        )?;
        assert_eq!(ca_word.to_chat(), "\u{2308}(2er)");
        let decoded: Word = serde_json::from_value(serde_json::to_value(&ca_word)?)?;
        assert_eq!(decoded.content(), ca_word.content());
        let index_digit = |refusal: Option<WrittenWordRefusal>| match refusal {
            Some(WrittenWordRefusal::IndexDigitAfterPoint(refusal)) => Some(refusal.digit()),
            Some(WrittenWordRefusal::CaOmissionNotOneSpan(_)) | None => None,
        };
        assert_eq!(
            index_digit(Word::from_content(unlocated, ca_word.contents()).err()),
            Some('2')
        );
        assert_eq!(index_digit(plain.with_content(opened).err()), Some('2'));
        let mut bare = serde_json::to_value(&ca_word)?;
        let removed = bare
            .as_object_mut()
            .ok_or("a word's JSON is an object")?
            .remove("category");
        assert!(
            removed.is_some(),
            "the CA omission word's JSON names its category"
        );
        assert!(serde_json::from_value::<Word>(bare).is_err());
        Ok(())
    }

    /// Guards: a CA omission is written with one pair of parentheses around its opened body,
    ///   first text through last, so a linkage inside it (`(all_right)`) is written as it was
    ///   read and not as two shortenings (`(all)_(right)`), and a mark beside it stays outside.
    /// Kind: wire
    /// Not a type: the written bytes are the writer's; the enclosed span is one function both
    ///   the writer and admission read, and this observes the bytes it produces.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_ca_omission_is_written_inside_one_pair_of_parentheses()
    -> Result<(), Box<dyn std::error::Error>> {
        let unlocated = crate::Location::Unlocated;
        let linkage = WordContent::LinkageMarker(WordLinkageMarker::new(unlocated));
        let word = Word::from_marked_content(
            unlocated,
            WordContents::new([
                top(None),
                text(crate::word_text!("all")),
                linkage,
                text(crate::word_text!("right")),
            ])?,
            Some(WordCategory::CAOmission),
            None,
        )?;
        assert_eq!(word.to_chat(), "\u{2308}(all_right)");
        Ok(())
    }

    /// Guards: a CA omission word holds exactly what one pair of parentheses writes as a
    ///   shortening body (text and linkage, from its first text to its last) with only
    ///   non-lexical marks beside it: one with a mark, lengthening or join inside that span
    ///   (`(a⌈b)`, `(a:b)`, `(a+b)`), which both parsers refuse to read, with lexical material
    ///   beside it (`(a)+`), or with no text, is refused by every constructor and by JSON, while
    ///   marks outside the span (`⌈(a):`) are admitted.
    /// Kind: wire
    /// Not a type: the span is a run of the content decided by the category, which the leaf
    ///   sequence's type does not relate; that each route checks it, over JSON bytes too, is
    ///   observable only by calling it.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_ca_omission_holds_one_parenthesized_shortening_body()
    -> Result<(), Box<dyn std::error::Error>> {
        let unlocated = crate::Location::Unlocated;
        let ca = |leaves: Vec<WordContent>| -> Result<Result<Word, WrittenWordRefusal>, super::AdjacentRunLeaves> {
            Ok(Word::from_marked_content(
                unlocated,
                WordContents::new(leaves)?,
                Some(WordCategory::CAOmission),
                None,
            ))
        };
        let interrupted = |at| {
            Some(WrittenWordRefusal::CaOmissionNotOneSpan(
                CaOmissionNotOneSpan::Interrupted { at },
            ))
        };
        let a = || text(crate::word_text!("a"));
        let b = || text(crate::word_text!("b"));
        let join = WordContent::CompoundMarker(crate::model::WordCompoundMarker::new(unlocated));
        assert_eq!(ca(vec![a(), top(None), b()])?.err(), interrupted(1));
        assert_eq!(ca(vec![a(), colon(), b()])?.err(), interrupted(1));
        assert_eq!(ca(vec![a(), join.clone(), b()])?.err(), interrupted(1));
        // Beside the parentheses only non-lexical marks: `(a)+` is no
        // CA omission.
        assert_eq!(
            ca(vec![a(), join])?.err(),
            Some(WrittenWordRefusal::CaOmissionNotOneSpan(
                CaOmissionNotOneSpan::Beside { at: 1 }
            ))
        );
        assert_eq!(
            ca(vec![top(None)])?.err(),
            Some(WrittenWordRefusal::CaOmissionNotOneSpan(
                CaOmissionNotOneSpan::NoText
            ))
        );
        // The same leaves are refused when an existing CA omission takes them.
        let legal = ca(vec![top(None), a(), colon()])??;
        assert_eq!(legal.to_chat(), "\u{2308}(a):");
        assert_eq!(
            legal
                .clone()
                .with_content(WordContents::new([a(), colon(), b()])?)
                .err(),
            interrupted(1)
        );
        // JSON naming the category with such leaves is refused.
        let mut wire = serde_json::to_value(&legal)?;
        let content = wire
            .as_object_mut()
            .ok_or("a word's JSON is an object")?
            .get_mut("content")
            .ok_or("a word's JSON holds its content")?;
        *content = serde_json::to_value([a(), colon(), b()])?;
        assert!(serde_json::from_value::<Word>(wire).is_err());
        Ok(())
    }
}
