//! Characters CHAT forbids anywhere in a file, found BEFORE any parse.
//!
//! A control character is not a construct: it has no place in a header, a
//! main tier or a dependent tier, so the rule is lexical and is decided once
//! over the whole input rather than wherever a parser happens to notice it.
//! Until 2026-09-03 it was decided in two ERROR-node classifiers instead, which
//! meant a control character reached E315 only when tree-sitter failed to
//! parse around it: inside a word it surfaced as generic E316, and inside a
//! `%com` line or a header value, which parse as free text, it was silently
//! accepted. Deciding it here makes every position equal.
//!
//! What is permitted is the closed set CHAT itself uses: TAB (the tier
//! delimiter), LF and CR (line endings), U+0015 (the bullet delimiter), and
//! the two CA underline markers, which are the attribute pairs U+0002 U+0001
//! (begin) and U+0002 U+0002 (end) that the grammar tokenizes. CLAN's other
//! attribute pairs (italics, U+0002 U+0003 and U+0002 U+0004) are not CHAT and
//! are reported here character by character, as CLAN CHECK's error 102 and
//! error 86 do for theirs.

use crate::model::{ChatString, ChatWriter};
use crate::{ChatFile, ErrorSink};
use crate::{DiagnosticLocation, ErrorCode, ErrorContext, ParseError};

/// One forbidden character, located by byte offset in the input.
///
/// Built only by [`control_characters`], from the input itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ControlCharacter<'source> {
    source: &'source str,
    offset: usize,
    ch: char,
}

/// The single control characters CHAT uses as delimiters, and nothing else.
const fn permitted_alone(ch: char) -> bool {
    matches!(ch, '\t' | '\n' | '\r' | '\u{0015}')
}

/// The attribute lead byte and the two codes that make an underline marker
/// with it (`grammar.js`: `underline_begin`, `underline_end`).
const ATTRIBUTE_LEAD: char = '\u{0002}';
const fn underline_code(ch: char) -> bool {
    matches!(ch, '\u{0001}' | '\u{0002}')
}

enum ControlKind {
    Text,
    AttributeLead,
    Forbidden,
}

/// Shared scalar classification. The scanner decides whether an attribute
/// lead forms a complete underline pair with the following scalar.
fn control_kind(ch: char) -> ControlKind {
    if ch == ATTRIBUTE_LEAD {
        ControlKind::AttributeLead
    } else if ch.is_control() && !permitted_alone(ch) {
        ControlKind::Forbidden
    } else {
        ControlKind::Text
    }
}

/// Every control character in `input` that CHAT does not use, in order.
///
/// An underline pair is consumed as one unit, so neither of its characters
/// is reported; a lead byte followed by anything else is reported, and so
/// is whatever follows it, each at its own offset.
fn control_characters(input: &str) -> impl Iterator<Item = ControlCharacter<'_>> {
    let mut chars = input.char_indices().peekable();
    std::iter::from_fn(move || {
        loop {
            let (offset, ch) = chars.next()?;
            match control_kind(ch) {
                ControlKind::Text => continue,
                ControlKind::AttributeLead
                    if chars.peek().is_some_and(|&(_, code)| underline_code(code)) =>
                {
                    chars.next();
                    continue;
                }
                ControlKind::AttributeLead | ControlKind::Forbidden => {}
            }
            return Some(ControlCharacter {
                source: input,
                offset,
                ch,
            });
        }
    })
}

impl ControlCharacter<'_> {
    /// The E315 diagnostic for this character, spanning exactly it.
    fn into_diagnostic(self) -> ParseError {
        let end = self.offset + self.ch.len_utf8();
        ParseError::new(
            ErrorCode::InvalidControlCharacter,
            DiagnosticLocation::from_offsets(self.offset, end),
            ErrorContext::new(self.source, crate::Span::new(self.offset, end), ""),
            format!(
                "Control character U+{:04X} is not a permitted CHAT delimiter or underline marker",
                self.ch as u32
            ),
        )
        .with_suggestion("Remove it, or replace it with the Unicode character that was meant")
    }
}

impl ControlCharacter<'_> {
    /// The E315 diagnostic for a character in the text a model with no
    /// source writes: unlocated, since an offset into that text names no
    /// position in anything the reader holds, with the written text as
    /// context.
    fn into_written_diagnostic(self) -> ParseError {
        let end = self.offset + self.ch.len_utf8();
        ParseError::new(
            ErrorCode::InvalidControlCharacter,
            DiagnosticLocation::Unlocated,
            ErrorContext::new(self.source, crate::Span::new(self.offset, end), ""),
            format!(
                "Control character U+{:04X} is not a permitted CHAT delimiter or underline \
                 marker (in the text this model writes)",
                self.ch as u32
            ),
        )
        .with_suggestion("Remove it, or replace it with the Unicode character that was meant")
    }
}

/// Inspect the writer's output without keeping it. An underline prefix at
/// the end of one write waits for the first scalar of the following write.
enum ControlWriter {
    Complete,
    AwaitingUnderlineCode,
}

impl ControlWriter {
    fn finish(self) -> Result<(), ForbiddenControls> {
        match self {
            Self::Complete => Ok(()),
            Self::AwaitingUnderlineCode => Err(ForbiddenControls),
        }
    }
}

impl ChatWriter for ControlWriter {
    type Error = ForbiddenControls;

