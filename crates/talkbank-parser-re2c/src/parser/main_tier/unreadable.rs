//! The recovery production of the main-tier grammar: a stretch of content no
//! other production reads, kept as written.
//!
//! `contents_parser` tries every content production at each position. When
//! all of them refuse, chumsky's `recover_with(via_parser(..))` runs
//! [`unreadable_stretch`] from the same position: it takes the item there,
//! as far as the next whitespace at that item's own nesting, and returns it
//! as the model's [`UnreadableContent`](talkbank_model::UnreadableContent).
//! Reading then goes on after it, so one parse finds every unreadable
//! stretch of a tier, each once, and the utterance is kept around them, as
//! Tree-sitter keeps a tier around its ERROR nodes.
//!
//! What a stretch is:
//!
//! - It never starts at whitespace, the line ending, a terminator or a
//!   closing bracket: those end content, so a refusal there is the content's
//!   legitimate end, not a fault, and the production refuses too.
//! - It runs to the next whitespace outside every bracket it opened; a
//!   closing bracket it did not open (the enclosing group's `>`) ends it, so
//!   `<a b@> [/]` gives the stretch `b@` inside a group that still closes. A
//!   stray `]` closes no content, so it is unreadable itself.
//! - It never takes a terminator, inside a bracket or out, so an unclosed
//!   `<a b .` gives `<a b` and the utterance keeps its terminator.
//! - The annotations after it, which would otherwise be left with no host,
//!   go with it (`dog@j [/]`).

use chumsky::input::InputRef;
use chumsky::prelude::*;

use super::super::Tokens;
use super::super::classify::MainTierMark;
use super::super::fault::{Faulted, TokenFault};
use super::super::whitespace::is_whitespace_token;
use crate::ast::ContentItem;
use crate::source_text::SourceText;
use crate::token::Token;

/// The bracket pairs content nests in. A stretch never ends inside one it
/// opened.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Bracket {
    Group,
    Quotation,
    PhoGroup,
    SinGroup,
    /// `[` of an annotation the lexer did not read whole (`[:` of a
    /// replacement, or a bare `[`), closed by `]`.
    Annotation,
}

impl Bracket {
    /// The bracket `token` opens, if it opens one.
    #[allow(
        clippy::wildcard_enum_match_arm,
        reason = "a bracket is these tokens; every other token is not one"
    )]
    const fn opened_by(token: &Token<'_>) -> Option<Self> {
        match token {
            Token::LessThan(_) => Some(Self::Group),
            Token::LeftDoubleQuote(_) => Some(Self::Quotation),
            Token::PhoGroupBegin(_) => Some(Self::PhoGroup),
            Token::SinGroupBegin(_) => Some(Self::SinGroup),
            Token::ReplacementBegin(_) | Token::LeftBracket(_) => Some(Self::Annotation),
            _ => None,
        }
    }

    /// The bracket `token` closes, if it closes one.
    #[allow(
        clippy::wildcard_enum_match_arm,
        reason = "a bracket is these tokens; every other token is not one"
    )]
    const fn closed_by(token: &Token<'_>) -> Option<Self> {
        match token {
            Token::GreaterThan(_) => Some(Self::Group),
            Token::RightDoubleQuote(_) => Some(Self::Quotation),
            Token::PhoGroupEnd(_) => Some(Self::PhoGroup),
            Token::SinGroupEnd(_) => Some(Self::SinGroup),
            Token::RightBracket(_) => Some(Self::Annotation),
            _ => None,
        }
    }
}

/// What a token is to a stretch being read.
enum StretchToken {
    /// Ends every stretch, at any nesting: the line ending, the input's end
    /// or a terminator.
    EndsAll,
    /// Whitespace: ends a stretch outside its own brackets.
    Gap,
    /// A closing bracket of this kind.
    Closes(Bracket),
    /// An opening bracket of this kind.
    Opens(Bracket),
    /// Anything else, taken into the stretch.
    Other,
}

