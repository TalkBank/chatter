//! Token type for one `%pho`/`%mod` phonological word.
//!
//! The symbol inventory is deliberately open, because corpora use several
//! transcription conventions (IPA, UNIBET and project-specific variants) that
//! must roundtrip without normalization. The token SHAPE is not open: a word
//! is one nonempty token of the tier, so it cannot hold the characters that
//! divide a `%pho` body into words and groups. [`PhoWord::new`] is the one
//! check, taken by both parsers and by JSON.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Phonology_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Model_Tier>

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use smol_str::SmolStr;
use talkbank_derive::{SemanticEq, SpanShift};

use crate::string_newtype_read_impls;

/// One phonological token from a `%pho` or `%mod` tier.
///
/// Newtype wrapper around `SmolStr` to prevent primitive obsession and keep
/// phonological-tier APIs distinct from orthographic word types.
///
/// The model deliberately does not enforce a symbol inventory here; strict
/// constraints belong in corpus- or project-specific validators.
///
/// # What a value proves
///
/// The text is one token of a `%pho` or `%mod` body: nonempty, and free of
/// every character that ends a word or belongs to the tier's structure
/// (see [`PhoWordError`]). There is no infallible constructor: a value
/// exists only if [`PhoWord::new`] admitted its text, whether it came from
/// a CHAT line or from JSON, so a writer can never emit `‹›` for a word
/// or a word that reads back as two.
///
/// # Notation Systems
///
/// - **IPA (International Phonetic Alphabet)**: Unicode phonetic symbols
/// - **UNIBET**: ASCII-based phonetic notation for computational processing
/// - **X-SAMPA**: Extended SAMPA ASCII notation
/// - **Custom**: Project-specific notation systems for %upho
///
/// # CHAT Format Examples
///
/// IPA transcription:
/// ```text
/// həˈloʊ    (hello)
/// wʌn       (one)
/// θri       (three)
/// ```
///
/// UNIBET transcription:
/// ```text
/// h@'lVU    (hello)
/// wVn       (one)
/// Tri       (three)
/// ```
///
/// Child speech error:
/// ```text
/// fwi       (child says "fwi" for "three")
/// wɛd       (child says "wed" for "red")
/// ```
///
/// # References
///
/// - [Phonology Tier](https://talkbank.org/0info/manuals/CHAT.html#Phonology_Tier)
/// - [IPA Usage](https://talkbank.org/0info/manuals/CHAT.html#IPA)
/// - [Model Phonology](https://talkbank.org/0info/manuals/CHAT.html#Model_Tier)
///
/// # Where it is
///
/// Each word carries where it was written, set when it is built: a parser
/// passes the word's own bytes, so a diagnostic about one word (E773)
/// points at that word. JSON carries no position, so a word read from it is
/// [`crate::Location::Unlocated`], the explicit statement of that, never a
/// guessed position. The location is not part of the word's meaning
/// (semantic comparison skips it) and is not serialized.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, SemanticEq, SpanShift)]
#[serde(try_from = "SmolStr", into = "SmolStr")]
pub struct PhoWord(SmolStr, #[semantic_eq(skip)] crate::Location);

string_newtype_read_impls!(PhoWord);

/// Why a text is not one phonological word.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PhoWordError {
    /// The text is empty.
    #[error("a phonological word cannot be empty")]
    Empty,
    /// The text holds a character no word of a `%pho` or `%mod` body can.
    #[error("a phonological word cannot contain {}", .0.description())]
    Forbidden(PhoWordForbidden),
}

/// A character that cannot stand inside a phonological word, because it is
/// part of the tier's structure and not of any word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhoWordForbidden {
    /// U+0020 separates words.
    Space,
    /// A tab belongs to the tier separator and to line continuations.
    Tab,
    /// A carriage return or line feed ends the line or continues it.
    LineBreak,
    /// U+2039 and U+203A open and close a phonological group.
    GroupDelimiter,
    /// U+0015 delimits a media bullet.
    BulletDelimiter,
    /// Another character the symbol registry reserves for the tier's
    /// structure, one this enum has no name for yet. It is refused all the
    /// same: membership is the registry's, these variants only name it.
    Reserved(char),
}

