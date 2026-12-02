//! Chumsky parser combinators for main tier content parsing.
//!
//! This is the critical module: it replaces the hand-written `parse_contents_until`,
//! `parse_rich_word_with_annotations`, `parse_group`, `parse_quotation`, and related
//! functions with declarative chumsky combinators.
//!
//! The contents parser is recursive (groups contain contents which contain groups).
//!
//! The grammar is split by layer, each layer reading only the ones below it:
//!
//! - `annotation`: the bracketed codes after an item and their gaps;
//! - `word`: a word with its markers and annotations, and the word entry
//!   points;
//! - `atoms`: every other single item (pauses, separators, markers,
//!   events, bullets);
//! - `contents`: the recursive item sequence, with groups and quotations;
//! - `unreadable`: the recovery production for a stretch no item reads;
//! - this module: the tier body (linkers, language precode, terminator,
//!   postcodes) and the whole main tier.
//!
//! Each layer module opens with `use super::*`, so the imports below and the
//! layers' own items (re-exported here) are in scope throughout.

use chumsky::prelude::*;
use talkbank_model::model::NonEmptyVec;
use talkbank_model::model::OverlapPointKind;

use crate::ast::*;
use crate::source_text::SourceText;
use crate::token::Token;

use super::classify::{MainTierMark, token_to_parsed_annotation};
use super::dependent_tiers::opt_newline;
use super::whitespace::{required_ws, ws, ws_terminated};
use super::word_body::parse_word_body;
use crate::ast::chain::BaseAnnotation;

/// Chumsky input type.
use super::Tokens;

mod annotation;
mod atoms;
mod contents;
mod unreadable;
mod word;
use super::fault::{Faulted, TokenFault};
use annotation::*;
use atoms::*;
pub(crate) use contents::contents_parser;
use word::*;
pub(crate) use word::{rich_word, standalone_word};

/// Admit a source-located shared terminator at the grammar boundary.
pub(super) fn terminator<'tokens, 'a: 'tokens>(
    source: SourceText<'a>,
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, talkbank_model::Terminator, Faulted> + Clone {
    any().try_map(move |token: Token<'a>, span| {
        crate::convert::token_to_terminator(&token, source).ok_or(TokenFault::at(span))
    })
}

/// Postcodes after content with no terminator. Content items already
/// consume their trailing whitespace, so none is required here.
fn postcodes<'tokens, 'a: 'tokens>()
-> impl Parser<'tokens, Tokens<'tokens, 'a>, Vec<crate::token::PostcodeToken<'a>>, Faulted> + Clone
{
    select! { Token::Postcode(postcode) => postcode }
        .padded_by(ws())
        .repeated()
        .collect::<Vec<_>>()
}

/// Postcodes after a terminator: each needs whitespace before it
/// (grammar.js `final_codes`; CLAN CHECK 161), so `?[+ bch]` is refused.
fn postcodes_after_terminator<'tokens, 'a: 'tokens>()
-> impl Parser<'tokens, Tokens<'tokens, 'a>, Vec<crate::token::PostcodeToken<'a>>, Faulted> + Clone
{
    required_ws()
        .ignore_then(select! { Token::Postcode(postcode) => postcode })
        .repeated()
        .collect::<Vec<_>>()
}

/// Parse linkers: repeat(linker whitespaces). The grammar requires
/// whitespace after each linker, so `+"please` is not a linker here.
fn linkers<'tokens, 'a: 'tokens>(
    source: SourceText<'a>,
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, Vec<talkbank_model::Linker>, Faulted> + Clone {
    ws_terminated(any().try_map(move |tok: Token<'a>, span| {
        let Some(MainTierMark::Linker(kind)) = MainTierMark::of(&tok) else {
            return Err(TokenFault::at(span));
        };
        Ok(talkbank_model::Linker::new(
            crate::convert::locate(source, tok.text()),
            kind,
        ))
    }))
}

/// A language precode as a tier opens with it: grammar.js
/// `optional(seq(langcode, whitespaces))`, so `[- zho]word` is not one. The
/// main tier and %wor both use this; neither restates the space.
pub(super) fn spaced_language_precode<'tokens, 'a: 'tokens>(
    source: SourceText<'a>,
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, talkbank_model::LanguagePrecode, Faulted> + Clone {
    language_precode(source).then_ignore(required_ws())
}

/// Admit the shared language value and its original precode location together.
/// Both main and WOR tiers consume this transition; lowering never retries it.
pub(super) fn language_precode<'tokens, 'a: 'tokens>(
    source: SourceText<'a>,
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, talkbank_model::LanguagePrecode, Faulted> + Clone {
    select! { Token::Langcode(code) => code }.try_map(move |token, span| {
        let code =
            talkbank_model::LanguageCode::new(token.text()).map_err(|_| TokenFault::at(span))?;
        let location = source.span_of(token.lexeme()).ok_or(TokenFault::at(span))?;
        Ok(talkbank_model::LanguagePrecode::new(location, code))
    })
}

/// Parse a complete tier body.
///
/// grammar.js: `tier_body` = seq(
///   optional(linkers),
///   optional(seq(langcode, whitespaces)),
///   contents,
///   `utterance_end`
/// )
pub fn tier_body_parser<'tokens, 'a: 'tokens>(
    source: SourceText<'a>,
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, TierBody<'a>, Faulted> + Clone {
    let langcode = spaced_language_precode(source);

    // Utterance end: optional(terminator), optional(postcodes), optional(media_bullet), newline
    let media_bullet = select! { Token::MediaBullet { bullet } => bullet };

    linkers(source)
        .then(langcode.or_not())
        .then(contents_parser(source))
        .then(choice((
            ws().ignore_then(terminator(source))
                .then(postcodes_after_terminator())
                .map(|(terminator, postcodes)| (Some(terminator), postcodes)),
            postcodes().map(|postcodes| (None, postcodes)),
        )))
        .then(ws().ignore_then(media_bullet).or_not())
        .then_ignore(ws())
        .then_ignore(opt_newline())
        .map(
            |((((linkers, langcode), contents), (terminator_tok, postcodes)), media_bullet)| {
                TierBody {
                    linkers,
                    langcode,
                    contents,
                    terminator: terminator_tok,
                    postcodes,
                    media_bullet,
                }
            },
        )
}

/// Parse a complete main tier line.
///
/// grammar.js: `main_tier` = seq(star, speaker, colon, tab, `tier_body`)
pub fn main_tier_parser<'tokens, 'a: 'tokens>(
    source: SourceText<'a>,
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, MainTier<'a>, Faulted> + Clone {
    let star = select! { Token::Star(_) => () };
    let speaker = select! { tok @ Token::Speaker(_) => tok };
    let tier_sep = select! { Token::TierSep(_) => () };

    star.ignore_then(speaker)
        .then_ignore(tier_sep)
        .then(tier_body_parser(source))
        .map(|(speaker, tier_body)| MainTier { speaker, tier_body })
}

#[cfg(test)]
#[path = "base_annotation_boundary_tests.rs"]
mod base_annotation_boundary_tests;

#[cfg(test)]
#[path = "chain_atom_tests.rs"]
mod chain_atom_tests;
