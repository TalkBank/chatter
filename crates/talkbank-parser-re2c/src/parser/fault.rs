//! The error the main-tier grammar refuses its input with: the place, in the
//! token slice it was given, where no production could go on.
//!
//! Chumsky's default error, `EmptyErr`, says only that a parse failed. That
//! was enough while a refused main tier was reported as one E321 over its
//! whole line, but recovery inside the tier needs to know where the refusal
//! happened, so the grammar carries a [`TokenFault`] instead.
//!
//! A fault's range counts TOKENS, not bytes: it indexes the token slice the
//! grammar parsed, which may be a filtered copy of the line's tokens (see
//! `file/main_recovery.rs`). Only the caller that owns that slice can turn
//! the range into source bytes, so this type does not offer to.

use chumsky::error::{Error, LabelError};
use chumsky::extra;
use chumsky::input::Input;
use chumsky::span::SimpleSpan;
use chumsky::util::MaybeRef;

/// Where the grammar refused its input, as a range of token indices.
///
/// Built only by chumsky (when a primitive finds a token it does not expect)
/// and by [`TokenFault::at`] in a `try_map` that refuses the value it was
/// handed, which passes the span chumsky gave it; there is no default, so
/// every refusal names its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TokenFault {
    tokens: SimpleSpan<usize>,
}

impl TokenFault {
    /// A refusal of the tokens at `tokens`.
    pub(crate) const fn at(tokens: SimpleSpan<usize>) -> Self {
        Self { tokens }
    }
}

/// The parser configuration every grammar that reports a [`TokenFault`]
/// uses: chumsky's default state and context with this error.
pub(crate) type Faulted = extra::Err<TokenFault>;

impl<'a, I: Input<'a, Span = SimpleSpan<usize>>> Error<'a, I> for TokenFault {
    /// Chumsky merges the errors of alternatives that failed at the same
    /// place. They name one place, so the first is kept, as `EmptyErr` and
    /// chumsky's own span-only error do.
    fn merge(self, _other: Self) -> Self {
        self
    }
}

impl<'a, I: Input<'a, Span = SimpleSpan<usize>>, L> LabelError<'a, I, L> for TokenFault {
    fn expected_found<E: IntoIterator<Item = L>>(
        _expected: E,
        _found: Option<MaybeRef<'a, I::Token>>,
        span: I::Span,
    ) -> Self {
        Self::at(span)
    }
}
