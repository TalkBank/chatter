//! Word category prefixes (`0`, `&~`, `&-`, `&+`) for non-canonical lexical tokens.
//!
//! CHAT reference anchors:
//! - [Words](https://talkbank.org/0info/manuals/CHAT.html#Words)
//! - [Annotations](https://talkbank.org/0info/manuals/CHAT.html#Annotations)

use crate::model::WriteChat;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift};

/// Prefix category for non-canonical lexical tokens.
///
/// Categories encode omission/filler/nonword/fragment forms that change lexical
/// interpretation before morphological analysis.
///
/// # CHAT Format Examples
///
/// ```text
/// 0is               Omitted word (0)
/// 0det the          Omitted determiner
/// &~gaga            Nonword/babbling (&~)
/// &-uh              Filler (&-)
/// &-um              Filler
/// &+fr              Phonological fragment (&+)
/// &+w               Fragment starting with 'w'
/// ```
///
/// # Important Distinction
///
/// - `0` alone = Action (see [`crate::model::Action`])
/// - `0word` = Omitted word (this category)
///
/// # References
///
/// - [Omitted Words](https://talkbank.org/0info/manuals/CHAT.html#Omitted_Words)
/// - [Filler Code](https://talkbank.org/0info/manuals/CHAT.html#Filler_Code)
/// - [Fragments](https://talkbank.org/0info/manuals/CHAT.html#Fragments)
/// - [Nonwords](https://talkbank.org/0info/manuals/CHAT.html#Nonwords)
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
#[serde(rename_all = "lowercase")]
pub enum WordCategory {
    /// `0` - Omitted word (e.g., `0is`, `0det`)
    /// Reference: <https://talkbank.org/0info/manuals/CHAT.html#Omitted_Words>
    Omission,
    /// `(word)` - CA-style omission (standalone shortening)
    ///
    /// In CA mode (`@Options: CA`), `(word)` represents an omitted or uncertain word,
    /// semantically equivalent to `0word` in standard CHAT format.
    ///
    /// # Serialization
    ///
    /// Unlike `Omission` which serializes with a `0` prefix, `CAOmission` serializes
    /// as a parenthesized word `(word)` at the word level.
    ///
    /// # Validation
    ///
    /// In non-CA mode, `(word)` alone (without following text) is a validation error.
    ///
    /// Reference: <https://talkbank.org/0info/manuals/CHAT.html#CA_Option>
    #[serde(rename = "ca_omission")]
    CAOmission,
    /// `&~` - Nonword/babbling (e.g., `&~gaga`)
    /// Reference: <https://talkbank.org/0info/manuals/CHAT.html#Nonwords>
    Nonword,
    /// `&-` - Filler (e.g., `&-uh`, `&-um`)
    /// Reference: <https://talkbank.org/0info/manuals/CHAT.html#Filler_Code>
    Filler,
    /// `&+` - Phonological fragment (e.g., `&+fr`, `&+w`)
    /// Reference: <https://talkbank.org/0info/manuals/CHAT.html#Fragments>
    PhonologicalFragment,
}

impl WordCategory {
    /// Returns canonical CHAT prefix text for this category.
    ///
    /// Note: `CAOmission` returns empty string because the parentheses are handled
    /// at the word level, not as a prefix. This method only covers prefix-bearing
    /// categories and is intentionally serialization-focused.
    #[must_use]
    pub const fn to_chat_prefix(&self) -> &'static str {
        self.written_prefix().as_str()
    }

    pub(crate) const fn written_prefix(&self) -> WrittenCategoryPrefix {
        match self {
            Self::Omission => WrittenCategoryPrefix::Zero,
            Self::CAOmission => WrittenCategoryPrefix::Parenthesized,
            Self::Nonword => WrittenCategoryPrefix::Ampersand(AmpersandPrefix::Nonword),
            Self::Filler => WrittenCategoryPrefix::Ampersand(AmpersandPrefix::Filler),
            Self::PhonologicalFragment => {
                WrittenCategoryPrefix::Ampersand(AmpersandPrefix::Fragment)
            }
        }
    }

    /// The role this authored category supplies to orthographic rules.
    #[must_use]
    pub const fn material(&self) -> WordMaterial {
        WordRole::of(Some(self)).material()
    }
}

