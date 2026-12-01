//! Feature signature classification for [`Word`] model objects.
//!
//! Coarsens each word into a [`WordFeatureSignature`] that captures which model
//! features it exercises (category, content types, form type, language marker,
//! POS, content count). Used to deduplicate similar words in the golden word
//! corpus, identify coverage gaps, and group test failures by feature class.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>

use std::collections::BTreeSet;
use talkbank_model::model::{FormType, Word, WordCategory, WordContent, WordLanguageMarker};

/// Classification of word categories for signature purposes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WordCategoryClass {
    /// Word marked as omitted (`0word`).
    Omission,
    /// Conversation-analysis omission.
    CAOmission,
    /// Non-word vocalisation (`&word`).
    Nonword,
    /// Filler word (`&-uh`).
    Filler,
    /// Phonological fragment (`&+fr`).
    PhonologicalFragment,
}

impl WordCategoryClass {
    /// Convert a `WordCategory` into the coarse signature category.
    fn from_category(cat: &WordCategory) -> Self {
        match cat {
            WordCategory::Omission => WordCategoryClass::Omission,
            WordCategory::CAOmission => WordCategoryClass::CAOmission,
            WordCategory::Nonword => WordCategoryClass::Nonword,
            WordCategory::Filler => WordCategoryClass::Filler,
            WordCategory::PhonologicalFragment => WordCategoryClass::PhonologicalFragment,
        }
    }
}

/// Content type kinds for signature classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ContentKind {
    /// Plain text span.
    Text,
    /// Phonetic transcription content of a `@u` special form.
    Phonetic,
    /// Shortened form (`(text)`).
    Shortening,
    /// Compound marker (`+`).
    Compound,
    /// Overlap marker (`<` / `>`).
    OverlapPoint,
    /// Conversation-analysis element.
    CAElement,
    /// Conversation-analysis delimiter.
    CADelimiter,
    /// Stress marker.
    StressMarker,
    /// Vowel or consonant lengthening (`:` in IPA).
    Lengthening,
    /// Pause within a syllable.
    SyllablePause,
    /// Start of underlined region.
    UnderlineBegin,
    /// End of underlined region.
    UnderlineEnd,
    /// Linkage marker `_` joining the parts of one word.
    Linkage,
}

impl ContentKind {
    /// Convert a `WordContent` variant into the coarse content-kind class.
    fn from_content(content: &WordContent) -> Self {
        match content {
            WordContent::Text(_) => ContentKind::Text,
            WordContent::Phonetic(_) => ContentKind::Phonetic,
            WordContent::Shortening(_) => ContentKind::Shortening,
            WordContent::CompoundMarker(_) => ContentKind::Compound,
            WordContent::OverlapPoint(_) => ContentKind::OverlapPoint,
            WordContent::CAElement(_) => ContentKind::CAElement,
            WordContent::CADelimiter(_) => ContentKind::CADelimiter,
            WordContent::StressMarker(_) => ContentKind::StressMarker,
            WordContent::Lengthening(_) => ContentKind::Lengthening,
            WordContent::SyllablePause(_) => ContentKind::SyllablePause,
            WordContent::UnderlineBegin(_) => ContentKind::UnderlineBegin,
            WordContent::UnderlineEnd(_) => ContentKind::UnderlineEnd,
            WordContent::CliticBoundary(_) => ContentKind::Compound, // grouped with compound for signature purposes
            WordContent::LinkageMarker(_) => ContentKind::Linkage,
        }
    }
}

/// Form type classification for signatures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FormTypeClass {
    /// Registered label-free form type (such as `@b` or `@si`).
    BuiltIn,
    /// Registered user-defined form type with an admitted label (such as `@z:lm`).
    UserDefined,
    /// Recovery for a suffix the registry could not admit.
    Undeclared,
}

impl FormTypeClass {
    /// Convert a `FormType` into the coarse form-type class.
    fn from_form_type(form: &FormType) -> Self {
        match form {
            FormType::UserDefined(_) => Self::UserDefined,
            FormType::Undeclared(_) => Self::Undeclared,
            FormType::B
            | FormType::C
            | FormType::D
            | FormType::F
            | FormType::FP
            | FormType::G
            | FormType::I
            | FormType::K
            | FormType::L
            | FormType::LS
            | FormType::N
            | FormType::O
            | FormType::P
            | FormType::Q
            | FormType::SAS
            | FormType::SI
            | FormType::SL
            | FormType::T
            | FormType::U
            | FormType::WP
            | FormType::X => Self::BuiltIn,
        }
    }
}

/// Language marker presence classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LangPresence {
    /// No language marker present.
    None,
    /// Shortcut language marker (e.g. `[- eng]`).
    Shortcut,
    /// Explicit per-word language marker (e.g. `word@s:eng`).
    Explicit,
}

/// Content count classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ContentCountClass {
    /// Zero content items.
    Empty,
    /// Exactly one content item.
    Single,
    /// 2-5 content items.
    Few,
    /// 6 or more content items.
    Many,
}

impl ContentCountClass {
    /// Bucket a content-item count into an analysis-friendly range.
    fn from_count(count: usize) -> Self {
        match count {
            0 => ContentCountClass::Empty,
            1 => ContentCountClass::Single,
            2..=5 => ContentCountClass::Few,
            _ => ContentCountClass::Many,
        }
    }
}

