//! Word-level language override markers for code-switching (`@s` forms).
//!
//! CHAT reference anchors:
//! - [Languages header](https://talkbank.org/0info/manuals/CHAT.html#Languages_Header)
//! - [Language switching](https://talkbank.org/0info/manuals/CHAT.html#Language_Switching)

use crate::model::{ChatWriter, LanguageCode, LanguageCodeError, MultipleLanguageCodes, WriteChat};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use talkbank_derive::{SemanticEq, SpanShift};

/// Word-level language override marker (`@s` forms).
///
/// Used to represent explicit per-word language choice when it differs from the
/// utterance-level/default language context.
///
/// # CHAT Format Examples
///
/// ```text
/// istenem@s:hu      Word in Hungarian (explicit code)
/// dog@s             Toggle to secondary language (shortcut)
/// gracias@s:spa     Word in Spanish
/// merci@s:fra       Word in French
/// hello@s:eng+fra   Word in multiple languages (code-mixed)
/// word@s:eng&spa    Ambiguous between English and Spanish
/// ```
///
/// # Forms
///
/// - **Shortcut** (`@s`) - Toggles between primary and secondary languages declared in headers
/// - **Explicit** (`@s:code`) - Specifies exact language using ISO 639-3 code
/// - **Multiple** (`@s:code+code+...`) - Word uses multiple languages mixed together
/// - **Ambiguous** (`@s:code&code&...`) - Word could be in any of the listed languages
///
/// # References
///
/// - [Languages header](https://talkbank.org/0info/manuals/CHAT.html#Languages_Header)
/// - [Language switching](https://talkbank.org/0info/manuals/CHAT.html#Language_Switching)
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
#[serde(tag = "type", content = "code", rename_all = "snake_case")]
pub enum WordLanguageMarker {
    /// Bare `@s` shortcut toggling between primary and secondary languages.
    Shortcut,
    /// Explicit language code (`@s:code`) using ISO 639-3.
    Explicit(LanguageCode),
    /// Multiple languages mixed together (`@s:eng+fra`).
    Multiple(MultipleLanguageCodes),
    /// Ambiguous between multiple languages (`@s:eng&spa`).
    Ambiguous(MultipleLanguageCodes),
}

impl WordLanguageMarker {
    /// Admit the explicit payload after `@s:` on either parser.
    ///
    /// Preserve the ampersand-first interpretation for malformed mixed
    /// separators. Registry and shape checks still belong to validation.
    ///
    /// # Errors
    ///
    /// An empty code segment cannot enter the marker.
    pub fn from_explicit_payload(payload: &str) -> Result<Self, LanguageCodeError> {
        if let Some((first, remainder)) = payload.split_once('&') {
            MultipleLanguageCodes::from_split(first, remainder, '&').map(Self::Ambiguous)
        } else if let Some((first, remainder)) = payload.split_once('+') {
            MultipleLanguageCodes::from_split(first, remainder, '+').map(Self::Multiple)
        } else {
            LanguageCode::new(payload).map(Self::Explicit)
        }
    }
}

/// THE ONE RENDERING of a word-level language marker: `@s`, `@s:code`,
/// `@s:code+code` or `@s:code&code`. A word's suffix
/// ([`super::WordSuffix`]) and every report of a marker write it through
/// here.
impl WriteChat for WordLanguageMarker {
    fn write_chat<W: ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_str("@s")?;
        match self {
            Self::Shortcut => Ok(()),
            Self::Explicit(code) => {
                w.write_char(':')?;
                code.write_chat(w)
            }
            Self::Multiple(codes) => write_codes(w, codes, '+'),
            Self::Ambiguous(codes) => write_codes(w, codes, '&'),
        }
    }
}

/// `:` and the codes of a several-language marker, joined by `separator`.
fn write_codes<W: ChatWriter>(
    w: &mut W,
    codes: &MultipleLanguageCodes,
    separator: char,
) -> Result<(), W::Error> {
    w.write_char(':')?;
    for (index, code) in codes.as_slice().iter().enumerate() {
        if index > 0 {
            w.write_char(separator)?;
        }
        code.write_chat(w)?;
    }
    Ok(())
}

/// Why a word cannot take a word-level language marker.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LanguageSlotRefusal {
    /// A phonetic form (`tʃɛ:@u`) has no language slot.
    #[error("a phonetic form takes no language marker")]
    Phonetic,
    /// A form marker (`@b`, `@c`, ...) fills the one suffix slot.
    #[error("a form marker fills the word's one suffix slot")]
    FormMarker,
}

#[cfg(test)]
mod tests {
    use super::WordLanguageMarker;

    /// Guards: An empty code segment in explicit suffix text refuses admission.
    /// Kind: boundary
    /// Not a type: The variant and admitted list rule out undersized markers after conversion.
    ///   The shared raw payload entry must still refuse delimiters with missing source segments.
    /// State: none
    /// Concurrency: none
    #[test]
    fn empty_explicit_language_segments_are_refused() {
        for payload in ["", "+eng", "eng+", "eng++fra", "&eng", "eng&", "eng&&fra"] {
            assert!(
                WordLanguageMarker::from_explicit_payload(payload).is_err(),
                "{payload}"
            );
        }
    }
}
