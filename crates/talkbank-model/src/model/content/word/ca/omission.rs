//! The CA-omission canonicalization, owned once.
//!
//! Under `@Options: CA`, a word written entirely in parentheses is a CA
//! OMISSION, which is a different thing from a CHAT shortening: `(be)cause` is
//! a partly-unpronounced word, while a standalone `(ja)` is the CA notation for
//! a token the transcriber heard but is not asserting was fully articulated.
//! The model records that as [`WordCategory::CAOmission`] with the parenthesized
//! material as ordinary [`WordContent::Text`], so downstream rules see a word
//! with content rather than a word made only of unspoken material.
//!
//! # Why this lives in the model and not in a parser
//!
//! Both parser backends performed this rewrite, in two hand-written copies, and
//! the copies had drifted on BOTH of their conditions:
//!
//! | | which words qualify | which category |
//! |---|---|---|
//! | tree-sitter | one `Shortening` plus any number of non-lexical markers | `None` or already `CAOmission` |
//! | re2c | `content.len() == 1`, nothing else allowed | `None` only |
//!
//! So `⌊(ja)`, an overlap marker followed by a parenthesized word and utterly
//! ordinary in CA corpora, normalized under tree-sitter and did not under re2c.
//! The consequence was a spurious E209 "word has no spoken content" on 246
//! occurrences in a 3,000-file corpus sample, reported by
//! `chatter validate --parser re2c` against files the default backend reads as
//! clean.
//!
//! One rule, one owner, so the two backends cannot disagree about it again.

use crate::alignment::helpers::{WordItemMut, walk_words_mut};
use crate::model::{Word, WordCategory, WordContent};

/// What a leaf can be in a CA omission word: the one decision both the
/// normalization here (which shortening qualifies) and the word's admission
/// ([`super::super::CaOmissionNotOneSpan`], which opened word the writer can
/// write) read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::model::content::word) enum CaOmissionLeaf {
    /// The parenthesized material, before it is opened.
    Shortening,
    /// Lexical material, which a CA omission holds only inside its
    /// parentheses (text, a linkage, a join, a phonetic form).
    Lexical,
    /// A non-lexical marker, which may stand beside the parentheses
    /// (`⌊(ja)`, `(a):`).
    Beside,
}

impl CaOmissionLeaf {
    pub(in crate::model::content::word) const fn of(leaf: &WordContent) -> Self {
        match leaf {
            WordContent::Shortening(_) => Self::Shortening,
            WordContent::Text(_)
            | WordContent::Phonetic(_)
            | WordContent::CompoundMarker(_)
            | WordContent::LinkageMarker(_) => Self::Lexical,
            WordContent::OverlapPoint(_)
            | WordContent::CAElement(_)
            | WordContent::CADelimiter(_)
            | WordContent::StressMarker(_)
            | WordContent::Lengthening(_)
            | WordContent::SyllablePause(_)
            | WordContent::UnderlineBegin(_)
            | WordContent::UnderlineEnd(_)
            | WordContent::CliticBoundary(_) => Self::Beside,
        }
    }
}

/// One qualifying shortening in its original word, by its position. Only
/// `inspect` constructs this; a second shortening or lexical content beside
/// it refuses it.
pub(in crate::model::content::word) struct CaOmission {
    index: usize,
}

impl CaOmission {
    pub(in crate::model::content::word) fn inspect(
        content: &[WordContent],
        category: Option<&WordCategory>,
    ) -> Option<Self> {
        if matches!(category, Some(category) if *category != WordCategory::CAOmission) {
            return None;
        }
        let mut found = None;
        for (index, item) in content.iter().enumerate() {
            match CaOmissionLeaf::of(item) {
                CaOmissionLeaf::Shortening => {
                    if found.is_some() {
                        return None;
                    }
                    found = Some(Self { index });
                }
                CaOmissionLeaf::Lexical => return None,
                CaOmissionLeaf::Beside => {}
            }
        }
        found
    }

    /// The position of the shortening whose body becomes plain text and
    /// linkage items.
    pub(in crate::model::content::word) const fn index(self) -> usize {
        self.index
    }
}

/// Whether fragment interpretation needs the CA option for this word.
///
/// This uses the normalization owner's shape admission, including non-lexical
/// markers, rather than a second one-item approximation in the main tier.
pub fn requires_ca_omission_context(word: &Word) -> bool {
    matches!(word.category(), Some(WordCategory::CAOmission))
        || CaOmission::inspect(word.content(), word.category()).is_some()
}

/// Rewrite a standalone CA-omission shortening into text, in place.
///
/// A no-op unless the word qualifies: exactly one [`WordContent::Shortening`],
/// no lexical content beside it, and a category that is either absent or
/// already [`WordCategory::CAOmission`]. Mixed content such as `(be)cause` is
/// a genuine shortening and is left exactly as it is.
///
/// Callers apply this only in CA mode; the function itself expresses which
/// SHAPES qualify, not the policy about when to ask.
pub fn normalize_ca_omission_word(word: &mut Word) {
    word.normalize_structured_ca_omission();
}

/// The same normalization for a single main tier, as the fragment APIs need.
pub fn normalize_ca_omissions_in_main_tier(main: &mut crate::model::MainTier) {
    walk_words_mut(main.content.content.as_mut_slice(), None, &mut |item| {
        match item {
            WordItemMut::Word(word) => normalize_ca_omission_word(word),
            WordItemMut::ReplacedWord(replaced) => {
                normalize_ca_omission_word(&mut replaced.word);
                for word in &mut replaced.replacement.words {
                    normalize_ca_omission_word(word);
                }
            }
            // A separator carries no word to normalize.
            WordItemMut::Separator(_) => {}
        }
    });
}

/// Canonical omission normalization preserves the typed content owner's recovery evidence.
/// The operation exposes no arbitrary mutable tier access.
pub trait NormalizeCaOmissions: normalization_owner::Sealed {
    /// Borrow the main tier to inspect context-dependent omission spellings.
    fn main_tier(&self) -> &crate::model::MainTier;
    /// Apply the model's canonical omission transformation.
    fn normalize_ca_omissions(&mut self);
}
mod normalization_owner {
    pub trait Sealed {}
    impl Sealed for crate::model::MainTier {}
    impl Sealed for crate::model::Utterance {}
}
impl NormalizeCaOmissions for crate::model::MainTier {
    fn main_tier(&self) -> &Self {
        self
    }
    fn normalize_ca_omissions(&mut self) {
        normalize_ca_omissions_in_main_tier(self);
    }
}
