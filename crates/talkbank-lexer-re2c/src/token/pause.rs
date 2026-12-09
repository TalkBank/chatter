//! Pause payload and full source extent issued together by the lexer.

use super::ByteRange;
use serde::Serialize;

/// A pause's payload text and complete extent, including both parentheses.
/// Only lexical admission constructs this value; parsing and lowering retain it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct PauseLexeme<'source> {
    text: &'source str,
    #[serde(skip)]
    extent: ByteRange,
}

impl<'source> PauseLexeme<'source> {
    pub(crate) const fn from_lexed(text: &'source str, start: usize, end: usize) -> Self {
        Self {
            text,
            extent: ByteRange::new(start, end),
        }
    }

    /// The original token payload (numeric content for a timed pause).
    #[must_use]
    pub const fn text(&self) -> &'source str {
        self.text
    }

    /// The full match from the same lexer step that selected the pause kind.
    #[must_use]
    pub const fn extent(&self) -> ByteRange {
        self.extent
    }
}
