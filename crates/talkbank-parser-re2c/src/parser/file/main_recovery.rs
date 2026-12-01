//! Recognize local main-tier faults without building replacement content.
//!
//! [`prepare_main_tier`] removes the occurrences the lexer already knows are
//! faults (a curly quote, a misplaced linker) and reports each. The
//! main-tier grammar reads what is left, and recovers any stretch it cannot
//! read itself (see `main_tier/unreadable.rs`): a damaged interposed event
//! such as `&*MOT::cafe` is one such stretch, kept with its bytes.

use crate::lexer::LexerSpan;
use crate::parser::classify::MainTierMark;
use crate::parser::located::NonEmptyRegion;
use crate::parser::whitespace::is_whitespace_token;
use crate::token::Token;
use std::borrow::Cow;
use talkbank_model::{DiagnosticLocation, ErrorCode, ErrorSink, ParseError};

enum LinePhase {
    InitialLinkers,
    Content,
    AfterTerminator,
}

enum MainTierFinding<'source> {
    CurlyQuote {
        spelling: &'source str,
        span: LexerSpan,
    },
    MisplacedLinker(LexerSpan),
}

impl MainTierFinding<'_> {
    fn report(self, errors: &impl ErrorSink) {
        let finding = match self {
            Self::CurlyQuote { spelling, span } => ParseError::new(
                ErrorCode::IllegalCurlyQuote,
                DiagnosticLocation::from_offsets(span.start, span.end),
                None,
                format!(
                    "Curly single quotation mark ({spelling}) is not a legal word \
                     character; CHAT requires the ASCII apostrophe (')"
                ),
            )
            .with_suggestion("Replace the curly single quote with the ASCII apostrophe (')"),
            Self::MisplacedLinker(span) => ParseError::new(
                ErrorCode::LinkerNotUtteranceInitial,
                DiagnosticLocation::from_offsets(span.start, span.end),
                None,
                "Linker must be utterance-initial; it links this utterance \
                 to the previous one and cannot follow content",
            )
            .with_suggestion("Move the linker to the start of the utterance, or remove it if no link is intended"),
        };
        errors.report(finding);
    }
}

/// The initial token slice stays borrowed until one of its own occurrences
/// is rejected. Only that transition creates a replacement token buffer.
struct MainTierTokens<'tokens, 'source> {
    original: &'tokens [Token<'source>],
    recovery: Option<RecoveredTokens<'source>>,
}

struct RecoveredTokens<'source> {
    retained: Vec<Token<'source>>,
    next: usize,
}

impl<'tokens, 'source> MainTierTokens<'tokens, 'source> {
    /// Leave out the one token at `index` and report why. Every finding
    /// is one token the lexer already marked, so nothing else is removed.
    fn reject(&mut self, index: usize, finding: MainTierFinding<'source>, errors: &impl ErrorSink) {
        let recovery = self.recovery.get_or_insert_with(|| RecoveredTokens {
            retained: Vec::with_capacity(self.original.len() - 1),
            next: 0,
        });
        recovery
            .retained
            .extend_from_slice(&self.original[recovery.next..index]);
        recovery.next = index + 1;
        finding.report(errors);
    }

    fn finish(self) -> Cow<'tokens, [Token<'source>]> {
        match self.recovery {
            None => Cow::Borrowed(self.original),
            Some(mut recovery) => {
                recovery
                    .retained
                    .extend_from_slice(&self.original[recovery.next..]);
                Cow::Owned(recovery.retained)
            }
        }
    }
}

/// Select the common clean path without allocating. A damaged line
/// reports its rejected occurrences while copying only the tokens that
/// can enter the grammar.
pub(super) fn prepare_main_tier<'tokens, 'source>(
    region: &NonEmptyRegion<'tokens, 'source>,
    errors: &impl ErrorSink,
) -> Cow<'tokens, [Token<'source>]> {
    let tokens = region.tokens();
    let mut phase = LinePhase::InitialLinkers;
    let mut prepared = MainTierTokens {
        original: tokens,
        recovery: None,
    };
    for (index, (token, span)) in region.located().enumerate() {
        // The head, the line ending and the grammar's whitespace (a space run
        // or a continuation, its one statement) neither end the initial
        // linkers nor are faults. A continuation once fell through to the
        // content arm, so `++` then `+<` on the next line was a misplaced
        // linker (E766) on re2c alone.
        if matches!(
            token,
            Token::Star(_) | Token::Speaker(_) | Token::TierSep(_) | Token::Newline(_)
        ) || is_whitespace_token(token)
        {
            continue;
        }

        let fault = match MainTierMark::of(token) {
            Some(MainTierMark::Linker(_)) if matches!(phase, LinePhase::Content) => {
                Some(MainTierFinding::MisplacedLinker(span))
            }
            Some(MainTierMark::Linker(_)) => None,
            Some(MainTierMark::Terminator(_)) => {
                phase = LinePhase::AfterTerminator;
                None
            }
            None => {
                if matches!(phase, LinePhase::InitialLinkers) {
                    phase = LinePhase::Content;
                }
                if let Token::IllegalCurlyQuote(spelling) = token {
                    Some(MainTierFinding::CurlyQuote { spelling, span })
                } else {
                    None
                }
            }
        };
        if let Some(finding) = fault {
            prepared.reject(index, finding, errors);
        }
    }
    prepared.finish()
}
