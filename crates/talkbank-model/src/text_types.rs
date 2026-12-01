//! Distinct raw and cleaned text projections for CHAT pipelines.
//!
//! `ChatCleanedText` and `ChatRawText` distinguish two text projections. Their
//! named constructors project a typed CHAT-AST [`Word`] or [`Separator`].
//! Deserialization also accepts wire strings, so these types do not certify
//! source provenance or validation.
//!
//! # Why distinct projection types
//!
//! Cleaned text is, by definition, a computed view of a CHAT model, see
//! [`Word::cleaned_text`] for the canonical projection (concatenated
//! `WordContent::Text` graphemes plus the restored text of each
//! `WordContent::Shortening` body, and `_` for each linkage join; all
//! prosodic/analytical markers excluded). "Cleaned" is meaningful
//! only relative to a structured source state. Named construction therefore
//! projects model values, while imported strings carry no proof of that origin.
//! Provider transport substitutions belong in a separate downstream request
//! type; they must never be manufactured as cleaned source text.
//!
//! Per-consumer projections downstream of `ChatCleanedText` (lowercasing for
//! frequency keys, apostrophe stripping for `wdlen`, etc.) are downstream
//! transforms, not different flavors of cleaned text. See
//! `<workspace>/docs/cleaned-text-consumer-policies.md` for the per-consumer
//! audit.
//!
//! See also `<workspace>/.claude/plans/migration-item-1-nutype-foundation-from-talkbank-model.md`
//! for the migration plan and `<workspace>/docs/architecture-review-2026-05-01.md`
//! Debt 11 for the architectural debt this change addresses.

use serde::{Deserialize, Serialize};
use std::fmt;

use crate::alignment::helpers::TierWord;
use crate::model::WriteChat;
use crate::model::content::Separator;
use crate::model::content::Word;

/// Generates the six `PartialEq` impls that let a projection
/// string newtype be compared against `str`, `&str`, and `String` (in
/// either argument position). Comparison is read-only and does not
/// construct a value; this is ergonomics for tests and diagnostic
/// code without constructing another projection.
///
/// Used by [`ChatRawText`] and [`ChatCleanedText`].
macro_rules! impl_string_comparison_helpers {
    ($t:ty) => {
        impl PartialEq<str> for $t {
            fn eq(&self, other: &str) -> bool {
                self.as_str() == other
            }
        }
        impl PartialEq<&str> for $t {
            fn eq(&self, other: &&str) -> bool {
                self.as_str() == *other
            }
        }
        impl PartialEq<String> for $t {
            fn eq(&self, other: &String) -> bool {
                self.as_str() == other.as_str()
            }
        }
        impl PartialEq<$t> for str {
            fn eq(&self, other: &$t) -> bool {
                self == other.as_str()
            }
        }
        impl PartialEq<$t> for &str {
            fn eq(&self, other: &$t) -> bool {
                *self == other.as_str()
            }
        }
        impl PartialEq<$t> for String {
            fn eq(&self, other: &$t) -> bool {
                self.as_str() == other.as_str()
            }
        }
    };
}

/// Current CHAT token spelling derived from a typed model.
///
/// This rendering includes the token's authored markers and punctuation.
/// Original source bytes and coordinates belong to the parse's source owner.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
#[repr(transparent)]
pub struct ChatRawText(String);

impl ChatRawText {
    /// Raw token text from a parsed [`Word`]. Mirrors [`Word::raw_text`].
    pub fn from_word_raw(word: &Word) -> Self {
        Self(word.raw_text())
    }

    /// Raw text projection of a parsed [`Separator`]. Separators have no
    /// raw/cleaned distinction, both projections render to the same CHAT
    /// surface form via [`WriteChat::to_chat_string`].
    #[must_use]
    pub fn from_separator(sep: &Separator) -> Self {
        Self(sep.to_chat_string())
    }

    /// Borrows the wrapped raw text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ChatRawText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl AsRef<str> for ChatRawText {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

// Read-only comparison helpers (see the macro definition below for
// rationale). Comparison does not construct a value; these are ergonomics
// for tests and log/diagnostic code.
impl_string_comparison_helpers!(ChatRawText);

/// Lexical content extracted from CHAT after markup stripping, projected from a
/// parsed CHAT AST node.
///
/// Cleaned text is the projection defined by [`Word::cleaned_text`]:
/// concatenated `WordContent::Text` (base graphemes), the text of each
/// `WordContent::Shortening` body (elided material restored, e.g. `som(e)` →
/// `some`) and `_` for each linkage join. All prosodic/analytical markers are
/// excluded.
///
/// Named constructors project a typed AST source. Deserialization does not
/// certify source provenance; see module-level docs.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
#[repr(transparent)]
pub struct ChatCleanedText(smol_str::SmolStr);

impl ChatCleanedText {
    /// Own the cleaned projection, sharing any existing long spelling.
    pub fn from_word(word: &Word) -> Self {
        Self(word.shared_cleaned_text())
    }

    /// Cleaned-text projection of a parsed [`Separator`]. A separator's
    /// cleaned form is its CHAT surface; there are no markers to strip.
    #[must_use]
    pub fn from_separator(sep: &Separator) -> Self {
        Self(sep.to_chat_string().into())
    }

    /// Borrows the wrapped cleaned text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns an iterator over the characters of the cleaned text.
    pub fn chars(&self) -> std::str::Chars<'_> {
        self.0.chars()
    }

    /// Lowercases the cleaned text.
    #[must_use]
    pub fn to_lowercase(&self) -> String {
        self.0.to_lowercase()
    }
}

impl From<TierWord<'_>> for ChatCleanedText {
    fn from(word: TierWord<'_>) -> Self {
        // Admission retains this word as the producer of the selected text.
        Self::from_word(word.word())
    }
}

impl fmt::Display for ChatCleanedText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl AsRef<str> for ChatCleanedText {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl_string_comparison_helpers!(ChatCleanedText);
