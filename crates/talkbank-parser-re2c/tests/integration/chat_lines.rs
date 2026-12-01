//! CHAT logical line iterator.
//!
//! In CHAT, a "logical line" starts with `@`, `*`, or `%` and includes
//! all subsequent continuation lines (physical lines starting with `\t`).
//!
//! ```text
//! @Comment:\tThis is a long comment    ← logical line start
//! \tthat continues here                ← continuation (part of same logical line)
//! \tand here                           ← continuation
//! *CHI:\thello .                       ← next logical line
//! ```
//!
//! This module provides [`ChatLines`], an iterator that yields complete
//! logical lines with their byte offsets. It handles `\n`, `\r\n`
//! and lone `\r` line endings. This helper belongs to fixture investigations;
//! the production parser uses its lexer-owned line regions.
//!
/// A single CHAT logical line with its position in the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatLine<'a> {
    /// The full text of the logical line, including continuations
    /// and the trailing newline(s).
    text: &'a str,

    /// Byte offset of the start of this line in the source.
    offset: usize,
}

impl<'a> ChatLine<'a> {
    pub(super) const fn text(&self) -> &'a str {
        self.text
    }

    pub(super) const fn offset(&self) -> usize {
        self.offset
    }

    /// Presentation classification, derived from the retained original text.
    pub(super) const fn kind(&self) -> ChatLineKind {
        match self.text.as_bytes().first() {
            Some(b'@') => ChatLineKind::Header,
            Some(b'*') => ChatLineKind::MainTier,
            Some(b'%') => ChatLineKind::DependentTier,
            Some(b'\r' | b'\n') => ChatLineKind::Blank,
            _ => ChatLineKind::Other,
        }
    }
}

/// What kind of CHAT line this is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatLineKind {
    /// Header line starting with `@`
    Header,
    /// Main tier line starting with `*`
    MainTier,
    /// Dependent tier line starting with `%`
    DependentTier,
    /// Line starting with a line ending (stray whitespace is Other)
    Blank,
    /// Unrecognized line, including a stray whitespace-prefixed continuation.
    Other,
}

/// Iterator over CHAT logical lines in a source string.
///
/// Each yielded [`ChatLine`] includes all continuation lines
/// (physical lines starting with `\t`) that follow the initial line.
pub struct ChatLines<'a> {
    source: &'a str,
    pos: usize,
}

impl<'a> ChatLines<'a> {
    /// Create a new iterator over CHAT logical lines.
    pub const fn new(source: &'a str) -> Self {
        Self { source, pos: 0 }
    }
}

impl<'a> Iterator for ChatLines<'a> {
    type Item = ChatLine<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.pos >= self.source.len() {
            return None;
        }

        let start = self.pos;
        let bytes = self.source.as_bytes();

        // Advance past the first physical line
        self.advance_past_newline();

        // Consume continuation lines (physical lines starting with \t)
        while self.pos < self.source.len() && bytes[self.pos] == b'\t' {
            self.advance_past_newline();
        }

        let text = &self.source[start..self.pos];
        Some(ChatLine {
            text,
            offset: start,
        })
    }
}

