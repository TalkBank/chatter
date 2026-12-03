//! The text a closed vocabulary does not know, proven to be neither blank
//! nor one of its known spellings.
//!
//! Every [`closed_vocabulary!`](crate::closed_vocabulary) enum keeps any text
//! it does not recognize as `Unsupported`, so the validator can name it. If
//! that variant held a plain string, a caller could build
//! `Unsupported(" ")` (blank, which is the empty header's job) or
//! `MediaType::Unsupported("audio")` (a known value wearing the unsupported
//! variant, which validation would then wrongly refuse). The payload is this
//! type instead, which only the vocabulary's own admission mints, after its
//! lookup has refused every known spelling, from text proven nonempty.

use crate::model::NonEmptyStr;
use smol_str::SmolStr;
use std::marker::PhantomData;

/// Text that vocabulary `V` does not know: nonblank, and none of `V`'s
/// known spellings.
///
/// The type parameter is the vocabulary, so one vocabulary's unsupported
/// value cannot be moved into another's. The only constructor is
/// crate-internal and called only by the admission that
/// [`closed_vocabulary!`](crate::closed_vocabulary) generates.
///
/// ```compile_fail
/// # use talkbank_model::model::{MediaType, UnsupportedSpelling};
/// let forged: UnsupportedSpelling<MediaType> = UnsupportedSpelling::unmatched_by_vocabulary(todo!());
/// ```
#[derive(talkbank_derive::SemanticEq, talkbank_derive::SpanShift)]
#[talkbank_derive::chat_model(infrastructure)]
pub struct UnsupportedSpelling<V> {
    text: SmolStr,
    /// The vocabulary is a marker: no meaning, no span.
    #[semantic_eq(skip)]
    #[span_shift(skip)]
    vocabulary: PhantomData<fn() -> V>,
}

impl<V> UnsupportedSpelling<V> {
    /// Keeps `text` as unsupported. Called only by a vocabulary's
    /// admission, in the arm its lookup reaches after refusing every known
    /// spelling; `text` is nonempty by its type.
    pub(crate) fn unmatched_by_vocabulary(text: impl ProvenNonEmpty) -> Self {
        Self {
            text: SmolStr::new(text.text()),
            vocabulary: PhantomData,
        }
    }

    /// The text as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.text.as_str()
    }
}

/// Text whose type proves it nonempty: what a vocabulary's admission reads.
///
/// Sealed in this crate and implemented only by types whose every
/// constructor refuses empty text ([`NonEmptyStr`] and
/// [`ParticipantWord`](crate::model::ParticipantWord)), so an unsupported
/// spelling is never empty without a bypass constructor on either.
pub(crate) trait ProvenNonEmpty {
    /// The text, nonempty.
    fn text(&self) -> &str;
}

impl ProvenNonEmpty for NonEmptyStr<'_> {
    fn text(&self) -> &str {
        self.as_str()
    }
}

impl ProvenNonEmpty for &crate::model::ParticipantWord {
    fn text(&self) -> &str {
        self.as_str()
    }
}

// The standard trait impls are written by hand so they hold for every
// vocabulary `V` without asking `V` to implement anything: `V` is only a
// marker. The model traits are derived, skipping the marker.

impl<V> Clone for UnsupportedSpelling<V> {
    fn clone(&self) -> Self {
        Self {
            text: self.text.clone(),
            vocabulary: PhantomData,
        }
    }
}

impl<V> std::fmt::Debug for UnsupportedSpelling<V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("UnsupportedSpelling")
            .field(&self.text.as_str())
            .finish()
    }
}

impl<V> PartialEq for UnsupportedSpelling<V> {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
    }
}

impl<V> Eq for UnsupportedSpelling<V> {}

impl<V> std::hash::Hash for UnsupportedSpelling<V> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.text.hash(state);
    }
}

impl<V> std::fmt::Display for UnsupportedSpelling<V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl<V> std::ops::Deref for UnsupportedSpelling<V> {
    type Target = str;

    fn deref(&self) -> &str {
        self.as_str()
    }
}

/// A vocabulary's known values: what [`NotInVocabulary`] names in its
/// message. Implemented by every known enum
/// [`closed_vocabulary!`](crate::closed_vocabulary) generates.
pub trait KnownVocabulary: Copy + 'static {
    /// What a value of the vocabulary is, for messages ("CHAT participant
    /// role").
    const NOUN: &'static str;
}

/// Text that is not a value of vocabulary `K`, refused by its `FromStr`.
///
/// Carries the text, and names the vocabulary by its type, so one
/// vocabulary's refusal cannot be taken for another's.
pub struct NotInVocabulary<K> {
    text: String,
    vocabulary: PhantomData<fn() -> K>,
}

impl<K> NotInVocabulary<K> {
    /// The refusal of `text`.
    pub(crate) fn new(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            vocabulary: PhantomData,
        }
    }

    /// The refused text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }
}

impl<K> Clone for NotInVocabulary<K> {
    fn clone(&self) -> Self {
        Self {
            text: self.text.clone(),
            vocabulary: PhantomData,
        }
    }
}

impl<K> PartialEq for NotInVocabulary<K> {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
    }
}

impl<K> Eq for NotInVocabulary<K> {}

impl<K: KnownVocabulary> std::fmt::Debug for NotInVocabulary<K> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NotInVocabulary")
            .field("vocabulary", &K::NOUN)
            .field("text", &self.text)
            .finish()
    }
}

impl<K: KnownVocabulary> std::fmt::Display for NotInVocabulary<K> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "'{}' is not a {}", self.text, K::NOUN)
    }
}

impl<K: KnownVocabulary> std::error::Error for NotInVocabulary<K> {}