impl StretchToken {
    fn of(token: Option<&Token<'_>>) -> Self {
        let Some(token) = token else {
            return Self::EndsAll;
        };
        if matches!(token, Token::Newline(_))
            || matches!(MainTierMark::of(token), Some(MainTierMark::Terminator(_)))
        {
            return Self::EndsAll;
        }
        if is_whitespace_token(token) {
            return Self::Gap;
        }
        match (Bracket::closed_by(token), Bracket::opened_by(token)) {
            (Some(bracket), _) => Self::Closes(bracket),
            (None, Some(bracket)) => Self::Opens(bracket),
            (None, None) => Self::Other,
        }
    }
}

/// Read one item's tokens from the input's position: as far as whitespace
/// outside the brackets it opened, a closing bracket it did not open, or
/// anything that ends every stretch. Returns the lexemes of its first and
/// last written tokens, or `None` when the position starts no item. The input
/// is left after the last written token (whitespace inside an unclosed
/// bracket at the end is not taken).
fn read_item<'a, 'tokens>(
    inp: &mut InputRef<'tokens, '_, Tokens<'tokens, 'a>, Faulted>,
) -> Option<(&'a str, &'a str)> {
    let mut open: Vec<Bracket> = Vec::new();
    let mut first: Option<&'a str> = None;
    let mut last: Option<(&'a str, _)> = None;
    loop {
        let next = inp.peek();
        match StretchToken::of(next.as_ref()) {
            StretchToken::EndsAll => break,
            StretchToken::Gap if open.is_empty() => break,
            StretchToken::Closes(bracket) if open.last() == Some(&bracket) => {
                open.pop();
            }
            // A `]` closes no content (annotations are read whole by their
            // own productions), so a stray one is unreadable, not the end of
            // an enclosing group.
            StretchToken::Closes(Bracket::Annotation) if open.is_empty() => {}
            StretchToken::Closes(_) if open.is_empty() => break,
            StretchToken::Opens(bracket) => open.push(bracket),
            StretchToken::Gap | StretchToken::Closes(_) | StretchToken::Other => {}
        }
        let token = inp.next()?;
        if !is_whitespace_token(&token) {
            let lexeme = token.lexeme()?;
            first.get_or_insert(lexeme);
            last = Some((lexeme, inp.save()));
        }
    }
    let (last, after_last) = last?;
    inp.rewind(after_last);
    Some((first?, last))
}

/// Whether `token` starts an annotation, which attaches to the item before it.
fn starts_annotation<'a>(token: &Token<'a>, source: SourceText<'a>) -> bool {
    matches!(token, Token::ReplacementBegin(_) | Token::LeftBracket(_))
        || super::super::classify::token_to_parsed_annotation(token, source).is_some()
}

/// The recovery production: one unreadable stretch, with the annotations
/// after it, as the model's item. Refuses where no item starts.
pub(super) fn unreadable_stretch<'tokens, 'a: 'tokens>(
    source: SourceText<'a>,
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, ContentItem<'a>, Faulted> + Clone {
    custom(
        move |inp: &mut InputRef<'tokens, '_, Tokens<'tokens, 'a>, Faulted>| {
            let before = inp.cursor();
            // A refusal names the tokens read from the production's start.
            macro_rules! refused {
                () => {
                    TokenFault::at(inp.span_since(&before))
                };
            }
            let Some((first, mut last)) = read_item(inp) else {
                return Err(refused!());
            };
            // The annotations after the item go with it.
            loop {
                let at_gap = inp.save();
                while inp.peek().as_ref().is_some_and(is_whitespace_token) {
                    inp.next();
                }
                match inp.peek() {
                    Some(token) if starts_annotation(&token, source) => match read_item(inp) {
                        Some((_, annotation_end)) => last = annotation_end,
                        None => {
                            inp.rewind(at_gap);
                            break;
                        }
                    },
                    Some(_) | None => {
                        inp.rewind(at_gap);
                        break;
                    }
                }
            }
            let (Some(start), Some(end)) = (source.span_of(first), source.span_of(last)) else {
                return Err(refused!());
            };
            let Ok(text) = source.slice(start.start()..end.end()) else {
                return Err(refused!());
            };
            talkbank_model::UnreadableContent::new(text.span(), text.text())
                .map(ContentItem::Unreadable)
                .ok_or_else(|| refused!())
        },
    )
}
