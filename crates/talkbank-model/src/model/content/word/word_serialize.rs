//! Serialization and display implementations for [`Word`].
//!
//! Shares one borrowed JSON projection between [`Serialize`] and
//! [`JsonSchema`], and streams the CHAT surface form through [`WriteChat`].

use schemars::JsonSchema;
use serde::Serialize;

use crate::model::{WordContent, WriteChat};

use super::category::{TextWriting, WordCategory};
use super::form::FormType;
use super::language::WordLanguageMarker;
use super::suffix::WordSuffix;
use super::untranscribed::UntranscribedStatus;
use super::word_contents::{WordContents, parenthesized_span};
use super::word_type::Word;
use crate::model::Bullet;

/// Stream the structural spelling through serde without allocating a second
/// word string or caching a view that public marker mutation could invalidate.
struct WordSpelling<'a>(&'a Word);

impl Serialize for WordSpelling<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self.0)
    }
}

impl Serialize for Word {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        WordJson::of(self).serialize(serializer)
    }
}

/// A word in a CHAT transcript with optional markers and internal structure.
///
/// Words are the fundamental units of CHAT transcripts. They can be simple dictionary
/// forms, compounds, cliticizations, or include special markers indicating dialectal
/// variations, child-invented forms, and other linguistic phenomena.
#[derive(Serialize, JsonSchema)]
#[serde(rename = "Word")]
struct WordJson<'word> {
    /// Unique identifier for tier alignment.
    #[serde(skip_serializing_if = "Option::is_none")]
    word_id: Option<&'word smol_str::SmolStr>,

    /// Current CHAT spelling derived from structure, including all markers.
    #[schemars(with = "smol_str::SmolStr")]
    raw_text: WordSpelling<'word>,

    /// Cleaned text suitable for downstream NLP.
    ///
    /// Computed from structured content by concatenating `Text` and `Shortening`
    /// elements (e.g., `sit(ting)` → `sitting`). Excludes prosodic markers,
    /// lengthening, stress, CA elements, and overlap points.
    cleaned_text: &'word str,

    /// Structured content breakdown.
    #[schemars(with = "WordContents")]
    content: &'word [WordContent],

    /// Word category prefix.
    #[serde(skip_serializing_if = "Option::is_none")]
    category: Option<&'word WordCategory>,

    /// Form type marker (@b, @c, @z:custom, etc.).
    #[serde(skip_serializing_if = "Option::is_none")]
    form_type: Option<&'word FormType>,

    /// Language-specific marker (@s or @s:code).
    #[serde(skip_serializing_if = "Option::is_none")]
    lang: Option<&'word WordLanguageMarker>,

    /// Part-of-speech tag ($adj, $n, $v, etc.).
    #[serde(skip_serializing_if = "Option::is_none")]
    part_of_speech: Option<&'word super::pos_tag::WordPosTag>,

    /// Inline timing bullet parsed directly from %wor tier.
    #[serde(skip_serializing_if = "Option::is_none")]
    inline_bullet: Option<&'word Bullet>,

    /// Untranscribed status classification (xxx → unintelligible, yyy → phonetic, www → untranscribed).
    ///
    /// Present only when the word is one of the three canonical untranscribed markers.
    #[serde(skip_serializing_if = "Option::is_none")]
    untranscribed: Option<UntranscribedStatus>,
}

impl<'word> WordJson<'word> {
    fn of(word: &'word Word) -> Self {
        let (form_type, lang) = match word.suffix() {
            Some(WordSuffix::Form(form)) => (Some(form), None),
            Some(WordSuffix::Language(lang)) => (None, Some(lang)),
            None => (None, None),
        };
        Self {
            word_id: word.word_id.as_ref(),
            raw_text: WordSpelling(word),
            cleaned_text: word.cleaned_text(),
            content: word.content(),
            category: word.category(),
            form_type,
            lang,
            part_of_speech: word.part_of_speech.as_ref(),
            inline_bullet: word.inline_bullet.as_ref(),
            untranscribed: word.untranscribed(),
        }
    }
}

impl JsonSchema for Word {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        WordJson::schema_name()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let mut schema = WordJson::json_schema(generator);
        // The wire keeps its historical separate property names, while the
        // model owns a single suffix. Explicit null is equivalent to absence.
        schema.insert(
            "not".into(),
            serde_json::json!({
                "required": ["form_type", "lang"],
                "properties": {
                    "form_type": { "not": { "type": "null" } },
                    "lang": { "not": { "type": "null" } }
                }
            }),
        );
        schema
    }
}

impl WriteChat for Word {
    /// Serializes a word token with category/form/language/POS markers in CHAT order.
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        let category = self.category();
        if let Some(category) = category {
            category.write_chat(w)?;
        }

        // CA normalization replaces the single lexical shortening with its
        // body (text, and a `_` linkage between parts) while preserving
        // neighbouring markers. That body, first text through last, is
        // written inside one pair of parentheses (`⌈(all_right)`), as it was
        // read; an overlap or prosodic mark outside it stays outside, and
        // wrapping each text leaf on its own would write `(all)_(right)`,
        // two shortenings. Admission reads the same span.
        let content = self.content();
        let span = parenthesized_span(content, TextWriting::of(category));
        for (at, item) in content.iter().enumerate() {
            if span.as_ref().is_some_and(|span| *span.start() == at) {
                w.write_char('(')?;
            }
            item.write_chat(w)?;
            if span.as_ref().is_some_and(|span| *span.end() == at) {
                w.write_char(')')?;
            }
        }

        if let Some(suffix) = self.suffix() {
            suffix.write_chat(w)?;
        }

        if let Some(ref pos) = self.part_of_speech {
            w.write_char('$')?;
            w.write_str(pos)?;
        }

        Ok(())
    }
}

impl std::fmt::Display for Word {
    /// Formats this word using CHAT serialization.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.write_chat(f)
    }
}
