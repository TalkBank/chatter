//! The category prefix of a rich word token, as the lexer matched it.

use serde::Serialize;
use talkbank_model::model::WordCategory;

/// The prefix a word rule matched: `&-`, `&~`, `&+` or `0`.
///
/// Each of the lexer's word rules matches one literal prefix (or none) and
/// states it in its action, so a token cannot carry a prefix the grammar does
/// not have, and the parser has no "unknown prefix" case to refuse. Absence
/// is the owning token's `Option`.
///
/// Serialized as the prefix's spelling, as the token was when it carried the
/// matched text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum WordPrefix {
    /// `&-`: a filler (`&-uh`).
    #[serde(rename = "&-")]
    Filler,
    /// `&~`: a nonword (`&~gaga`).
    #[serde(rename = "&~")]
    Nonword,
    /// `&+`: a phonological fragment (`&+fr`).
    #[serde(rename = "&+")]
    Fragment,
    /// `0`: an omitted word (`0is`).
    #[serde(rename = "0")]
    Omission,
}

impl WordPrefix {
    /// The shared model's category for a word written with this prefix.
    #[must_use]
    pub const fn category(self) -> WordCategory {
        match self {
            Self::Filler => WordCategory::Filler,
            Self::Nonword => WordCategory::Nonword,
            Self::Fragment => WordCategory::PhonologicalFragment,
            Self::Omission => WordCategory::Omission,
        }
    }

    /// The prefix as written.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Filler => "&-",
            Self::Nonword => "&~",
            Self::Fragment => "&+",
            Self::Omission => "0",
        }
    }
}
