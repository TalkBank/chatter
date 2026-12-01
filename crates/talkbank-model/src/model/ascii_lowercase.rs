//! Text spelled only from ASCII lowercase letters, admissible by construction.
//!
//! A producer that writes generated text into a transcript (the sanitizer's
//! `worda` and `lemmab` placeholders) needs that text to be admissible
//! wherever it goes, with no refusal to handle. Text spelled only from
//! [`AsciiLowercase`] letters is: each type it converts into states, next to
//! its infallible conversion, a compile-time check that every one of these
//! letters is in that type's registry classes. So a registry change that
//! refused a letter would fail the build instead of a run.
//!
//! ```
//! use talkbank_model::model::{AsciiLowercase, AsciiLowercaseText};
//!
//! let text = AsciiLowercaseText::from_letters(AsciiLowercase::A, [AsciiLowercase::B]);
//! assert_eq!(text.as_str(), "ab");
//! ```

use super::NonEmptyString;

/// One ASCII lowercase letter, `a` to `z`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
#[allow(missing_docs, reason = "each variant is the letter it names")]
pub enum AsciiLowercase {
    A = b'a',
    B,
    C,
    D,
    E,
    F,
    G,
    H,
    I,
    J,
    K,
    L,
    M,
    N,
    O,
    P,
    Q,
    R,
    S,
    T,
    U,
    V,
    W,
    X,
    Y,
    Z,
}

impl AsciiLowercase {
    /// Every letter, in alphabetical order. The compile-time class checks
    /// walk this list, so it is the one statement of what the letters are.
    pub const ALL: [Self; 26] = {
        use AsciiLowercase::*;
        [
            A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
        ]
    };

    /// The letter as a character.
    #[must_use]
    pub const fn as_char(self) -> char {
        self as u8 as char
    }
}

/// Nonempty text of ASCII lowercase letters only (`worda`, `lemmab`).
///
/// Built only from [`AsciiLowercase`] letters, so it holds no digit, space,
/// marker or reserved character of any CHAT field it is converted into.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AsciiLowercaseText(NonEmptyString);

impl AsciiLowercaseText {
    /// Spell `first` followed by `rest`. Nonempty because `first` is given.
    pub fn from_letters(
        first: AsciiLowercase,
        rest: impl IntoIterator<Item = AsciiLowercase>,
    ) -> Self {
        let tail: String = rest.into_iter().map(AsciiLowercase::as_char).collect();
        Self(NonEmptyString::from_head_and_tail(first.as_char(), &tail))
    }

    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// The text as proven nonempty text, for fields whose only rule is
    /// nonemptiness (a `@u` phonetic form).
    #[must_use]
    pub const fn as_non_empty(&self) -> &NonEmptyString {
        &self.0
    }
}

impl AsRef<str> for AsciiLowercaseText {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}
