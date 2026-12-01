//! Admission for the filename inside one delimited inline-picture reference.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use smol_str::SmolStr;
use talkbank_derive::{SemanticEq, SpanShift};

/// A filename that cannot occupy the CHAT `inline_pic` filename field.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum InvalidPictureFilename {
    /// An inline picture must name a file.
    #[error("picture filename is empty")]
    Empty,
    /// The first character must be ASCII alphanumeric; subsequent characters
    /// may additionally be slash, hyphen, underscore, apostrophe or period.
    #[error("invalid picture filename character {character:?} at byte {byte_offset}")]
    InvalidCharacter {
        /// Refused Unicode scalar, including any field delimiter or line break.
        character: char,
        /// Byte offset in the supplied filename, not a document coordinate.
        byte_offset: usize,
    },
}

/// A filename admitted by the existing `inline_pic` grammar in both backends.
///
/// The first character is ASCII alphanumeric; the rest are ASCII alphanumeric
/// or `/`, `-`, `_`, `'`, `.`. Spelling is retained exactly. In particular,
/// quotes, media delimiters, CR and LF cannot escape the surrounding picture
/// field. This is a lexical CHAT contract, not filesystem-path validation.
///
/// JSON retains a string value and uses the same admission as construction.
/// No mutable raw-string accessor or unchecked conversion is provided.
///
/// ```compile_fail
/// use talkbank_model::PictureFilename;
/// let filename = PictureFilename("a.jpg\nnext".into());
/// ```
///
/// Replacing a public picture field still requires an admitted filename:
/// ```compile_fail
/// use talkbank_model::{BulletContentPicture, PictureFilename};
/// let mut picture = BulletContentPicture {
///     filename: PictureFilename::new("a.jpg").unwrap(),
/// };
/// picture.filename = "a.jpg\nnext".into();
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, SemanticEq, SpanShift)]
#[serde(try_from = "SmolStr")]
pub struct PictureFilename(SmolStr);

impl PictureFilename {
    /// Admit the complete filename without trimming or normalizing it.
    ///
    /// # Errors
    /// Returns [`InvalidPictureFilename`] for empty text or the first scalar
    /// outside the filename grammar, including physical-line/field delimiters.
    pub fn new(text: impl Into<SmolStr>) -> Result<Self, InvalidPictureFilename> {
        let text = text.into();
        if text.is_empty() {
            return Err(InvalidPictureFilename::Empty);
        }
        for (byte_offset, character) in text.char_indices() {
            let admitted = character.is_ascii_alphanumeric()
                || (byte_offset > 0 && matches!(character, '/' | '-' | '_' | '\'' | '.'));
            if !admitted {
                return Err(InvalidPictureFilename::InvalidCharacter {
                    character,
                    byte_offset,
                });
            }
        }
        Ok(Self(text))
    }
}

crate::string_newtype_read_impls!(PictureFilename);

impl TryFrom<SmolStr> for PictureFilename {
    type Error = InvalidPictureFilename;

    fn try_from(text: SmolStr) -> Result<Self, Self::Error> {
        Self::new(text)
    }
}

impl TryFrom<String> for PictureFilename {
    type Error = InvalidPictureFilename;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(text)
    }
}

impl TryFrom<&str> for PictureFilename {
    type Error = InvalidPictureFilename;

    fn try_from(text: &str) -> Result<Self, Self::Error> {
        Self::new(text)
    }
}

impl PartialEq<&str> for PictureFilename {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl JsonSchema for PictureFilename {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "PictureFilename".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "string",
            "minLength": 1,
            "pattern": "^[a-zA-Z0-9]",
            "not": { "pattern": "[^a-zA-Z0-9/_'.-]" }
        })
    }
}
