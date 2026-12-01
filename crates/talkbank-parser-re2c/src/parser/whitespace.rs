//! The whitespace vocabulary of the native parser, named after grammar.js.
//!
//! Every place the grammar has `whitespaces` is a decision between two
//! positions, and these combinators are the only way to write either:
//!
//! - [`ws`]: optional padding, where the grammar allows whitespace but does
//!   not require it (`optional($.whitespaces)`).
//! - [`required_ws`]: the grammar's `$.whitespaces`, at least one space, tab
//!   or continuation.
//!
//! and the two list shapes built from them:
//!
//! - [`ws_separated`]: `item (whitespaces item)*`, as `pho_groups` has it.
//! - [`ws_terminated`]: `(item whitespaces)*`, as `linkers` and
//!   `wor_tier_body` have it.
//!
//! The same-verdict backend mandate (an error on one backend needs one on the other)
//! fails exactly when re2c writes [`ws`] where the grammar requires
//! whitespace, which is how a glued `name,audio` or `‹a b›c` used to pass.
//! Choosing a shape here instead of chaining `ws()` by hand keeps each
//! position a visible decision.
//!
//! Every combinator is generic over the parser configuration `E`, so the
//! main-tier grammar (which reports a positioned
//! [`TokenFault`](super::fault::TokenFault)) and the header and
//! dependent-tier grammars (still on chumsky's default) share one statement
//! of each position. None of them refuses a value, so none builds an error.

use chumsky::extra::ParserExtra;
use chumsky::prelude::*;

use super::Tokens;
use crate::token::Token;

/// Whether `token` is the grammar's whitespace: a space run or a
/// continuation. The one statement of that set, read by the combinators
/// below and by the `%mor` diagnosis that splits a body into items.
#[allow(
    clippy::wildcard_enum_match_arm,
    reason = "whitespace is these two tokens; every other token is not"
)]
pub(super) const fn is_whitespace_token(token: &Token<'_>) -> bool {
    matches!(token, Token::Whitespace(_) | Token::Continuation(_))
}

fn whitespace_token<'tokens, 'a: 'tokens, E: ParserExtra<'tokens, Tokens<'tokens, 'a>>>()
-> impl Parser<'tokens, Tokens<'tokens, 'a>, (), E> + Clone {
    any().filter(is_whitespace_token).ignored()
}

/// Optional padding: zero or more spaces, tabs or continuations.
pub(super) fn ws<'tokens, 'a: 'tokens, E: ParserExtra<'tokens, Tokens<'tokens, 'a>>>()
-> impl Parser<'tokens, Tokens<'tokens, 'a>, (), E> + Clone {
    whitespace_token().repeated().ignored()
}

/// Required whitespace: the grammar's `$.whitespaces`.
pub(super) fn required_ws<'tokens, 'a: 'tokens, E: ParserExtra<'tokens, Tokens<'tokens, 'a>>>()
-> impl Parser<'tokens, Tokens<'tokens, 'a>, (), E> + Clone {
    whitespace_token().repeated().at_least(1).ignored()
}

/// `item (whitespaces item)*`, possibly empty: items that cannot touch.
pub(super) fn ws_separated<
    'tokens,
    'a: 'tokens,
    T,
    E: ParserExtra<'tokens, Tokens<'tokens, 'a>>,
>(
    item: impl Parser<'tokens, Tokens<'tokens, 'a>, T, E> + Clone,
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, Vec<T>, E> + Clone {
    item.separated_by(required_ws()).collect::<Vec<_>>()
}

/// `item (whitespaces item)*` with at least one item, as its first item
/// and the rest, so a nonempty collection is built from the proof.
pub(super) fn ws_separated_nonempty<
    'tokens,
    'a: 'tokens,
    T,
    E: ParserExtra<'tokens, Tokens<'tokens, 'a>>,
>(
    item: impl Parser<'tokens, Tokens<'tokens, 'a>, T, E> + Clone,
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, (T, Vec<T>), E> + Clone {
    item.clone().then(
        required_ws()
            .ignore_then(item)
            .repeated()
            .collect::<Vec<_>>(),
    )
}

/// `(item whitespaces)*`: each item is followed by required whitespace.
pub(super) fn ws_terminated<
    'tokens,
    'a: 'tokens,
    T,
    E: ParserExtra<'tokens, Tokens<'tokens, 'a>>,
>(
    item: impl Parser<'tokens, Tokens<'tokens, 'a>, T, E> + Clone,
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, Vec<T>, E> + Clone {
    item.then_ignore(required_ws())
        .repeated()
        .collect::<Vec<_>>()
}
