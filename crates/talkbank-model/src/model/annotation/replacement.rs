//! Replacement annotations for CHAT transcripts.
//!
//! Replacements indicate what should have been said instead of what was actually uttered.
//! They are marked with the `[: word]` syntax in CHAT format.
//!
//! # Format
//!
//! ```text
//! actual_word [: intended_word]
//! ```
//!
//! # Use Cases
//!
//! - **Mispronunciations**: `doggie [: dog]` - Child says "doggie" but means "dog"
//! - **Phonological errors**: `wed [: red]` - Substitution of /w/ for /r/
//! - **Semantic errors**: `cat [: dog]` - Wrong word chosen
//! - **Grammatical errors**: `goed [: went]` - Incorrect past tense
//!
//! # CHAT Manual Reference
//!
//! - [Replacement Scope](https://talkbank.org/0info/manuals/CHAT.html#Replacement_Scope)
//! - [Error Coding](https://talkbank.org/0info/manuals/CHAT.html#Error_Coding)
//!
//! # Examples
//!
//! ```text
//! *CHI: I want the doggie [: dog] .
//! *CHI: he goed [: went] home .
//! *CHI: the wed [: red] ball .
//! ```

use super::{ContentAnnotation, Word, WriteChat};
use crate::NonEmptyVec;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::ops::Deref;
use talkbank_derive::{SemanticEq, SpanShift};

/// Ordered list of words in a replacement annotation (`[: word1 word2]`).
///
/// Wraps a [`NonEmptyVec`] of words, so at least one is present by
/// construction, and reads as a slice through `Deref`.
///
/// Reference:
/// - <https://talkbank.org/0info/manuals/CHAT.html#Replacement_Scope>
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema, SemanticEq, SpanShift)]
#[serde(transparent)]
#[schemars(transparent)]
pub struct ReplacementWords(NonEmptyVec<Word>);

/// Replacement syntax requires at least one intended word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a replacement must contain at least one word")]
pub struct EmptyReplacementWords;

impl ReplacementWords {
    /// Wraps replacement tokens in transcript order.
    ///
    /// Empty collections are rejected at admission, including JSON decoding.
    pub fn new(words: Vec<Word>) -> Result<Self, EmptyReplacementWords> {
        NonEmptyVec::try_from(words)
            .map(Self)
            .map_err(|_empty| EmptyReplacementWords)
    }

    /// Admit a known first word without a fallible collection check.
    pub fn from_word(word: Word) -> Self {
        Self(NonEmptyVec::new(word, []))
    }

    /// Borrow the words without permitting collection resizing.
    #[must_use]
    pub fn as_slice(&self) -> &[Word] {
        self.0.as_slice()
    }

    /// The first intended word, present by construction.
    #[must_use]
    pub fn first(&self) -> &Word {
        self.0.first()
    }

    /// The intended words after the first, possibly none.
    #[must_use]
    pub fn rest(&self) -> &[Word] {
        self.0.rest()
    }

    /// Edit individual words without emptying the collection.
    pub fn as_mut_slice(&mut self) -> &mut [Word] {
        self.0.as_mut_slice()
    }

    /// Consume the proof before resizing or filtering; rebuilding rechecks it.
    #[must_use]
    pub fn into_vec(self) -> Vec<Word> {
        self.0.into_vec()
    }

    /// Append an intended word while retaining nonempty admission.
    pub fn push(&mut self, word: Word) {
        self.0.push(word);
    }
}

impl Deref for ReplacementWords {
    type Target = [Word];

