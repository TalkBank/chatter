//! Owned token texts of Phon companion bodies.
//!
//! Each type here is one token of a section grammar, kept exactly as written.
//! A value exists only if [`PhonToken`] admitted its text, so it is never
//! empty and never holds a separator, whether it came from a CHAT line or
//! from JSON. What a token means inside its section (the `phone:CODE` units
//! of a syllabification word, the phone a timed element names) is judged
//! later, against the source tier.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift};

use crate::model::{ChatWriter, NonEmptyStr, NonEmptyString, WriteChat};

use super::BULLET_DELIM;
use super::parse::{PhonToken, PhonTokenError};

/// One word of a `%modsyl` or `%phosyl` body, exactly as written.
///
/// The word boundaries are settled: the text is one nonempty token. The unit
/// grammar inside it (Phon rule 1.1) is not: it is judged from this text by
/// validation, so that a malformed unit is reported against a tier that is
/// otherwise readable.
///
/// The JSON schema carries the same refusal as the deserializer: a nonempty
/// string with no U+0020 and no line break.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Deserialize, SemanticEq, SpanShift)]
#[serde(try_from = "NonEmptyString")]
pub struct SylWordText(NonEmptyString);

/// Written as the string it holds, borrowed: serializing copies nothing.
impl Serialize for SylWordText {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

impl JsonSchema for SylWordText {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "SylWordText".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "description": "One word of a `%modsyl` or `%phosyl` body, exactly as written: one nonempty token, with no space (U+0020) and no line break.",
            "type": "string",
            "minLength": 1,
            "pattern": PHON_TOKEN_PATTERN
        })
    }
}

/// The JSON-schema pattern of one Phon token: at least one character, none
/// of them a token separator (U+0020, carriage return, line feed). It states
/// what [`PhonToken::single`] admits.
const PHON_TOKEN_PATTERN: &str = "^[^ \\r\\n]+$";

/// The JSON-schema pattern of a `%phoint` timed-element text: one Phon
/// token that holds no bullet delimiter (U+0015) and is not the group
/// separator `/` standing alone. It states what [`PhointText::from_token`]
/// admits.
const PHOINT_TEXT_PATTERN: &str = "^(?!/$)[^ \\r\\n\\u0015]+$";

impl SylWordText {
    /// A body token is a word as it stands.
    pub(super) fn from_token(token: PhonToken<'_>) -> Self {
        Self(token.non_empty().into_owned())
    }

    /// Admit a text that must be one whole word.
    pub fn new(text: &str) -> Result<Self, PhonTokenError> {
        PhonToken::single(text).map(Self::from_token)
    }

    /// The word as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// The word as written, with the nonemptiness its type already proves.
    pub(super) fn as_non_empty(&self) -> NonEmptyStr<'_> {
        self.0.as_non_empty()
    }
}

impl TryFrom<NonEmptyString> for SylWordText {
    type Error = PhonTokenError;

    /// The owned text is kept as it arrived: admission only inspects it, so
    /// a word read from JSON is not copied a second time.
    fn try_from(text: NonEmptyString) -> Result<Self, Self::Error> {
        PhonToken::single(text.as_str())?;
        Ok(Self(text))
    }
}

impl WriteChat for SylWordText {
    fn write_chat<W: ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_str(self.as_str())
    }
}

impl std::fmt::Display for SylWordText {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// The `text` of one timed element on `%phoint`, exactly as written.
///
/// One nonempty token that holds no bullet delimiter and is not the group
/// separator, which is all the interval grammar (Phon rule 3.1) says of it.
/// Whether it names the corresponding timed element of the `%pho` word is
/// rule 3.2, judged by validation.
///
/// The JSON schema carries the same refusal as the deserializer.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Deserialize, SemanticEq, SpanShift)]
#[serde(try_from = "NonEmptyString")]
pub struct PhointText(NonEmptyString);

/// Written as the string it holds, borrowed: serializing copies nothing.
impl Serialize for PhointText {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

impl JsonSchema for PhointText {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "PhointText".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "description": "The text of one timed element on `%phoint`, exactly as written: one nonempty token with no space (U+0020), no line break and no bullet delimiter (U+0015), and not the group separator `/`.",
            "type": "string",
            "minLength": 1,
            "pattern": PHOINT_TEXT_PATTERN
        })
    }
}

/// Why a token is not the `text` of a `%phoint` timed element.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PhointTextError {
    /// The text is not one token.
    #[error(transparent)]
    Token(#[from] PhonTokenError),
    /// The text holds the bullet delimiter (U+0015), which only a bullet may.
    #[error("it contains the bullet delimiter")]
    BulletDelimiter,
    /// The text is the group separator `/`, which no timed element may be.
    #[error("it is the group separator")]
    GroupSeparator,
}

