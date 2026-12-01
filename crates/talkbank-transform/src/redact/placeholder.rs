//! Deterministic alphabetic placeholders, without numeric CHAT word content
//! or a fixed-width counter that can wrap during document traversal.

use talkbank_model::model::{AsciiLowercase, AsciiLowercaseText, NonEmptyString};

/// One digit of the alphabetic ordinal: the model's ASCII lowercase letter, so
/// only these letters can enter a suffix and the spelled token needs no check.
type Letter = AsciiLowercase;

enum LetterStep {
    Next(Letter),
    Carry,
}

/// The letter after `letter`, or a carry past `z`.
fn successor(letter: Letter) -> LetterStep {
    use AsciiLowercase::*;
    LetterStep::Next(match letter {
        A => B,
        B => C,
        C => D,
        D => E,
        E => F,
        F => G,
        G => H,
        H => I,
        I => J,
        J => K,
        K => L,
        L => M,
        M => N,
        N => O,
        O => P,
        P => Q,
        Q => R,
        R => S,
        S => T,
        T => U,
        U => V,
        V => W,
        W => X,
        X => Y,
        Y => Z,
        Z => return LetterStep::Carry,
    })
}

/// A nonempty alphabetic ordinal: `a` through `z`, then `aa`, `ab`, ….
///
/// Construction starts at [`Self::first`]; [`Self::successor`] consumes an
/// ordinal and advances it without a numeric limit or an invalid zero index.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct PlaceholderIndex {
    // Least significant first. A separate first letter makes emptiness
    // unrepresentable, including before the first traversal item.
    first: Letter,
    rest: Vec<Letter>,
}

impl PlaceholderIndex {
    /// The first ordinal, `a`.
    pub fn first() -> Self {
        Self {
            first: Letter::A,
            rest: Vec::new(),
        }
    }

    /// Consume this ordinal and produce the following one.
    pub fn successor(mut self) -> Self {
        self.advance();
        self
    }

    fn advance(&mut self) {
        for letter in std::iter::once(&mut self.first).chain(&mut self.rest) {
            match successor(*letter) {
                LetterStep::Next(next) => {
                    *letter = next;
                    return;
                }
                LetterStep::Carry => *letter = Letter::A,
            }
        }
        self.rest.push(Letter::A);
    }

    /// The ordinal's letters, most significant first.
    fn letters(&self) -> impl Iterator<Item = Letter> + '_ {
        self.rest
            .iter()
            .rev()
            .chain(std::iter::once(&self.first))
            .copied()
    }

    #[cfg(test)]
    fn suffix(&self) -> String {
        self.letters().map(AsciiLowercase::as_char).collect()
    }
}

/// A placeholder prefix spelled in letters: its first letter, then the rest,
/// so the spelling is nonempty without a check.
type Prefix<const REST: usize> = (Letter, [Letter; REST]);
/// `word`.
const WORD_PREFIX: Prefix<3> = (Letter::W, [Letter::O, Letter::R, Letter::D]);
/// `lemma`.
const LEMMA_PREFIX: Prefix<4> = (Letter::L, [Letter::E, Letter::M, Letter::M, Letter::A]);

/// Alphabetic text used in serialized CHAT output: a fixed prefix and an
/// alphabetic ordinal, spelled only in ASCII lowercase letters, so digits and
/// empty text cannot be emitted and every CHAT field the model converts it
/// into admits it with no refusal. The word prefix cannot produce `xxx`,
/// `yyy` or `www`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlaceholderToken(AsciiLowercaseText);

impl PlaceholderToken {
    /// Spell `prefix` then the ordinal of `index`.
    fn spell<const REST: usize>((first, rest): Prefix<REST>, index: &PlaceholderIndex) -> Self {
        Self(AsciiLowercaseText::from_letters(
            first,
            rest.into_iter().chain(index.letters()),
        ))
    }

    /// Builds a word placeholder (`worda`, `wordb`, …).
    pub fn word(index: PlaceholderIndex) -> Self {
        Self::spell(WORD_PREFIX, &index)
    }

