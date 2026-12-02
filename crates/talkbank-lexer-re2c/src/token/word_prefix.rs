//! The category prefix of a rich word token, as the lexer matched it.

use serde::Serialize;

/// The prefix a word rule matched: `&-`, `&~`, `&+` or `0`, each variant
/// named for its spelling.
///
/// Each of the lexer's word rules matches one literal prefix (or none) and
/// states it in its action, so a token cannot carry a prefix the grammar does
/// not have, and the parser has no "unknown prefix" case to refuse. Absence
/// is the owning token's `Option`. Which word category a prefix marks is the
/// parser's decision, made at its lexical boundary.
///
/// Serialized as the prefix's spelling, as the token was when it carried the
/// matched text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum WordPrefix {
    /// `&-`, as in `&-uh`.
    #[serde(rename = "&-")]
    AmpersandDash,
    /// `&~`, as in `&~gaga`.
    #[serde(rename = "&~")]
    AmpersandTilde,
    /// `&+`, as in `&+fr`.
    #[serde(rename = "&+")]
    AmpersandPlus,
    /// `0`, as in `0is`.
    #[serde(rename = "0")]
    Zero,
}

impl WordPrefix {
    /// The prefix as written.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AmpersandDash => "&-",
            Self::AmpersandTilde => "&~",
            Self::AmpersandPlus => "&+",
            Self::Zero => "0",
        }
    }
}
