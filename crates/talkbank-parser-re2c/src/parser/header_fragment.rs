//! Admit a whole logical header before converting its recovered AST.

use crate::ast::{Line, LocatedHeader};
use crate::token::Token;
use talkbank_model::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError};

/// Only admission can produce a header accounting for the complete fragment.
pub(crate) struct HeaderFragment<'source> {
    header: Box<LocatedHeader<'source>>,
}

impl<'source> HeaderFragment<'source> {
    pub(crate) fn parse(input: &'source str, errors: &impl ErrorSink) -> Option<Self> {
        // One line and at most one line ending, as on the other backend: a
        // blank line after the header is refused before anything is lexed.
        if talkbank_model::FragmentLine::of(input).is_none() {
            return Self::reject(input, errors);
        }
        // The whole-file reading's diagnostics belong to the caller only when
        // the input is one header: an input of another shape (whitespace
        // before the `@`, a second line) is refused for its shape alone, as
        // the other backend's coverage check refuses it, with no diagnostic
        // about a line the caller did not mean as one.
        let found = talkbank_model::ErrorCollector::new();
        let Some(lexed) = super::entry_points::lex_file_source(input, &found).into_option() else {
            errors.report_all(found.into_vec());
            return None;
        };
        // Continuations are lexer tokens within a logical header, not line ends.
        // Inspect the original suffix after a logical newline, so even an
        // unsupported trailing line (which file recovery could drop) is refused.
        if let Some((_, span)) = lexed
            .located()
            .find(|(token, _)| matches!(token, Token::Newline(_)))
            && !input[span.end..].is_empty()
        {
            return Self::reject(input, errors);
        }
        let parsed = super::file::parse_file_with_errors(&lexed, &found);
        let mut lines = parsed.into_lines().into_iter();
        match (lines.next(), lines.next()) {
            (Some(Line::Header(header)), None) => {
                errors.report_all(found.into_vec());
                Some(Self { header })
            }
            _ => Self::reject(input, errors),
        }
    }

    pub(crate) fn lower(self) -> talkbank_model::model::Header {
        self.header.into_parts().1
    }

    fn reject(input: &str, errors: &impl ErrorSink) -> Option<Self> {
        errors.report(ParseError::new(
            ErrorCode::TierValidationError,
            DiagnosticLocation::from_offsets(0, input.len()),
            ErrorContext::new(input, talkbank_model::Span::new(0, input.len()), "header"),
            "Expected exactly one complete header fragment",
        ));
        None
    }
}