    /// Exposes the underlying words for read-only collection operations.
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl TryFrom<Vec<Word>> for ReplacementWords {
    type Error = EmptyReplacementWords;

    /// Admit a raw collection without bypassing the nonempty constraint.
    fn try_from(words: Vec<Word>) -> Result<Self, Self::Error> {
        Self::new(words)
    }
}

impl<'de> Deserialize<'de> for ReplacementWords {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::new(Vec::<Word>::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

impl<'a> IntoIterator for &'a ReplacementWords {
    type Item = &'a Word;
    type IntoIter = std::slice::Iter<'a, Word>;

    /// Iterates over borrowed replacement words.
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<'a> IntoIterator for &'a mut ReplacementWords {
    type Item = &'a mut Word;
    type IntoIter = std::slice::IterMut<'a, Word>;

    /// Iterates over mutable replacement words.
    fn into_iter(self) -> Self::IntoIter {
        self.0.as_mut_slice().iter_mut()
    }
}

impl IntoIterator for ReplacementWords {
    type Item = Word;
    type IntoIter = std::vec::IntoIter<Word>;

    /// Consumes the wrapper and yields owned replacement words.
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl crate::validation::Validate for ReplacementWords {
    /// Enforces lexical constraints; collection nonemptiness is proved at admission.
    fn validate(
        &self,
        context: &crate::validation::ValidationContext,
        errors: &impl crate::ErrorSink,
    ) {
        for replacement_word in &self.0 {
            // The word's own validation measures its spoken material once
            // and reports a word with none (E209); nothing here asks again.
            replacement_word.validate(context, errors);

            if let Some(error) = replacement_omission_diagnostic(
                replacement_word.category(),
                replacement_word.location,
            ) {
                errors.report(error);
            }

            if replacement_word.untranscribed().is_some() {
                errors.report(
                    crate::ParseError::at_location(
                        crate::ErrorCode::ReplacementContainsUntranscribed,
                        replacement_word.location,
                        "Replacement word cannot be untranscribed (xxx, yyy, www)",
                    )
                    .with_suggestion(
                        "Replacement words must be intelligible words, not untranscribed markers",
                    ),
                );
            }
        }
    }
}

/// Diagnose an actual omission prefix in a replacement, even when its word
/// body is incomplete and cannot be represented by a model `Word`.
///
/// Location chooses the diagnostic position, never whether the rule applies.
#[must_use]
pub fn replacement_omission_diagnostic(
    category: Option<&crate::model::WordCategory>,
    location: crate::Location,
) -> Option<crate::ParseError> {
    match category {
        Some(crate::model::WordCategory::Omission) => Some(
            crate::ParseError::at_location(
                crate::ErrorCode::ReplacementContainsOmission,
                location,
                "Replacement word cannot be an omission (0-prefix)",
            )
            .with_suggestion("Remove the 0 prefix from replacement words"),
        ),
        None
        | Some(
            crate::model::WordCategory::Nonword
            | crate::model::WordCategory::CAOmission
            | crate::model::WordCategory::PhonologicalFragment
            | crate::model::WordCategory::Filler,
        ) => None,
    }
}

/// Scoped annotations attached to a replaced word (e.g., `[*]`, `[= text]`).
///
/// Wraps a `Vec<ContentAnnotation>` and provides collection-like access via `Deref`.
///
/// # Reference
///
/// - [Replacement scope](https://talkbank.org/0info/manuals/CHAT.html#Replacement_Scope)
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift, Default,
)]
#[serde(transparent)]
#[schemars(transparent)]
pub struct ReplacedWordAnnotations(Vec<ContentAnnotation>);

crate::collection_newtype_ops!(ReplacedWordAnnotations, ContentAnnotation);

impl ReplacedWordAnnotations {
    /// Wraps scoped annotations attached to a replaced word.
    #[must_use]
    pub const fn new(annotations: Vec<ContentAnnotation>) -> Self {
        Self(annotations)
    }

    /// Returns `true` when no scoped annotations are present.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Deref for ReplacedWordAnnotations {
    type Target = Vec<ContentAnnotation>;

    /// Exposes annotations as a read-only slice-like vector.
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl From<Vec<ContentAnnotation>> for ReplacedWordAnnotations {
    /// Wraps raw annotation vectors into the semantic newtype.
    fn from(annotations: Vec<ContentAnnotation>) -> Self {
        Self(annotations)
    }
}

impl<'a> IntoIterator for &'a ReplacedWordAnnotations {
    type Item = &'a ContentAnnotation;
    type IntoIter = std::slice::Iter<'a, ContentAnnotation>;

    /// Iterates over borrowed scoped annotations.
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<'a> IntoIterator for &'a mut ReplacedWordAnnotations {
    type Item = &'a mut ContentAnnotation;
    type IntoIter = std::slice::IterMut<'a, ContentAnnotation>;

    /// Iterates over mutable scoped annotations.
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter_mut()
    }
}

impl IntoIterator for ReplacedWordAnnotations {
    type Item = ContentAnnotation;
    type IntoIter = std::vec::IntoIter<ContentAnnotation>;

    /// Consumes the wrapper and yields owned annotations.
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

// `impl Validate for ReplacedWordAnnotations` stood here and is DELETED.
//
// It was the second of three emitters of E207. On 2026-08-27 the unknown
// annotation check moved out of `Annotated<T>`'s `Validate` impl and onto a
// traversal over the tier, because a trait bound was standing in for a policy.
// That traversal reaches a replaced word through `WordRef::Replaced`, so this
// impl became a duplicate, and the two carried DIFFERENT spans (this one used
// `context.field_span`, the traversal uses `replaced.span`), so nothing
// downstream collapsed them: `dog [: cat] [@ xyz] .` reported E207 TWICE under
// `--parser re2c` where v0.15.0 reported one diagnostic.
//
// Deleting it also removed three fabricated values this file was carrying: a
// `None => Span::DUMMY`, an `unwrap_or_default()` for the error text, and an
// `unwrap_or("annotation")` for the label. A sentinel span equal to a real
// position at offset 0 is the exact shape the workspace bans, and it existed
// only because this emitter had no span of its own to report.

/// Replacement specification indicating the intended word(s).
///
/// A replacement shows what should have been said instead of what was actually uttered.
/// In CHAT format, this is written as `[: intended_word]` after the actual word.
///
/// # Structure
///
/// - Can contain one or more words (though single word is most common)
/// - Must be non-empty (validated during parsing)
/// - Words in replacement follow normal word structure (can have form types, etc.)
///
/// # Common Usage
///
/// Replacements are typically used for:
/// - **Phonological errors**: Sound substitutions or mispronunciations
/// - **Morphological errors**: Incorrect inflections (e.g., "goed" → "went")
/// - **Lexical errors**: Wrong word selection
/// - **Target forms**: What the child was attempting to say
///
/// # CHAT Manual Reference
///
/// - [Replacement Scope](https://talkbank.org/0info/manuals/CHAT.html#Replacement_Scope)
///
/// # Examples
///
/// ```
/// use talkbank_model::Location;
/// use talkbank_model::model::{Replacement, Word};
///
/// // Single word replacement
/// let replacement = Replacement::from_word(
///     Word::new(Location::Unlocated, talkbank_model::WordText::from(talkbank_model::word_text!("dog")))
/// );
///
/// // Multi-word replacement
/// let replacement = Replacement::new(talkbank_model::model::annotation::ReplacementWords::new(vec![
///     Word::new(Location::Unlocated, talkbank_model::WordText::from(talkbank_model::word_text!("went"))),
///     Word::new(Location::Unlocated, talkbank_model::WordText::from(talkbank_model::word_text!("home"))),
/// ]).expect("nonempty words"));
/// ```
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift)]
pub struct Replacement {
    /// The intended word(s).
    ///
    /// What should have been said instead of the actual utterance.
    /// Nonempty by construction and JSON admission.
    pub words: ReplacementWords,
}

impl Replacement {
    /// Builds replacement payload from one or more intended words.
    ///
    /// The argument already proves collection nonemptiness.
    #[must_use]
    pub const fn new(words: ReplacementWords) -> Self {
        Self { words }
    }

    /// Convenience constructor for the common single-target form `[: word]`.
    pub fn from_word(word: Word) -> Self {
        Self {
            words: ReplacementWords::from_word(word),
        }
    }

    /// Serializes this replacement as CHAT `[: ... ]` syntax.
    pub fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_str("[: ")?;
        for (i, word) in self.words.iter().enumerate() {
            if i > 0 {
                w.write_char(' ')?;
            }
            word.write_chat(w)?;
        }
        w.write_char(']')
    }
}

impl crate::validation::Validate for Replacement {
    /// Validates each replacement word and enforces non-empty replacement content.
    fn validate(
        &self,
        context: &crate::validation::ValidationContext,
        errors: &impl crate::ErrorSink,
    ) {
        self.words.validate(context, errors);
    }
}

/// A spoken word paired with CHAT replacement metadata.
///
/// `ReplacedWord` models the local structure:
/// `spoken [: intended] [scoped-annotations...]`.
///
/// # Format in CHAT
///
/// ```text
/// actual_word [: replacement] [* error_code] [= explanation]
/// ```
///
/// # Structure
///
/// - **word**: What was actually said
/// - **replacement**: What should have been said (one or more words)
/// - **`scoped_annotations`**: Optional error codes, explanations, etc.
///
/// # CHAT Manual Reference
///
/// - [Replacement Scope](https://talkbank.org/0info/manuals/CHAT.html#Replacement_Scope)
/// - [Error Coding with Replacements](https://talkbank.org/0info/manuals/CHAT.html#Error_Coding)
///
/// # Examples
///
/// ```
/// use talkbank_model::Location;
/// use talkbank_model::model::{ReplacedWord, Replacement, ContentAnnotation, ScopedError, ScopedText, Word};
///
/// // Simple replacement
/// let replaced = ReplacedWord::new(
///     Location::Unlocated,
///     Word::new(Location::Unlocated, talkbank_model::WordText::from(talkbank_model::word_text!("doggie"))),
///     Replacement::from_word(Word::new(Location::Unlocated, talkbank_model::WordText::from(talkbank_model::word_text!("dog"))))
/// );
///
/// // With error annotation
/// let replaced = ReplacedWord::new(
///     Location::Unlocated,
///     Word::new(Location::Unlocated, talkbank_model::WordText::from(talkbank_model::word_text!("goed"))),
///     Replacement::from_word(Word::new(Location::Unlocated, talkbank_model::WordText::from(talkbank_model::word_text!("went"))))
/// ).with_scoped_annotations(vec![
///     ContentAnnotation::Error(ScopedError::new(Some(ScopedText::new("grammar")?)))
/// ]);
/// # Ok::<(), talkbank_model::model::ScopedTextRefusal>(())
/// ```
///
/// **CHAT format:**
/// ```text
/// *CHI: I doggie [: dog] .
/// *CHI: he goed [: went] [* grammar] home .
/// ```
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift)]
pub struct ReplacedWord {
    /// The word that was actually said.
    ///
    /// This is what appears in the transcript as spoken.
    pub word: Word,