    /// Builds a MOR lemma placeholder (`lemmaa`, `lemmab`, …).
    ///
    /// Word and lemma replacements share one sequence in document order;
    /// lemma suffixes need not match corresponding main-tier word suffixes.
    pub fn lemma(index: PlaceholderIndex) -> Self {
        Self::spell(LEMMA_PREFIX, &index)
    }

    /// Borrows the placeholder text.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// The placeholder as proven nonempty text.
    pub fn text(&self) -> &NonEmptyString {
        self.0.as_non_empty()
    }

    /// The placeholder as letters, which every lexical CHAT field admits.
    pub fn letters(&self) -> &AsciiLowercaseText {
        &self.0
    }

    /// The placeholder as letters, consumed.
    pub fn into_letters(self) -> AsciiLowercaseText {
        self.0
    }
}

impl AsRef<str> for PlaceholderToken {
    fn as_ref(&self) -> &str {
        self.0.as_ref()
    }
}

/// Per-document sequence. There is always an admitted next ordinal.
#[derive(Debug)]
pub struct PlaceholderState {
    next: PlaceholderIndex,
}

impl PlaceholderState {
    /// Creates a fresh sequence starting at `a`.
    pub fn new() -> Self {
        Self {
            next: PlaceholderIndex::first(),
        }
    }

    /// Returns the next ordinal and advances the document's sequence.
    pub fn next(&mut self) -> PlaceholderIndex {
        let current = self.next.clone();
        self.next.advance();
        current
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards: Alphabetic placeholder carries stay distinct through the first three-digit suffix.
    /// Kind: boundary
    /// Not a type: PlaceholderIndex owns a nonempty ordinal digit representation and
    ///   PlaceholderToken constructs only nonempty word or lemma spellings. Successor and
    ///   formatting are the remaining algorithmic policy. The first 703 emitted suffixes must be
    ///   unique and match explicit a z aa az ba zz and aaa carry landmarks.
    /// State: none
    /// Concurrency: none
    #[test]
    fn alphabetic_carries_keep_distinct_ordinals() {
        let mut state = PlaceholderState::new();
        let mut index = PlaceholderIndex::first();
        let mut seen = std::collections::HashSet::new();
        for ordinal in 1..=703 {
            assert_eq!(state.next(), index);
            let suffix = index.suffix();
            assert!(seen.insert(suffix.clone()));
            match ordinal {
                1 => assert_eq!(suffix, "a"),
                26 => assert_eq!(suffix, "z"),
                27 => assert_eq!(suffix, "aa"),
                52 => assert_eq!(suffix, "az"),
                53 => assert_eq!(suffix, "ba"),
                702 => assert_eq!(suffix, "zz"),
                703 => assert_eq!(suffix, "aaa"),
                _ => {}
            }
            index = index.successor();
        }
    }

    /// Guards: Word and lemma placeholders never spell an untranscribed marker and stay distinct.
    /// Kind: boundary
    /// Not a type: PlaceholderToken is spelled only from ASCII lowercase letters, so the
    ///   character class is the type's. Which spellings the prefix and ordinal produce is the
    ///   remaining policy: the first 703 must avoid xxx yyy www and keep different word and
    ///   lemma prefixes.
    /// State: none
    /// Concurrency: none
    #[test]
    fn word_and_lemma_prefixes_do_not_emit_untranscribed_markers() {
        let mut index = PlaceholderIndex::first();
        // Includes suffix ww, which would form the special token www with
        // the former one-letter prefix. These are output policy boundaries.
        for _ in 0..703 {
            let word = PlaceholderToken::word(index.clone());
            let lemma = PlaceholderToken::lemma(index.clone());
            for token in [&word, &lemma] {
                assert!(!["xxx", "yyy", "www"].contains(&token.as_str()));
            }
            assert_ne!(word, lemma);
            index = index.successor();
        }
    }
}
