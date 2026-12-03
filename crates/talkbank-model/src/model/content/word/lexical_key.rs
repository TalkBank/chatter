//! One comparison key for a word, shared by a transcript's words and words
//! from outside CHAT (an ASR transcript's tokens).
//!
//! A merge that pairs a transcriber's words with a recognizer's words needs
//! one answer to "are these the same word?". Folding each side by hand drifts:
//! the transcript side read Chatter's cleaned text and its untranscribed
//! classification, while the recognizer side lowercased and checked its own
//! short list of lowercase `xxx`/`yyy`/`www`, so a recognizer's `XXX` was a
//! word on that side while a transcript's `XXX` was a marker. [`LexicalKey`]
//! is made by one rule from either side:
//!
//! - a word the transcriber did not commit to (`xxx`, `yyy`, `www`, in any
//!   case) has no key, and says which marker it is; a doubled-letter spelling
//!   (`xx`) is a misspelled marker in a transcript (E241) but still a word
//!   there, so it is a word from outside CHAT too. Both sides read this from
//!   one classification ([`MarkerSpelling`], matched exhaustively);
//! - otherwise the key is the word's cleaned spelling ([`Word::cleaned_text`]:
//!   category prefixes, form markers and prosodic marks left out, shortened
//!   sounds restored) under Unicode's canonical caseless match (The Unicode
//!   Standard, section 3.13: full case folding between canonical
//!   decompositions, stored composed), so `Straße` and `STRASSE` key alike
//!   and a letter written precomposed or decomposed keys alike in either
//!   case (`J` with a combining caron and `ǰ`);
//! - an outside token is first brought to CHAT's spelling of the apostrophe:
//!   the curly single quotes ([`LEFT_SINGLE_QUOTE`], [`RIGHT_SINGLE_QUOTE`])
//!   read as [`APOSTROPHE`]. CHAT words never contain them (E256), so this
//!   step belongs to the outside side only. Nothing else is removed:
//!   punctuation a recognizer glued to a word stays, and it does not match.
//!
//! The key is lexical identity only. It does not decide that two different
//! spellings are the same word (`gonna` and `going to`, `ice+cream` and
//! `ice cream`), and it does not decide whether a word was spoken: an omitted
//! word (`0is`) keys as `is`, and for a replaced word (`dog [: doggy]`) the
//! caller chooses which word to key. Locale-dependent casing (Turkish dotted
//! and dotless `i`) is not applied.

use std::fmt;

use icu_casemap::CaseMapper;
use icu_normalizer::{ComposingNormalizer, DecomposingNormalizer};
use smol_str::{SmolStr, StrExt};

use super::{MarkerSpelling, UntranscribedStatus, Word};
use crate::chars::{APOSTROPHE, LEFT_SINGLE_QUOTE, RIGHT_SINGLE_QUOTE};
use crate::model::NonEmptyStr;

/// A word's comparison key: two words are the same word exactly when their
/// keys are equal.
///
/// Made only by [`Word::lexical_key`] and [`LexicalKey::from_external_token`],
/// both from a nonempty spelling through the one folding rule, so a key from
/// a transcript and a key from a recognizer are comparable by construction,
/// and a key is never empty (no folding step empties a nonempty string).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct LexicalKey(SmolStr);

/// Why a transcript word has no comparison key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NoLexicalKey {
    /// The word is an untranscribed marker (`xxx`, `yyy`, `www`): it asserts
    /// a vocalization without naming it, so it matches no word.
    #[error("an untranscribed marker ({0:?}) has no comparison key")]
    Untranscribed(UntranscribedStatus),
    /// The word spells nothing to compare: a valid CA word whose material is
    /// all inside a repetition segment (`&-↫w-w-w↫`), which the cleaned
    /// spelling leaves out.
    #[error("a word that spells nothing has no comparison key")]
    SpellsNothing,
}

impl LexicalKey {
    /// The key for one token from outside CHAT, such as a recognizer's word.
    ///
    /// # Errors
    /// The [`UntranscribedStatus`] when the token is an untranscribed marker
    /// in any case (`xxx`, `XXX`), as a transcript word with that spelling
    /// would be.
    pub fn from_external_token(token: NonEmptyStr<'_>) -> Result<Self, UntranscribedStatus> {
        // The marker reading a transcript word gets (`CleanedSpelling::
        // lexical_reading`): canonical and miscased spellings are markers,
        // a shortened one is a word.
        match MarkerSpelling::of(token.as_str()) {
            MarkerSpelling::Canonical(status) | MarkerSpelling::Miscased(status) => Err(status),
            MarkerSpelling::Shortened(_) | MarkerSpelling::NotAMarker => {
                let apostrophes: String = token
                    .as_str()
                    .chars()
                    .map(|c| match c {
                        LEFT_SINGLE_QUOTE | RIGHT_SINGLE_QUOTE => APOSTROPHE,
                        other => other,
                    })
                    .collect();
                Ok(Self::fold(&apostrophes))
            }
        }
    }

    /// The key text: composed (normal form C), case-folded.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// The canonical caseless match `NFC(fold(NFD(x)))`, the one folding rule
    /// both constructors share, over a nonempty spelling.
    ///
    /// ASCII needs no table: its decompositions are itself and its full case
    /// fold is its ASCII lowercase, so an ASCII spelling (most words) folds
    /// with one pass and no Unicode data. The normalization tables are
    /// ICU4X's, the same Unicode version as its case folding.
    fn fold(spelling: &str) -> Self {
        if spelling.is_ascii() {
            // Lowercased straight into the key's storage: no interim String.
            return Self(spelling.to_ascii_lowercase_smolstr());
        }
        let decomposed = DecomposingNormalizer::new_nfd().normalize(spelling);
        let folded = CaseMapper::new().fold_string(&decomposed);
        Self(SmolStr::new(
            ComposingNormalizer::new_nfc().normalize(&folded),
        ))
    }
}

impl fmt::Display for LexicalKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Word {
    /// This word's comparison key: its cleaned spelling under the canonical
    /// caseless match (see [`LexicalKey`]).
    ///
    /// # Errors
    /// [`NoLexicalKey::Untranscribed`] for `xxx`, `yyy` and `www` in any
    /// case; [`NoLexicalKey::SpellsNothing`] for a word whose cleaned
    /// spelling is empty (`&-↫w-w-w↫`).
    pub fn lexical_key(&self) -> Result<LexicalKey, NoLexicalKey> {
        self.lexical_reading()
            .map(|reading| LexicalKey::fold(reading.as_str()))
    }
}