    /// The intended or correct word(s).
    ///
    /// What should have been said instead of the actual word.
    pub replacement: Replacement,

    /// Optional scoped annotations attached after the replacement block.
    ///
    /// Common annotations include:
    /// - `[*]` or `[* code]` - Error type markers
    /// - `[= text]` - Explanations
    /// - Other scoped annotations as needed
    #[serde(skip_serializing_if = "ReplacedWordAnnotations::is_empty", default)]
    pub scoped_annotations: ReplacedWordAnnotations,

    /// Source span for diagnostics (not serialized to JSON).
    #[serde(skip, default = "crate::Location::unlocated")]
    #[schemars(skip)]
    pub location: crate::Location,
}

impl ReplacedWord {
    /// Creates a replaced word with no scoped annotations.
    pub fn new(location: impl Into<crate::Location>, word: Word, replacement: Replacement) -> Self {
        Self {
            word,
            replacement,
            scoped_annotations: ReplacedWordAnnotations::new(Vec::new()),
            location: location.into(),
        }
    }

    /// Replaces scoped annotations attached to this replaced word.
    #[must_use]
    pub fn with_scoped_annotations(mut self, scoped: Vec<ContentAnnotation>) -> Self {
        self.scoped_annotations = scoped.into();
        self
    }

    /// Serializes `word [: replacement]` and trailing scoped annotations.
    pub fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        self.word.write_chat(w)?;
        w.write_char(' ')?;
        self.replacement.write_chat(w)?;
        for ann in &self.scoped_annotations {
            w.write_char(' ')?;
            ann.write_chat(w)?;
        }
        Ok(())
    }
}