    fn write_str(&mut self, mut text: &str) -> Result<(), Self::Error> {
        if matches!(self, Self::AwaitingUnderlineCode) {
            let mut following = text.chars();
            let Some(code) = following.next() else {
                return Ok(());
            };
            if !underline_code(code) {
                return Err(ForbiddenControls);
            }
            text = following.as_str();
        }
        *self = match control_characters(text).next() {
            None => Self::Complete,
            Some(issue)
                if issue.ch == ATTRIBUTE_LEAD
                    && issue.offset + ATTRIBUTE_LEAD.len_utf8() == text.len() =>
            {
                Self::AwaitingUnderlineCode
            }
            Some(_) => return Err(ForbiddenControls),
        };
        Ok(())
    }

    fn write_char(&mut self, value: char) -> Result<(), Self::Error> {
        *self = match self {
            Self::AwaitingUnderlineCode if underline_code(value) => Self::Complete,
            Self::AwaitingUnderlineCode => return Err(ForbiddenControls),
            Self::Complete => match control_kind(value) {
                ControlKind::Text => Self::Complete,
                ControlKind::AttributeLead => Self::AwaitingUnderlineCode,
                ControlKind::Forbidden => return Err(ForbiddenControls),
            },
        };
        Ok(())
    }
}

/// Report every forbidden control character in the CHAT a detached model
/// writes. Valid output is inspected without allocating a file-sized string.
/// Only refused models need the complete rendered bytes for diagnostic
/// context. The same scalar policy decides both paths.
pub(crate) fn report_written_control_characters(file: &ChatFile, errors: &impl ErrorSink) {
    let mut inspector = ControlWriter::Complete;
    if file
        .write_lines(&mut inspector)
        .and_then(|()| inspector.finish())
        .is_err()
    {
        let written = ChatString::render(|writer| file.write_lines(writer));
        for character in control_characters(&written) {
            errors.report(character.into_written_diagnostic());
        }
    }
}

/// Source text admitted by the shared CHAT control-character policy.
#[must_use]
pub struct ControlAdmittedText<'source>(&'source str);

/// One or more forbidden controls were reported to the supplied sink.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ForbiddenControls;

impl<'source> ControlAdmittedText<'source> {
    /// Inspect the exact source once, reporting every forbidden control.
    ///
    /// # Errors
    /// Returns `ForbiddenControls` after reporting the offending bytes.
    pub fn admit(input: &'source str, errors: &impl ErrorSink) -> Result<Self, ForbiddenControls> {
        let mut found = control_characters(input);
        let Some(first) = found.next() else {
            return Ok(Self(input));
        };
        errors.report(first.into_diagnostic());
        for character in found {
            errors.report(character.into_diagnostic());
        }
        Err(ForbiddenControls)
    }

    /// The source that passed the lexical admission.
    #[must_use]
    pub const fn text(self) -> &'source str {
        self.0
    }
}

/// Report every forbidden control character in `input` to `errors`.
pub fn report_control_characters(input: &str, errors: &impl ErrorSink) {
    let _ = ControlAdmittedText::admit(input, errors);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ErrorCollector;

    /// Guards: The shared control policy accepts whole permitted markers and reports all forbidden bytes.
    /// Kind: boundary
    /// Not a type: A carried attribute lead binds writes at segment edges.
    ///   Actual Unicode values determine whether the next write completes the
    ///   pair, leaves it pending, or refuses. Source offsets remain observable.
    /// State: none
    /// Concurrency: none
    #[test]
    fn control_admission_preserves_markers_and_reports_exact_bytes()
    -> Result<(), Box<dyn std::error::Error>> {
        let errors = ErrorCollector::new();
        for input in ["", "\t\r\n", "\u{15}0_10\u{15}", "\u{2}\u{1}café\u{2}\u{2}"] {
            // CHAT delimiters and whole underline markers are allowed.
            let _admitted = ControlAdmittedText::admit(input, &errors)
                .map_err(|ForbiddenControls| format!("{input:?} was refused"))?;
        }
        assert!(errors.is_empty());

        // An unmatched attribute lead does not consume its following byte.
        let source = "café\u{2}\u{3}\0\u{7}\u{7f}";
        assert!(ControlAdmittedText::admit(source, &errors).is_err());
        let actual: Vec<_> = errors
            .into_vec()
            .into_iter()
            .map(|error| (error.code, error.location.span()))
            .collect();
        let expected: Vec<_> = (5..10)
            .map(|start| {
                (
                    ErrorCode::InvalidControlCharacter,
                    Some(crate::Span::new(start, start + 1)),
                )
            })
            .collect();
        assert_eq!(actual, expected);

        for (text, passes) in [
            ("α\u{2}\u{1}café\u{2}\u{2}", true),
            ("α\u{2}\u{3}café", false),
            ("α\u{2}\u{1}café\u{2}", false),
            ("α\u{2}\u{2}\u{1}café", false),
        ] {
            for end in text.char_indices().map(|(at, _)| at).chain([text.len()]) {
                let (left, right) = text.split_at(end);
                let mut writer = ControlWriter::Complete;
                let result = writer
                    .write_str(left)
                    .and_then(|()| writer.write_str(""))
                    .and_then(|()| writer.write_str(right))
                    .and_then(|()| writer.finish());
                assert_eq!(result.is_ok(), passes, "{text:?} divided at {end}");
            }
            let mut writer = ControlWriter::Complete;
            let result = text
                .chars()
                .try_for_each(|value| writer.write_char(value))
                .and_then(|()| writer.finish());
            assert_eq!(result.is_ok(), passes, "{text:?} divided into scalars");
        }
        Ok(())
    }
}