/// A category a written prefix states: `0`, `&~`, `&-`, `&+`. Every category
/// but a CA omission, which no prefix spells: a parser derives that one from
/// a shortening (`(word)`) under `@Options: CA`. So a producer lowering
/// written pieces ([`super::Word::from_written_body`]) cannot claim a CA
/// omission, whose text the writer would put in parentheses the pieces never
/// had.
/// It serializes as the [`WordCategory`] it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(into = "WordCategory")]
pub enum PrefixCategory {
    /// `0`
    Omission,
    /// `&~`
    Nonword,
    /// `&-`
    Filler,
    /// `&+`
    PhonologicalFragment,
}

impl From<PrefixCategory> for WordCategory {
    /// Total: every prefix category is a word category.
    fn from(category: PrefixCategory) -> Self {
        match category {
            PrefixCategory::Omission => Self::Omission,
            PrefixCategory::Nonword => Self::Nonword,
            PrefixCategory::Filler => Self::Filler,
            PrefixCategory::PhonologicalFragment => Self::PhonologicalFragment,
        }
    }
}

/// How a word writes its text leaves, which decides what a written leaf
/// stands next to. The one answer to "is this a CA omission?" for the writer
/// and for admission, derived from the category's [`WrittenCategoryPrefix`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TextWriting {
    /// Text leaves are written as they are (no category, `0`, `&~`, `&-`,
    /// `&+`).
    Bare,
    /// The text leaves, from the first through the last, are written inside
    /// one pair of parentheses: a CA omission (`⌈(all_right)`).
    Parenthesized,
}

impl TextWriting {
    /// How a word of `category` writes its text; `None` is a word with no
    /// category.
    pub(crate) const fn of(category: Option<&WordCategory>) -> Self {
        match category {
            None => Self::Bare,
            Some(category) => match category.written_prefix() {
                WrittenCategoryPrefix::Parenthesized => Self::Parenthesized,
                WrittenCategoryPrefix::Zero | WrittenCategoryPrefix::Ampersand(_) => Self::Bare,
            },
        }
    }
}

/// The surface prefix is a distinct property of an authored category.
pub(crate) enum WrittenCategoryPrefix {
    Zero,
    Parenthesized,
    Ampersand(AmpersandPrefix),
}

pub(crate) enum AmpersandPrefix {
    Nonword,
    Filler,
    Fragment,
}

impl WrittenCategoryPrefix {
    const fn as_str(&self) -> &'static str {
        match self {
            Self::Zero => "0",
            Self::Parenthesized => "",
            Self::Ampersand(AmpersandPrefix::Nonword) => "&~",
            Self::Ampersand(AmpersandPrefix::Filler) => "&-",
            Self::Ampersand(AmpersandPrefix::Fragment) => "&+",
        }
    }
}

/// Authored category semantics shared by tier selection and orthographic rules.
#[derive(Clone, Copy)]
pub(crate) enum WordRole {
    Unprefixed,
    Omission,
    Filler,
    Vocalization,
}

impl WordRole {
    pub(crate) const fn of(category: Option<&WordCategory>) -> Self {
        match category {
            None => Self::Unprefixed,
            Some(WordCategory::Omission | WordCategory::CAOmission) => Self::Omission,
            Some(WordCategory::Filler) => Self::Filler,
            Some(WordCategory::Nonword | WordCategory::PhonologicalFragment) => Self::Vocalization,
        }
    }

    pub(crate) const fn material(self) -> WordMaterial {
        match self {
            Self::Unprefixed | Self::Omission => WordMaterial::Orthography,
            Self::Filler | Self::Vocalization => WordMaterial::Sound,
        }
    }
}

/// Orthographic policy selected by the authored category.
/// The word's suffix and the marker observed in its cleaned spelling are
/// independent facts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordMaterial {
    /// Words as written. Lexical rules apply.
    Orthography,
    /// A rendering of sound. Lexical rules do not apply.
    Sound,
}

impl WriteChat for WordCategory {
    /// Writes the category prefix that precedes the lexical word body.
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_str(self.to_chat_prefix())
    }
}