impl PhointText {
    /// The token that separates groups, and so is never a timed element.
    /// The one owner of the separator: the parser splits on it and the
    /// writer puts it, as a token of its own, between groups.
    pub(super) const GROUP_SEPARATOR: &'static str = "/";

    /// The one judgement of a timed-element text: every route, CHAT or
    /// JSON, arrives with a token and passes through here.
    fn admit(token: PhonToken<'_>) -> Result<PhonToken<'_>, PhointTextError> {
        let text = token.as_str();
        if text == Self::GROUP_SEPARATOR {
            return Err(PhointTextError::GroupSeparator);
        }
        if text.contains(BULLET_DELIM) {
            return Err(PhointTextError::BulletDelimiter);
        }
        Ok(token)
    }

    /// Admit a body token and copy it into the model.
    pub(super) fn from_token(token: PhonToken<'_>) -> Result<Self, PhointTextError> {
        Self::admit(token).map(|token| Self(token.non_empty().into_owned()))
    }

    /// Admit a text that must be one whole timed-element text.
    pub fn new(text: &str) -> Result<Self, PhointTextError> {
        Self::from_token(PhonToken::single(text)?)
    }

    /// The text as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl TryFrom<NonEmptyString> for PhointText {
    type Error = PhointTextError;

    /// The owned text is kept as it arrived: admission only inspects it.
    fn try_from(text: NonEmptyString) -> Result<Self, Self::Error> {
        Self::admit(PhonToken::single(text.as_str())?)?;
        Ok(Self(text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The schema states the refusals the deserializer makes.
    /// Guards: Syllable and interval text schemas emit their exact distinct lexical patterns.
    /// Kind: wire
    /// Not a type: `SylWordText` and `PhointText` consume the common token proof before owning text. A
    ///   private text type cannot establish the content of generated schema regexes.
    /// State: none
    /// Concurrency: none
    #[test]
    fn the_schemas_carry_the_token_patterns() {
        let word = schemars::schema_for!(SylWordText);
        assert_eq!(
            word.get("pattern"),
            Some(&serde_json::json!("^[^ \\r\\n]+$"))
        );
        let text = schemars::schema_for!(PhointText);
        assert_eq!(
            text.get("pattern"),
            Some(&serde_json::json!("^(?!/$)[^ \\r\\n\\u0015]+$"))
        );
    }

    /// Guards: Constructor and JSON routes retain a nonempty syllable token and refuse separators.
    /// Kind: wire
    /// Not a type: `SylWordText` and `PhointText` consume the common token proof before owning text.
    ///   Both raw-string entrypoints need lexical decisions before the shared proof exists.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_syllabification_word_is_one_token_on_every_route() -> Result<(), Box<dyn std::error::Error>>
    {
        assert_eq!(SylWordText::new("k:Oa:N")?.as_str(), "k:Oa:N");
        // A no-break space is lexical, not a separator.
        assert_eq!(SylWordText::new("a:\u{00a0}")?.as_str(), "a:\u{00a0}");
        assert_eq!(SylWordText::new(""), Err(PhonTokenError::Empty));
        assert_eq!(SylWordText::new("k:O a:N"), Err(PhonTokenError::Separated));
        // JSON takes the same route and cannot admit what a CHAT line cannot.
        let word: SylWordText = serde_json::from_str("\"k:Oa:N\"")?;
        assert_eq!(serde_json::to_string(&word)?, "\"k:Oa:N\"");
        for refused in ["\"\"", "\"k:O a:N\"", "\"k:O\\na:N\""] {
            assert!(
                serde_json::from_str::<SylWordText>(refused).is_err(),
                "{refused}"
            );
        }
        Ok(())
    }

    /// Guards: Timed-element text excludes U+0015 and standalone slash on constructor and JSON
    ///   routes.
    /// Kind: boundary
    /// Not a type: `SylWordText` and `PhointText` consume the common token proof before owning text.
    ///   The token proof alone does not establish these additional interval-specific exclusions.
    /// State: none
    /// Concurrency: none
    #[test]
    fn interval_text_excludes_the_bullet_delimiter_and_the_group_separator()
    -> Result<(), Box<dyn std::error::Error>> {
        assert_eq!(PhointText::new("a\u{00a0}")?.as_str(), "a\u{00a0}");
        assert_eq!(
            PhointText::new("\u{15}0_1\u{15}"),
            Err(PhointTextError::BulletDelimiter)
        );
        assert_eq!(PhointText::new("/"), Err(PhointTextError::GroupSeparator));
        assert_eq!(
            PhointText::new(""),
            Err(PhointTextError::Token(PhonTokenError::Empty))
        );
        assert_eq!(
            PhointText::new("a b"),
            Err(PhointTextError::Token(PhonTokenError::Separated))
        );
        for refused in ["\"\"", "\"a b\"", "\"a\\u0015\"", "\"/\""] {
            assert!(
                serde_json::from_str::<PhointText>(refused).is_err(),
                "{refused}"
            );
        }
        Ok(())
    }
}