/// Feature signature of a Word, capturing which model features it exercises.
///
/// Used to:
/// - Deduplicate similar words in golden word corpus
/// - Identify coverage gaps (features not tested)
/// - Group test failures by feature class
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WordFeatureSignature {
    /// Which category class, if any
    category: Option<WordCategoryClass>,

    /// Set of content types present
    content_types: BTreeSet<ContentKind>,

    /// Form type classification
    form_type_class: Option<FormTypeClass>,

    /// Language marker presence
    lang_type: LangPresence,

    /// Has POS tag
    has_pos: bool,

    /// Has untranscribed status
    has_untranscribed: bool,

    /// Content count class
    content_count: ContentCountClass,
}

impl WordFeatureSignature {
    /// Extract feature signature from a parsed Word.
    pub fn from_word(word: &Word) -> Self {
        let category = word.category().map(WordCategoryClass::from_category);

        let content_types: BTreeSet<ContentKind> = word
            .content()
            .iter()
            .map(ContentKind::from_content)
            .collect();

        let form_type_class = word.form_type().map(FormTypeClass::from_form_type);

        let lang_type = match word.language_marker() {
            None => LangPresence::None,
            Some(WordLanguageMarker::Shortcut) => LangPresence::Shortcut,
            Some(WordLanguageMarker::Explicit(_)) => LangPresence::Explicit,
            Some(WordLanguageMarker::Multiple(_)) => LangPresence::Explicit,
            Some(WordLanguageMarker::Ambiguous(_)) => LangPresence::Explicit,
        };

        let has_pos = word.part_of_speech.is_some();

        let has_untranscribed = word.untranscribed().is_some();

        let content_count = ContentCountClass::from_count(word.content().len());

        Self {
            category,
            content_types,
            form_type_class,
            lang_type,
            has_pos,
            has_untranscribed,
            content_count,
        }
    }

    /// Returns true if this word exercises no special features (plain text only).
    pub fn is_plain_text(&self) -> bool {
        self.category.is_none()
            && self.content_types.len() == 1
            && self.content_types.contains(&ContentKind::Text)
            && self.form_type_class.is_none()
            && self.lang_type == LangPresence::None
            && !self.has_pos
            && !self.has_untranscribed
    }

    /// Returns a human-readable description of this signature.
    pub fn describe(&self) -> String {
        if self.is_plain_text() {
            return "plain_text".to_owned();
        }
        let mut parts = Vec::new();

        if let Some(cat) = &self.category {
            parts.push(format!("cat:{:?}", cat));
        }

        if !self.content_types.is_empty() {
            let content_str: Vec<_> = self
                .content_types
                .iter()
                .map(|k| format!("{:?}", k))
                .collect();
            parts.push(format!("content:[{}]", content_str.join(",")));
        }

        if let Some(form) = &self.form_type_class {
            parts.push(format!("form:{:?}", form));
        }

        if self.lang_type != LangPresence::None {
            parts.push(format!("lang:{:?}", self.lang_type));
        }

        if self.has_pos {
            parts.push("pos".to_string());
        }

        if self.has_untranscribed {
            parts.push("untrans".to_string());
        }

        parts.push(format!("count:{:?}", self.content_count));
        parts.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use talkbank_model::ChatParser;
    use talkbank_parser::TreeSitterParser;

    /// A word carrying several features at once, PARSED rather than fabricated.
    ///
    /// It was `Word::new_unchecked("0hel(lo)@b$n", "hello")` with the category,
    /// form type and part of speech then written onto the struct by hand. That
    /// states the input twice, and nothing made the second statement follow
    /// from the first: the raw text says omission, shortening, form marker and
    /// POS, and the fabrication's own content was a single flat `Text("hello")`
    /// carrying none of them. `from_word` reads `content_types` and
    /// `content_count` straight off `word.content()`, so the assertions below
    /// were made against a shape the parser does not produce for this text.
    /// Guards: Parsed word features retain their authored coarse classification
    /// Kind: policy
    /// Not a type: WordFeatureSignature fields are private and the sole public constructor derives
    ///   all facts from one Word. Plain and featured source controls share the same native parser;
    ///   the fabricated plain Word setup is removed. Actual hello and omission-shortening-form-POS
    ///   spellings must retain plain rendering, category, content-kind and count classifications
    ///   after native lowering.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_complex_signature() {
        let parser = TreeSitterParser::new().expect("the grammar is linked in");
        let plain = parser
            .parse_word("hello", 0, &talkbank_model::NullErrorSink)
            .into_option()
            .expect("plain lexical control");
        let signature = WordFeatureSignature::from_word(&plain);
        assert!(signature.is_plain_text());
        assert_eq!(signature.describe(), "plain_text");

        let word = parser
            .parse_word("0hel(lo)@b$n", 0, &talkbank_model::NullErrorSink)
            .into_option()
            .expect("`0hel(lo)@b$n` is a word this grammar admits");

        let sig = WordFeatureSignature::from_word(&word);
        assert!(!sig.is_plain_text());
        assert_eq!(sig.category, Some(WordCategoryClass::Omission));
        assert_eq!(sig.form_type_class, Some(FormTypeClass::BuiltIn));
        assert!(sig.has_pos);
        // The two fields the fabrication was wrong about, and the reason this
        // test was converted rather than left alone. `from_word` reads both
        // straight off `word.content()`, and the fabricated word's content was
        // one flat `Text("hello")`: `content_types` would have been `{Text}`
        // and `content_count` `Single`, for a word whose text contains a
        // shortening. Nothing asserted them, so the test passed either way and
        // said nothing about the parser.
        assert!(
            sig.content_types.contains(&ContentKind::Shortening),
            "`hel(lo)` parses to a shortening, so the signature must see one: {:?}",
            sig.content_types
        );
        assert_ne!(sig.content_count, ContentCountClass::Single);
    }
}