impl ChatLines<'_> {
    /// Advance past the current physical line (to after the newline).
    const fn advance_past_newline(&mut self) {
        let bytes = self.source.as_bytes();
        while self.pos < bytes.len() {
            if bytes[self.pos] == b'\n' {
                self.pos += 1;
                return;
            }
            if bytes[self.pos] == b'\r' {
                self.pos += 1;
                if self.pos < bytes.len() && bytes[self.pos] == b'\n' {
                    self.pos += 1;
                }
                return;
            }
            self.pos += 1;
        }
        // Reached end of input without newline (last line without trailing newline)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards: Logical lines exactly partition the reference source in every supported transport.
    /// Kind: boundary
    /// Not a type: `ChatLine` privately pairs a source borrow with its completed offset and the
    ///   iterator alone issues complete logical-line slices. Actual tab continuations LF CRLF CR
    ///   and UTF-8 source bytes determine iterator boundaries and full coverage.
    /// State: none
    /// Concurrency: none
    #[test]
    fn reference_lines_partition_original_source_in_each_transport() {
        let reference =
            include_str!("../../../../corpus/reference/core/multiline-continuation.cha");
        for ending in ["\n", "\r\n", "\r"] {
            let source = reference.replace('\n', ending);
            let lines: Vec<_> = ChatLines::new(&source).collect();
            assert!(
                lines
                    .iter()
                    .any(|line| line.text().contains(&format!("{ending}\t")))
            );
            let mut consumed = 0;
            for line in &lines {
                assert_eq!(line.offset(), consumed);
                assert!(!line.text().is_empty());
                let end = consumed + line.text().len();
                assert_eq!(&source[consumed..end], line.text());
                consumed = end;
            }
            assert_eq!(consumed, source.len());
            assert_eq!(lines.iter().map(ChatLine::text).collect::<String>(), source);
        }
    }

    /// Guards: Basic logical lines retain their header and speech classifications.
    /// Kind: boundary
    /// Not a type: `ChatLine` privately pairs a source borrow with its completed offset and the
    ///   iterator alone issues complete logical-line slices. The four exact UTF8 Begin CHI End
    ///   lines exercise prefix-based presentation policy.
    /// State: none
    /// Concurrency: none
    #[test]
    fn simple_lines() {
        let input = "@UTF8\n@Begin\n*CHI:\thello .\n@End\n";
        let lines: Vec<_> = ChatLines::new(input).collect();
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0].kind(), ChatLineKind::Header);
        assert_eq!(lines[0].text(), "@UTF8\n");
        assert_eq!(lines[2].kind(), ChatLineKind::MainTier);
        assert_eq!(lines[2].text(), "*CHI:\thello .\n");
    }

    /// Guards: Multiple tabbed physical lines remain attached to their initiating header.
    /// Kind: boundary
    /// Not a type: `ChatLine` privately pairs a source borrow with its completed offset and the
    ///   iterator alone issues complete logical-line slices. Two explicit continuation lines must
    ///   produce one retained comment slice and one speech slice.
    /// State: none
    /// Concurrency: none
    #[test]
    fn continuation_lines() {
        let input = "@Comment:\tlong\n\tcontinued\n\tmore\n*CHI:\thello .\n";
        let lines: Vec<_> = ChatLines::new(input).collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text(), "@Comment:\tlong\n\tcontinued\n\tmore\n");
        assert_eq!(lines[0].kind(), ChatLineKind::Header);
        assert_eq!(lines[1].text(), "*CHI:\thello .\n");
    }

    /// Guards: MOR and GRA logical lines retain dependent-tier classification.
    /// Kind: boundary
    /// Not a type: `ChatLine` privately pairs a source borrow with its completed offset and the
    ///   iterator alone issues complete logical-line slices. Percent-prefixed source bytes
    ///   determine classification independently of model parsing.
    /// State: none
    /// Concurrency: none
    #[test]
    fn dependent_tiers() {
        let input = "*CHI:\thello .\n%mor:\tpro|I .\n%gra:\t1|0|ROOT .\n";
        let lines: Vec<_> = ChatLines::new(input).collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[1].kind(), ChatLineKind::DependentTier);
        assert_eq!(lines[2].kind(), ChatLineKind::DependentTier);
    }

    /// Guards: An actual empty physical line retains blank classification.
    /// Kind: boundary
    /// Not a type: `ChatLine` privately pairs a source borrow with its completed offset and the
    ///   iterator alone issues complete logical-line slices. The double-LF gap must yield a
    ///   distinct blank slice.
    /// State: none
    /// Concurrency: none
    #[test]
    fn blank_lines() {
        let input = "@UTF8\n\n*CHI:\thello .\n";
        let lines: Vec<_> = ChatLines::new(input).collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[1].kind(), ChatLineKind::Blank);
    }

    /// Guards: A final unterminated physical line is retained completely.
    /// Kind: boundary
    /// Not a type: `ChatLine` privately pairs a source borrow with its completed offset and the
    ///   iterator alone issues complete logical-line slices. The End bytes without a newline
    ///   exercise the native iterator tail boundary.
    /// State: none
    /// Concurrency: none
    #[test]
    fn no_trailing_newline() {
        let input = "@UTF8\n@End";
        let lines: Vec<_> = ChatLines::new(input).collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[1].text(), "@End");
    }

    /// Guards: Unsupported leading source retains its own tabbed continuations.
    /// Kind: boundary
    /// Not a type: `ChatLine` privately pairs a source borrow with its completed offset and the
    ///   iterator alone issues complete logical-line slices. GARBAGE and continued garbage bytes
    ///   must remain one explicit Other slice.
    /// State: none
    /// Concurrency: none
    #[test]
    fn erroneous_line_absorbs_continuations() {
        let input = "GARBAGE\n\tcontinued garbage\n*CHI:\thello .\n";
        let lines: Vec<_> = ChatLines::new(input).collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].kind(), ChatLineKind::Other);
        assert_eq!(lines[0].text(), "GARBAGE\n\tcontinued garbage\n");
        assert_eq!(lines[1].kind(), ChatLineKind::MainTier);
    }

    /// Guards: Tabbed MOR content remains in its original dependent logical line.
    /// Kind: boundary
    /// Not a type: `ChatLine` privately pairs a source borrow with its completed offset and the
    ///   iterator alone issues complete logical-line slices. The actual pronoun and verb
    ///   continuation bytes must stop at the following MOT line.
    /// State: none
    /// Concurrency: none
    #[test]
    fn mor_with_continuation() {
        let input = "%mor:\tpro|I\n\tv|want .\n*MOT:\thi .\n";
        let lines: Vec<_> = ChatLines::new(input).collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text(), "%mor:\tpro|I\n\tv|want .\n");
        assert_eq!(lines[0].kind(), ChatLineKind::DependentTier);
    }
}