impl PhoWordForbidden {
    /// The one table of forbidden characters is the symbol registry's
    /// `pho_word_forbidden_symbols`, from which both grammars' word tokens
    /// are generated too; this only names a member. The constructor and the
    /// schema pattern (built from this function) cannot name different sets,
    /// and neither can the parsers.
    const fn of(character: char) -> Option<Self> {
        if !crate::generated::symbol_sets::is_pho_word_forbidden(character) {
            return None;
        }
        Some(match character {
            ' ' => Self::Space,
            '\t' => Self::Tab,
            '\r' | '\n' => Self::LineBreak,
            '\u{2039}' | '\u{203A}' => Self::GroupDelimiter,
            '\u{0015}' => Self::BulletDelimiter,
            reserved => Self::Reserved(reserved),
        })
    }

    /// The character class as a diagnostic names it.
    const fn description(self) -> &'static str {
        match self {
            Self::Space => "a space",
            Self::Tab => "a tab",
            Self::LineBreak => "a line break",
            Self::GroupDelimiter => "a group delimiter (U+2039 or U+203A)",
            Self::BulletDelimiter => "the bullet delimiter (U+0015)",
            Self::Reserved(_) => "a character reserved for the tier's structure",
        }
    }
}

impl PhoWord {
    /// Admit a text that must be one whole phonological word. The text is
    /// kept exactly as written; nothing is normalized.
    ///
    /// Both lexers already produce only such tokens (neither can put a
    /// space, a tab, a line break, a group delimiter or a bullet delimiter
    /// inside a word), so for a parser this is the proof of what it read.
    /// For JSON and for a caller building a tier it is the refusal.
    pub fn new(
        location: impl Into<crate::Location>,
        text: impl AsRef<str> + Into<SmolStr>,
    ) -> Result<Self, PhoWordError> {
        Self::check(text.as_ref())?;
        Ok(Self(text.into(), location.into()))
    }

    /// Where the word was written: its own bytes when a parser built it,
    /// [`crate::Location::Unlocated`] when it came from JSON.
    #[must_use]
    pub const fn location(&self) -> crate::Location {
        self.1
    }

    /// The one judgement of a word's text.
    fn check(text: &str) -> Result<(), PhoWordError> {
        if text.is_empty() {
            return Err(PhoWordError::Empty);
        }
        match text.chars().find_map(PhoWordForbidden::of) {
            Some(forbidden) => Err(PhoWordError::Forbidden(forbidden)),
            None => Ok(()),
        }
    }
}

/// The JSON admission: the text is checked as from a CHAT line, and the
/// word has no source position.
impl TryFrom<SmolStr> for PhoWord {
    type Error = PhoWordError;

    fn try_from(text: SmolStr) -> Result<Self, Self::Error> {
        Self::new(crate::Location::Unlocated, text)
    }
}

impl From<PhoWord> for SmolStr {
    fn from(word: PhoWord) -> Self {
        word.0
    }
}

/// The JSON-schema pattern of a [`PhoWord`], built by asking
/// [`PhoWordForbidden::of`] about every character.
fn pho_word_pattern() -> String {
    use std::fmt::Write;
    let mut class = String::new();
    for character in (0..=u32::from(char::MAX)).filter_map(char::from_u32) {
        if PhoWordForbidden::of(character).is_some() {
            let mut units = [0u16; 2];
            for unit in character.encode_utf16(&mut units) {
                // Writing to a `String` cannot fail.
                let _ = write!(class, "\\u{unit:04x}");
            }
        }
    }
    format!("^[^{class}]+$")
}

