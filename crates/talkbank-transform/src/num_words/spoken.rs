//! The typed result of reading a number aloud: a nonempty sequence of
//! admitted CHAT words.
//!
//! Every composer in this module tree builds a [`SpokenNumber`] word by word
//! (a table phrase admitted into words where it is read, compounds put one
//! after the other, a changed word admitted again), so a caller building
//! word nodes takes the words as they are and never splits text on spaces.

use talkbank_model::WordTextLiteral;
use talkbank_model::model::{NonEmptyVec, WordText};

/// A number read aloud: one or more CHAT words, each admitted word text.
///
/// Only this module's composers make one. [`std::fmt::Display`] writes the
/// words with one space between them, as CHAT separates words, for a caller
/// that holds text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpokenNumber(NonEmptyVec<WordText>);

/// Chatter has no decided spoken reading for this input: the token is not a
/// number it reads, the language has no number table, the value is outside
/// the range a composer reads, or the reading would not be word text (a
/// compound such as `17-year-old.` whose rest is not word text). The caller
/// keeps its own token; nothing is partially rewritten.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("no decided spoken reading of this number in this language")]
pub struct NoSpokenReading;

impl SpokenNumber {
    /// The words, in the order they are spoken.
    #[must_use]
    pub fn words(&self) -> &[WordText] {
        self.0.as_slice()
    }

    /// Give up the reading and keep its words.
    #[must_use]
    pub fn into_words(self) -> NonEmptyVec<WordText> {
        self.0
    }

    /// One fixed word (`and`, `ciento`, `dollars`, `first`), admitted when
    /// the program is compiled (`word_text!`), so it has no refusal.
    pub(super) fn word(word: WordTextLiteral) -> Self {
        Self(NonEmptyVec::new(WordText::from(word), []))
    }

    /// One word a composer built at run time (a Dutch ordinal such as
    /// `honderdeerste`, a Chinese numeral), admitted as word text. `None`
    /// when the text is not word text.
    pub(super) fn one_word(text: &str) -> Option<Self> {
        WordText::new(text)
            .ok()
            .map(|word| Self(NonEmptyVec::new(word, [])))
    }

    /// A phrase read from a lexical table (`one thousand`, `veintiuno`),
    /// admitted word by word: CHAT words are separated by spaces, so this is
    /// where table data becomes words. `None` when the phrase holds no word
    /// or a piece that is not word text; the tables are checked whole by a
    /// test, so that refuses no table entry.
    pub(super) fn from_phrase(phrase: &str) -> Option<Self> {
        let mut words = phrase
            .split(' ')
            .filter(|piece| !piece.is_empty())
            .map(WordText::new);
        let first = words.next()?.ok()?;
        NonEmptyVec::try_new(first, words).ok().map(Self)
    }

    /// This reading followed by `next`: `twenty` then `five`.
    #[must_use]
    pub(super) fn then(mut self, next: Self) -> Self {
        for word in next.0.into_vec() {
            self.0.push(word);
        }
        self
    }

    /// The reading with its last word respelled by `respell` and admitted
    /// again: `hundred` to `hundredth`, `fifty` to `fifties`, `seventeen` to
    /// `seventeen-year-old`. `None` when the new spelling is not word text.
    pub(super) fn respell_last(mut self, respell: impl FnOnce(&str) -> String) -> Option<Self> {
        let respelled = WordText::new(respell(self.0.last().as_ref())).ok()?;
        *self.0.last_mut() = respelled;
        Some(self)
    }
}

impl std::fmt::Display for SpokenNumber {
    /// The words with one space between them.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0.first())?;
        for word in self.0.rest() {
            f.write_str(" ")?;
            f.write_str(word)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards: Every phrase of every number table is admitted as words, so a table lookup is never
    ///   refused for its data and the typed readings keep every spelling the tables give.
    /// Kind: measurement
    /// Not a type: The tables are data compiled into the crate, not values a constructor builds; a
    ///   phrase holding a character word text refuses would be found only when read.
    /// State: none
    /// Concurrency: none
    #[test]
    fn every_table_phrase_is_admitted_as_words() {
        for (language, table) in super::super::num2text::NUM2LANG.iter() {
            for (number, phrase) in table {
                let spoken = SpokenNumber::from_phrase(phrase);
                assert!(spoken.is_some(), "{language} {number}: {phrase:?}");
            }
        }
    }
}