impl crate::validation::Validate for ReplacedWord {
    /// Validates replacement legality for word category and validates nested fields.
    fn validate(
        &self,
        context: &crate::validation::ValidationContext,
        errors: &impl crate::ErrorSink,
    ) {
        self.word.validate(context, errors);

        // E387: Check if replacement is used with phonological fragment
        if self.word.category() == Some(&crate::model::WordCategory::PhonologicalFragment) {
            errors.report(
                crate::ParseError::at_location(
                    crate::ErrorCode::ReplacementOnFragment,
                    self.word.location,
                    "Replacement [: text] is not allowed for fragments",
                )
                .with_suggestion(
                    "Remove the [: replacement] annotation from fragment words (those starting with &+)",
                ),
            );
        }

        // E388: Check if replacement is used with nonword
        if self.word.category() == Some(&crate::model::WordCategory::Nonword) {
            errors.report(
                crate::ParseError::at_location(
                    crate::ErrorCode::ReplacementOnNonword,
                    self.word.location,
                    "Replacement [: text] is not allowed for nonwords",
                )
                .with_suggestion(
                    "Remove the [: replacement] annotation from nonword markers (those starting with &~)",
                ),
            );
        }

        // E389: Check if replacement is used with filler
        if self.word.category() == Some(&crate::model::WordCategory::Filler) {
            errors.report(
                crate::ParseError::at_location(
                    crate::ErrorCode::ReplacementOnFiller,
                    self.word.location,
                    "Replacement [: text] is not allowed for fillers",
                )
                .with_suggestion(
                    "Remove the [: replacement] annotation from filler markers (those starting with &-)",
                ),
            );
        }

        let replacement_context = context
            .clone()
            .with_field_location(self.word.location)
            .with_field_text(self.word.cleaned_text().to_string())
            .with_field_label("replacement");
        self.replacement.validate(&replacement_context, errors);
    }
}