impl JsonSchema for PhoWord {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "PhoWord".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "description": "One phonological token from a `%pho` or `%mod` tier, exactly as written: nonempty, with no space (U+0020), no tab, no line break, no group delimiter (U+2039, U+203A) and no bullet delimiter (U+0015). The symbol inventory is otherwise open.",
            "type": "string",
            "minLength": 1,
            "pattern": pho_word_pattern()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REFUSED: &[(&str, PhoWordError)] = &[
        ("", PhoWordError::Empty),
        ("a b", PhoWordError::Forbidden(PhoWordForbidden::Space)),
        (" ", PhoWordError::Forbidden(PhoWordForbidden::Space)),
        ("a\tb", PhoWordError::Forbidden(PhoWordForbidden::Tab)),
        ("a\nb", PhoWordError::Forbidden(PhoWordForbidden::LineBreak)),
        ("a\r", PhoWordError::Forbidden(PhoWordForbidden::LineBreak)),
        (
            "\u{2039}a",
            PhoWordError::Forbidden(PhoWordForbidden::GroupDelimiter),
        ),
        (
            "a\u{203A}",
            PhoWordError::Forbidden(PhoWordForbidden::GroupDelimiter),
        ),
        (
            "a\u{15}",
            PhoWordError::Forbidden(PhoWordForbidden::BulletDelimiter),
        ),
    ];

    const ADMITTED: &[&str] = &[
        "h\u{259}\u{2c8}lo\u{28a}",
        "h@'lVU",
        "f+g",
        "(.)",
        "(1:02.5)",
        "a\u{a0}b",
        ".",
    ];

    /// Guards: Phonetic words reject separators while preserving IPA pauses and nonbreaking spaces.
    /// Kind: wire
    /// Not a type: Private `PhoWord` admission proves one token before ownership or serde
    ///   construction. Raw strings and JSON include empty ASCII separators group delimiters NAK and
    ///   admitted notation bytes.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_word_is_one_token_on_every_route() -> Result<(), Box<dyn std::error::Error>> {
        for text in ADMITTED {
            assert_eq!(
                PhoWord::new(crate::Location::Unlocated, *text)
                    .map_err(|error| format!("a word: {error:?}"))?
                    .as_str(),
                *text
            );
            let json = serde_json::to_string(text)?;
            let word: PhoWord = serde_json::from_str(&json)
                .map_err(|error| format!("a word from JSON: {error:?}"))?;
            assert_eq!(serde_json::to_string(&word)?, json);
        }
        for (text, error) in REFUSED {
            assert_eq!(
                PhoWord::new(crate::Location::Unlocated, *text),
                Err(*error),
                "{text:?}"
            );
            let json = serde_json::to_string(text)?;
            assert!(serde_json::from_str::<PhoWord>(&json).is_err(), "{text:?}");
        }
        Ok(())
    }

    /// The schema states the refusal the constructor makes.
    /// Guards: The emitted `PhoWord` schema agrees with checked token admission.
    /// Kind: contract
    /// Not a type: Private `PhoWord` admission proves one token before ownership or serde
    ///   construction. An independent regular expression must classify admitted and refused
    ///   spellings and publish its exact pattern.
    /// State: none
    /// Concurrency: none
    #[test]
    fn the_schema_pattern_agrees_with_the_constructor() -> Result<(), Box<dyn std::error::Error>> {
        let pattern = regex::Regex::new(&pho_word_pattern())
            .map_err(|error| format!("pattern: {error:?}"))?;
        for text in ADMITTED.iter().chain(REFUSED.iter().map(|(text, _)| text)) {
            assert_eq!(
                pattern.is_match(text),
                PhoWord::new(crate::Location::Unlocated, *text).is_ok(),
                "{text:?}"
            );
        }
        let schema = schemars::schema_for!(PhoWord);
        assert_eq!(schema.get("minLength"), Some(&serde_json::json!(1)));
        assert_eq!(
            schema.get("pattern"),
            Some(&serde_json::json!(pho_word_pattern()))
        );
        Ok(())
    }
}
