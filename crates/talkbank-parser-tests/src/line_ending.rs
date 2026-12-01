//! Line endings for tests that check an input is judged the same however
//! its lines end: one definition of a line break, shared by every reader.
//!
//! An example authored with CRLF or lone-CR endings (one whose rule is
//! about line endings) is re-ended from its own lines, never given a second
//! carriage return before each break, which replacing `\n` alone would do.

use std::borrow::Cow;

/// `source` with every line break, whichever it is (CRLF, CR or LF), written
/// as `ending`.
#[must_use]
pub fn re_ended(source: &str, ending: &str) -> String {
    source
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\n', ending)
}

/// A file transport variant; the authored bytes are their own variant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineEnding {
    /// The file's bytes as authored.
    Authored,
    /// Every line break as CRLF.
    CrLf,
    /// Every line break as a lone CR.
    Cr,
}

impl LineEnding {
    /// Every variant, the authored bytes first.
    pub const ALL: [Self; 3] = [Self::Authored, Self::CrLf, Self::Cr];

    /// `text` in this variant.
    #[must_use]
    pub fn apply(self, text: &str) -> Cow<'_, str> {
        match self {
            Self::Authored => Cow::Borrowed(text),
            Self::CrLf => Cow::Owned(re_ended(text, "\r\n")),
            Self::Cr => Cow::Owned(re_ended(text, "\r")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LineEnding;

    /// Guards: transport conversion preserves UTF-8 content and empty lines across LF, CRLF and CR.
    /// Kind: wire
    /// Not a type: transport variants are closed while exact replacement behavior on incoming bytes remains dynamic.
    /// State: in-memory strings only, with no filesystem or process effects.
    /// Concurrency: none, each converted string has local ownership.
    #[test]
    fn transport_variants_preserve_content_and_empty_lines() {
        let text = "é\r\n\r\n二\rx\ny";
        assert_eq!(LineEnding::Authored.apply(text), text);
        assert_eq!(LineEnding::CrLf.apply(text), "é\r\n\r\n二\r\nx\r\ny");
        assert_eq!(LineEnding::Cr.apply(text), "é\r\r二\rx\ry");
        for ending in LineEnding::ALL {
            assert_eq!(ending.apply(""), "");
        }
        assert_eq!(LineEnding::CrLf.apply("x\n"), "x\r\n");
        assert_eq!(LineEnding::Cr.apply("x\n"), "x\r");
    }
}
