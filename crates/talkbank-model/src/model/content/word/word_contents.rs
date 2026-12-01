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

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use smallvec::SmallVec;
use talkbank_derive::{SemanticEq, SpanShift};

use super::content::{WordContent, WordPhonetic, WordShortening, WordText};

/// The lexical runs a word's leaves form: text, and phonetic transcription.
/// Every other leaf is a marker that delimits a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeafRun {
    /// Plain word text.
    Text,
    /// The phonetic transcription of an `@u` form.
    Phonetic,
}

impl LeafRun {
    /// The run `leaf` belongs to, or none for a delimiting marker. Listed
    /// variant by variant, so a new leaf kind must say whether it is a run.
    #[must_use]
    pub const fn of(leaf: &WordContent) -> Option<Self> {
        match leaf {
            WordContent::Text(_) => Some(Self::Text),
            WordContent::Phonetic(_) => Some(Self::Phonetic),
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

    const fn name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Phonetic => "phonetic",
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
    /// later; this admission holds only the one-run-one-leaf invariant.
    ///
    /// # Errors
    /// [`AdjacentRunLeaves`] when two adjacent leaves are both text or both
    /// phonetic.
    pub fn new(content: impl IntoIterator<Item = WordContent>) -> Result<Self, AdjacentRunLeaves> {
        let content: SmallVec<[WordContent; 1]> = content.into_iter().collect();
        AdjacentRunLeaves::find(content.iter().map(LeafRun::of))?;
        Ok(Self(content))
    }

    /// Admit `content` as it would be written: a text or phonetic leaf
    /// directly after a leaf of the same run extends that run, since CHAT
    /// writes the two as one and reads them back as one. Total, so a
    /// rewrite that builds a word's leaves (pseudonymization's replacement
    /// of a name component) has no split-run refusal to handle; the model it
    /// builds is the word its written form reads back as.
    #[must_use]
    pub fn as_written(content: impl IntoIterator<Item = WordContent>) -> Self {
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
        Self(written)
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
    /// [`WordText::followed_by`]'s.
    pub(crate) fn push_text(&mut self, text: WordText) {
        match self.0.last_mut() {
            Some(WordContent::Text(run)) => *run = run.followed_by(&text),
            Some(_) | None => self.0.push(WordContent::Text(text)),
        }
    }

    /// Append a join item, which delimits runs.
    pub(crate) fn push_join(&mut self, join: super::Join) {
        self.0.push(join.unlocated_item());
    }

    /// Rewrite every text, phonetic and shortening leaf, keeping every other
    /// leaf as it is. Each leaf keeps its kind and place, so the result
    /// splits no run either.
    #[must_use]
    pub fn map_runs(
        &self,
        mut text: impl FnMut(&WordText) -> WordText,
        mut phonetic: impl FnMut(&WordPhonetic) -> WordPhonetic,
        mut shortening: impl FnMut(&WordShortening) -> WordShortening,
    ) -> Self {
        Self(
            self.0
                .iter()
                .map(|leaf| match leaf {
                    WordContent::Text(leaf) => WordContent::Text(text(leaf)),
                    WordContent::Phonetic(leaf) => WordContent::Phonetic(phonetic(leaf)),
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
        )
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
    use super::{LeafRun, WordContents};
    use crate::model::{WordContent, WordLinkageMarker, WordPhonetic, WordText};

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
        assert_eq!(
            refused.map(|refusal| (refusal.run(), refusal.second())),
            Some((LeafRun::Text, 1))
        );
        let sound = WordPhonetic::from(crate::model::NonEmptyString::new("a")?);
        let split_phonetic = [
            WordContent::Phonetic(sound.clone()),
            WordContent::Phonetic(sound),
        ];
        assert_eq!(
            WordContents::new(split_phonetic)
                .err()
                .map(|refusal| refusal.run()),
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

    /// Guards: `as_written` joins touching leaves of one run into the one leaf writing makes
    ///   of them and keeps a delimited pair apart, so the pseudonymizer's rewritten word is the
    ///   word its text reads back as.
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
        ]);
        let expected = WordContents::new([
            text(crate::word_text!("ab")),
            linkage(),
            text(crate::word_text!("c")),
            sound("xy")?,
        ])?;
        assert_eq!(written, expected);
        Ok(())
    }
}