impl std::fmt::Display for ReplacedWord {
    /// Renders the replacement using CHAT serialization format.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.write_chat(f)
    }
}

#[cfg(test)]
mod tests {
    use super::replacement_omission_diagnostic;
    use crate::model::WordCategory;
    use crate::{DiagnosticLocation, ErrorCode, Location};

    /// Guards: Only lexical omission category violates replacement policy even when unlocated.
    /// Kind: policy
    /// Not a type: Replacement omission diagnostics consume a typed category independent of
    ///   optional source location. Five other optional categories must remain exempt while Omission
    ///   yields its exact diagnostic code.
    /// State: none
    /// Concurrency: none
    #[test]
    fn replacement_omission_policy_depends_on_category_not_location()
    -> Result<(), Box<dyn std::error::Error>> {
        let error =
            replacement_omission_diagnostic(Some(&WordCategory::Omission), Location::Unlocated)
                .ok_or("an unlocated omission still violates the replacement rule")?;
        assert_eq!(error.code, ErrorCode::ReplacementContainsOmission);
        assert_eq!(error.location, DiagnosticLocation::Unlocated);
        for category in [
            None,
            Some(WordCategory::CAOmission),
            Some(WordCategory::Nonword),
            Some(WordCategory::Filler),
            Some(WordCategory::PhonologicalFragment),
        ] {
            assert!(
                replacement_omission_diagnostic(category.as_ref(), Location::Unlocated).is_none()
            );
        }
        Ok(())
    }
}
