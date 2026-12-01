//! Iterator-owned progress through one immutable lexer run.

use std::iter::{Cloned, Enumerate, Peekable, Zip};
use std::slice::Iter;

use super::LexedSource;
use crate::{lexer::LexerSpan, token::Token};

/// The one line ending a continuation token begins with: a continuation is
/// exactly one ending (CRLF, LF or CR) and then its tab.
pub(crate) fn continuation_ending(continuation: &str) -> &str {
    match continuation.strip_prefix("\r\n") {
        Some(_) => &continuation[..2],
        None => &continuation[..1],
    }
}

type LocatedIter<'tokens, 'source> =
    Enumerate<Zip<Iter<'tokens, Token<'source>>, Cloned<Iter<'tokens, LexerSpan>>>>;

/// An observed token, its position and byte span from the same lexer owner.
/// A caller cannot request an out-of-bounds token or substitute its source.
pub(crate) struct CursorToken<'tokens, 'source> {
    source: &'source str,
    index: usize,
    token: &'tokens Token<'source>,
    span: LexerSpan,
}

impl<'tokens, 'source> CursorToken<'tokens, 'source> {
    pub(crate) const fn index(&self) -> usize {
        self.index
    }
    pub(crate) const fn token(&self) -> &'tokens Token<'source> {
        self.token
    }
    pub(crate) fn span(&self) -> LexerSpan {
        self.span.clone()
    }

    /// Report the line ending this token opens with as a blank line (E747)
    /// and return its range, when the token opens at a line start. `ending`
    /// is that line ending as the token holds it: a newline token's whole
    /// text, or the ending a continuation begins with
    /// ([`continuation_ending`]), whose tab-led line is refused on its own.
    /// A newline left behind after nonempty-line recovery is not blank, and
    /// is neither reported nor returned.
    pub(crate) fn refuse_blank_line(
        &self,
        ending: &str,
        errors: &impl talkbank_model::ErrorSink,
    ) -> Option<std::ops::Range<usize>> {
        let line = self.span.start..self.span.start + ending.len();
        // The model's one owner of where a line opens (never between the CR
        // and LF of a CRLF), shared with Tree-sitter.
        let blank = talkbank_model::LineStart::of(self.source, line.start).is_some();
        blank.then(|| {
            errors.report(talkbank_model::ParseError::new(
                talkbank_model::ErrorCode::BlankLineNotAllowed,
                talkbank_model::DiagnosticLocation::from_offsets(line.start, line.end),
                None,
                "Blank lines are not allowed",
            ));
            line
        })
    }
}

/// Progress is the remaining iterator, never a caller-writable integer.
/// End-of-input is ordinary absence; peeking never indexes a token vector.
pub(crate) struct TokenCursor<'tokens, 'source> {
    owner: &'tokens LexedSource<'source>,
    remaining: Peekable<LocatedIter<'tokens, 'source>>,
}

impl<'tokens, 'source> TokenCursor<'tokens, 'source> {
    pub(super) fn new(owner: &'tokens LexedSource<'source>) -> Self {
        Self {
            owner,
            remaining: owner
                .tokens
                .iter()
                .zip(owner.ranges.spans().iter().cloned())
                .enumerate()
                .peekable(),
        }
    }

    pub(crate) const fn owner(&self) -> &'tokens LexedSource<'source> {
        self.owner
    }

    pub(crate) fn position(&self) -> usize {
        self.owner.tokens.len() - self.remaining.len()
    }

    pub(crate) fn is_finished(&self) -> bool {
        self.remaining.len() == 0
    }

    pub(crate) fn peek(&mut self) -> Option<CursorToken<'tokens, 'source>> {
        self.remaining
            .peek()
            .map(|(index, (token, span))| CursorToken {
                source: self.owner.source(),
                index: *index,
                token,
                span: span.clone(),
            })
    }

    pub(crate) fn advance(&mut self) {
        let _ = self.remaining.next();
    }

    /// Inspect the end of the current logical line without consuming it.
    pub(crate) fn line_end_position(&self) -> usize {
        self.position()
            + self
                .remaining
                .clone()
                .take_while(|(_, (token, _))| !matches!(token, Token::Newline(_)))
                .count()
    }

    pub(crate) fn skip_to_newline(&mut self) {
        while self
            .remaining
            .next_if(|(_, (token, _))| !matches!(token, Token::Newline(_)))
            .is_some()
        {}
    }

    pub(crate) fn take_newline(&mut self) -> Option<LexerSpan> {
        self.remaining
            .next_if(|(_, (token, _))| matches!(token, Token::Newline(_)))
            .map(|(_, (_, span))| span)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards: cursor observations preserve position and source association through repeated peeks and exhaustion.
    /// Kind: contract
    /// Not a type: the cursor owns its iterator while the runtime sequence of peek, advance and newline operations determines observations.
    /// State: [re2c-compiled-in-inputs]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn peeking_preserves_position_and_exhaustion_cannot_advance_past_input()
    -> Result<(), Box<dyn std::error::Error>> {
        let source = include_str!("../../../../../corpus/reference/content/words-prosody.cha");
        let owner = LexedSource::new(source, crate::lexer::COND_INITIAL)?;
        let mut cursor = owner.cursor();
        assert!(
            cursor.take_newline().is_none(),
            "initial header is not a newline"
        );
        for (index, (token, span)) in owner.located().enumerate() {
            for _ in 0..2 {
                let current = cursor
                    .peek()
                    .ok_or("expected a remaining reference token")?;
                assert_eq!(current.index(), index);
                assert_eq!(cursor.position(), index);
                assert_eq!(current.token(), token);
                assert_eq!(
                    (current.span.start, current.span.end),
                    (span.start, span.end)
                );
                assert!(std::ptr::eq(current.source, source));
            }
            cursor.advance();
        }
        let end = owner.tokens().len();
        assert!(cursor.is_finished());
        assert_eq!(cursor.position(), end);
        for _ in 0..2 {
            assert!(cursor.peek().is_none());
            assert!(cursor.take_newline().is_none());
            cursor.skip_to_newline();
            cursor.advance();
            assert_eq!(cursor.position(), end);
            assert_eq!(cursor.line_end_position(), end);
        }
        Ok(())
    }
}
