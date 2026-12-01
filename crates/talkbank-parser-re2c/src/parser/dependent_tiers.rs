//! Chumsky parser combinators for dependent tier parsing.
//!
//! Each parser operates on `&[Token<'a>]` (span-stripped token stream) and
//! produces a shared model or a parser-specific carrier. Text-body recognition
//! retains a lexer-token slice and constructs the shared `BulletContent` directly.
//!
//! Tier parsers: %mor, %gra, %pho, %sin, text tiers.
// Design rule 3, enforced by the compiler rather than by prose: a `_` arm over
// a content enum means a future variant compiles clean and answers wrong.
// Added per file as each is cleaned; `content_catch_alls` lists the rest.
#![deny(clippy::wildcard_enum_match_arm)]

use chumsky::prelude::*;

use crate::token::Token;
use talkbank_model::model::dependent_tier::pho::PhoGroupWords;
use talkbank_model::model::{
    NonEmptyVec, PhoItem, PhoTier, PhoWord, SinGroupGestures, SinItem, SinTier,
};

use super::classify::MainTierMark;
use super::fault::{Faulted, TokenFault};
use super::main_tier;
use super::whitespace::{required_ws, ws, ws_separated, ws_separated_nonempty, ws_terminated};

/// Chumsky input type: a slice of tokens borrowed from the lexer output.
use super::Tokens;

/// Optional trailing newline, consumes a Newline token if present.
pub(super) fn opt_newline<
    'tokens,
    'a: 'tokens,
    E: chumsky::extra::ParserExtra<'tokens, Tokens<'tokens, 'a>>,
>() -> impl Parser<'tokens, Tokens<'tokens, 'a>, (), E> + Clone {
    select! { Token::Newline(_) => () }.or_not().ignored()
}

// ═══════════════════════════════════════════════════════════
// %gra tier
// grammar.js: gra_contents = seq(gra_relation+)
// ═══════════════════════════════════════════════════════════

/// Parse a `%gra` tier body: a first relation and separator/relation pairs.
pub fn gra_tier_parser<'tokens, 'a: 'tokens>(
    source: crate::source_text::SourceText<'a>,
    extent: talkbank_model::Span,
    errors: &'tokens (impl talkbank_model::ErrorSink + ?Sized),
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, talkbank_model::ParseOutcome<talkbank_model::GraTier>>
+ Clone {
    let relation = gra_relation(source, errors);
    let following = required_ws().ignore_then(relation.clone()).repeated();
    gra_margin()
        .ignore_then(relation)
        .map(|first| talkbank_model::GraLowering::start(first, 1))
        .foldl(following, |mut lowering, next| {
            lowering.record(next);
            lowering
        })
        .then_ignore(opt_newline())
        .map(move |lowering| lowering.finish(extent))
}

/// Parse exactly one relation without constructing a tier.
pub(super) fn gra_relation_fragment<'tokens, 'a: 'tokens>(
    source: crate::source_text::SourceText<'a>,
    errors: &'tokens (impl talkbank_model::ErrorSink + ?Sized),
) -> impl Parser<
    'tokens,
    Tokens<'tokens, 'a>,
    talkbank_model::ParseOutcome<talkbank_model::GrammaticalRelation>,
> + Clone {
    gra_margin()
        .ignore_then(gra_relation(source, errors))
        .then_ignore(opt_newline())
}

/// Leading GRA padding is horizontal. A continuation needs a preceding relation.
fn gra_margin<'tokens, 'a: 'tokens>() -> impl Parser<'tokens, Tokens<'tokens, 'a>, ()> + Clone {
    select! { Token::Whitespace(_) => () }.repeated().ignored()
}

fn gra_relation<'tokens, 'a: 'tokens>(
    source: crate::source_text::SourceText<'a>,
    errors: &'tokens (impl talkbank_model::ErrorSink + ?Sized),
) -> impl Parser<
    'tokens,
    Tokens<'tokens, 'a>,
    talkbank_model::ParseOutcome<talkbank_model::GrammaticalRelation>,
> + Clone {
    select! {
        Token::GraRelation { index, head, relation } => super::gra::relation(index, head, relation, source, errors),
    }
}

// ═══════════════════════════════════════════════════════════
// %mor tier
// The shared tier requires an observed terminator; refusal is not a model value.

/// Parse a rich MOR token directly into the shared morphology word.
///
/// Each part (the part of speech, the lemma, the features) is admitted by the
/// model, which classifies a refusal once (`LexedMorRefusal`): a refusal of a
/// class the lexer shares with it is a parser fault (E342), a refusal of
/// structure no class states (a colon or comma with an empty side, a
/// feature's shape or order) is the transcript's unreadable item (E702).
/// Either is reported on the word and rejects it; the first refused part
/// decides.
pub fn mor_word_parser<'tokens, 'a: 'tokens>(
    source: crate::source_text::SourceText<'a>,
    errors: &'tokens (impl talkbank_model::ErrorSink + ?Sized),
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, talkbank_model::ParseOutcome<talkbank_model::MorWord>>
+ Clone {
    use chumsky::error::EmptyErr;
    use talkbank_model::{MorFeatures, MorStem, MorWord, ParseOutcome, PosCategory, admit_lexed};
    select! {
        Token::MorWord { pos, lemma_features } => (pos, lemma_features),
    }
    .try_map(move |(pos, lemma_features), _| {
        // The word's bytes run from its POS to the end of its features. The
        // lexer yields subslices of the text it was given, and `source` wraps
        // that same text, so `span_of` finds both; only a lexer defect could
        // hand over a slice of other text, and such a token is refused like
        // any unparsable token rather than given a guessed position.
        let word = match (source.span_of(pos), source.span_of(lemma_features)) {
            (Some(first), Some(last)) => talkbank_model::Span::new(first.start(), last.end()),
            (None, _) | (_, None) => return Err(EmptyErr::default()),
        };
        let (lemma, features) = match lemma_features.split_once('-') {
            Some((lemma, features)) => (lemma, Some(features)),
            None => (lemma_features, None),
        };
        let ParseOutcome::Parsed(category) = admit_lexed(PosCategory::new(pos), word, errors)
        else {
            return Ok(ParseOutcome::rejected());
        };
        let ParseOutcome::Parsed(stem) = admit_lexed(MorStem::new(lemma), word, errors) else {
            return Ok(ParseOutcome::rejected());
        };
        let written = features
            .into_iter()
            .flat_map(|features| features.split('-'));
        Ok(
            admit_lexed(MorFeatures::from_written(written), word, errors)
                .map(|features| MorWord::new(category, stem).with_features(features)),
        )
    })
}

/// Parse a shared MOR item with its observed post-clitics. A refused word
/// rejects its item; every word is still read, so each refusal is reported.
pub(super) fn mor_item_parser<'tokens, 'a: 'tokens>(
    source: crate::source_text::SourceText<'a>,
    errors: &'tokens (impl talkbank_model::ErrorSink + ?Sized),
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, talkbank_model::ParseOutcome<talkbank_model::Mor>> + Clone
{
    let clitic = select! { Token::MorTilde(_) => () }.ignore_then(mor_word_parser(source, errors));
    mor_word_parser(source, errors)
        .map(|word| word.map(talkbank_model::Mor::new))
        .foldl(clitic.repeated(), |item, word| {
            item.zip(word)
                .map(|(item, word)| item.with_post_clitic(word))
        })
}

// The tier itself is read by `mor_body::read_mor_body`, which splits the
// body into runs and reads each item-shaped run with the item parser above.

// ═══════════════════════════════════════════════════════════
// %pho tier
// ═══════════════════════════════════════════════════════════

/// Parse a single phonological word. The lexer has already admitted the
/// whole source word, compound markers included, as one token; nothing is
/// reassembled here.
fn pho_word_parser<'tokens, 'a: 'tokens>(
    source: crate::source_text::SourceText<'a>,
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, PhoWord> + Clone {
    // The model's constructor is the one admission of a word's text, shared
    // with the other backend and with JSON, at the word's own bytes, so a
    // diagnostic about the word (E773) points at it. The lexer emits no
    // token it refuses; were one ever refused, the tier fails to parse and
    // its line is retained unparsed, like any other body the parser cannot
    // read. A token that does not lie in `source` is refused the same way,
    // never given a guessed position.
    select! { Token::PhoWord(s) => s }.try_map(move |text, _| {
        let span = source
            .span_of(text)
            .ok_or_else(chumsky::error::EmptyErr::default)?;
        PhoWord::new(span, text).map_err(|_| chumsky::error::EmptyErr::default())
    })
}

/// Parse a `%pho` tier body.
pub fn pho_tier_parser<'tokens, 'a: 'tokens>(
    location: talkbank_model::Span,
    source: crate::source_text::SourceText<'a>,
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, PhoTier> + Clone {
    let terminator = select! {
        tok if matches!(MainTierMark::of(&tok), Some(MainTierMark::Terminator(_))) => (),
    };

    let group_begin = select! { Token::PhoGroupBegin(_) => () };
    let group_end = select! { Token::PhoGroupEnd(_) => () };

    // A group is its first word and whatever follows: the grammar's "at
    // least one" is parsed as that shape, so the nonempty collection is
    // built from the proof and nothing is checked afterwards.
    // grammar.js pho_grouped_content: whitespace-separated words, with
    // optional padding just inside the delimiters (`‹ a b ›`), extra
    // whitespace that is trimmed (ruling of 2026-11-18).
    let pho_group = group_begin
        .ignore_then(ws())
        .ignore_then(ws_separated_nonempty(pho_word_parser(source)))
        .then_ignore(ws())
        .then_ignore(group_end)
        .map(|(first, rest)| PhoItem::Group(PhoGroupWords::new(NonEmptyVec::new(first, rest))));

    let pho_item = choice((pho_group, pho_word_parser(source).map(PhoItem::Word)));

    // grammar.js pho_groups: group (whitespaces group)*, so a group's
    // delimiter cannot touch the next word (`‹a b›c` is refused).
    ws().ignore_then(ws_separated(pho_item))
        .then_ignore(ws().ignore_then(terminator).or_not())
        .then_ignore(ws())
        .then_ignore(opt_newline())
        .map(move |items| PhoTier::new(location, items))
}

// ═══════════════════════════════════════════════════════════
// %sin tier
// ═══════════════════════════════════════════════════════════

/// Parse a `%sin` tier body.
pub fn sin_tier_parser<'tokens, 'a: 'tokens>(
    location: talkbank_model::Span,
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, SinTier> + Clone {
    let sin_word = select! {
        Token::SinWord(s) => s,
        Token::Zero(s) => s,
    }
    .try_map(|text, _| talkbank_model::model::SinToken::new(text).map_err(|_| Default::default()));

    let group_begin = select! { Token::SinGroupBegin(_) => () };
    let group_end = select! { Token::SinGroupEnd(_) => () };

    // As for %pho groups: padding inside the delimiters is trimmed.
    let sin_group = group_begin
        .ignore_then(ws())
        .ignore_then(ws_separated_nonempty(sin_word))
        .then_ignore(ws())
        .then_ignore(group_end)
        .map(|(first, rest)| {
            SinItem::SinGroup(SinGroupGestures::new(
                talkbank_model::model::NonEmptyVec::new(first, rest),
            ))
        });

    let sin_item = choice((sin_group, sin_word.map(SinItem::Token)));

    // Items are whitespace-separated, as grammar.js has them, so a group's
    // delimiter cannot touch the next gesture (`b〔c d〕` is refused).
    ws().ignore_then(ws_separated_nonempty(sin_item))
        .then_ignore(ws())
        .then_ignore(opt_newline())
        .map(move |(first, rest)| {
            SinTier::new(
                location,
                talkbank_model::model::NonEmptyVec::new(first, rest),
            )
        })
}

// ═══════════════════════════════════════════════════════════
// Text tier (for %com, %act, %cod, %exp, etc.)
// ═══════════════════════════════════════════════════════════

/// Text-tier tokens after diagnosis. Rejected numeric bullets remain available
/// for explicit shared-model recovery; a diagnostic never authorizes omission.
pub(crate) struct DiagnosedTextTierTokens<'tokens, 'source>(super::LocatedTokens<'tokens, 'source>);

impl<'tokens, 'source> DiagnosedTextTierTokens<'tokens, 'source> {
    pub(crate) fn admit(
        selected: super::LocatedTokens<'tokens, 'source>,
        errors: &impl talkbank_model::ErrorSink,
    ) -> talkbank_model::ParseOutcome<Self> {
        use talkbank_model::ParseOutcome;
        let mut admitted = ParseOutcome::Parsed(());
        let source = selected.source();
        for (token, span) in selected.located() {
            if let Some(context) = token.error_context() {
                admitted = ParseOutcome::Rejected;
                errors.report(talkbank_model::ParseError::new(
                    talkbank_model::ErrorCode::UnparsableContent,
                    talkbank_model::DiagnosticLocation::from_offsets(span.start, span.end),
                    talkbank_model::ErrorContext::new(
                        source,
                        talkbank_model::Span::new(span.start, span.end),
                        "dependent_content",
                    ),
                    context,
                ));
            } else if let Token::MediaBullet { bullet } = token
                && let Some(message) = match bullet.times().map(|times| times.pair()) {
                    Some((0, 0)) => Some("Invalid bullet: both start and end timestamps are 0"),
                    None => Some("Invalid bullet: timestamp cannot be represented as milliseconds"),
                    _ => None,
                }
            {
                errors.report(talkbank_model::ParseError::new(
                    talkbank_model::ErrorCode::InvalidMediaBullet,
                    talkbank_model::DiagnosticLocation::from_offsets(span.start, span.end),
                    talkbank_model::ErrorContext::new(
                        source,
                        talkbank_model::Span::new(span.start, span.end),
                        "",
                    ),
                    message,
                ));
            }
        }
        admitted.map(|()| Self(selected))
    }

    pub(crate) const fn tokens(&self) -> &'tokens [Token<'source>] {
        self.0.tokens()
    }

    pub(crate) const fn source_text(&self) -> crate::source_text::SourceText<'source> {
        self.0.source_text()
    }

    /// Only the file AST retains tokens beyond the lexer owner's lifetime.
    pub(crate) fn into_content(self) -> crate::ast::TextTierContent<'source> {
        crate::ast::TextTierContent::from_tokens(self.tokens().to_vec(), self.source_text())
    }
}

/// Recognize one text body, retaining its original tokens for shared lowering.
pub fn text_tier_parser<'tokens, 'a: 'tokens>()
-> impl Parser<'tokens, Tokens<'tokens, 'a>, &'tokens [Token<'a>]> + Clone {
    let segment = select! {
        Token::TextSegment(_) | Token::MediaBullet { .. }
        | Token::InlinePic(_) | Token::Continuation(_) => (),
    };

    // Continuations are body segments, not bare line endings. Only one ending
    // can follow the complete body; further newlines cannot disappear into it.
    let ending = select! { Token::Newline(_) => () }.or_not();

    segment.repeated().to_slice().then_ignore(ending)
}

// ═══════════════════════════════════════════════════════════
// %wor tier, words with optional inline timing bullets
// ═══════════════════════════════════════════════════════════

/// Keep the timing token, admitted or rejected, associated with its source
/// word; shared-model construction places it at the token's own bytes.
fn timing_bullet<'tokens, 'a: 'tokens>()
-> impl Parser<'tokens, Tokens<'tokens, 'a>, crate::token::MediaBulletToken<'a>, Faulted> + Clone {
    select! {
        Token::MediaBullet { bullet } => bullet,
    }
}

/// Parse a `%wor` tier body: words with optional timing bullets.
///
/// It is built from main-tier productions (the terminator, the language
/// precode, the standalone word), so it reports their positioned
/// [`TokenFault`].
pub fn wor_tier_parser<'tokens, 'a: 'tokens>(
    source: crate::source_text::SourceText<'a>,
    location: talkbank_model::Span,
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, talkbank_model::WorTier, Faulted> + Clone {
    use talkbank_model::model::dependent_tier::wor::{WorItem, WorSeparator};
    let terminator = main_tier::terminator(source);

    // `%wor` may open with a language precode, exactly as the main tier may:
    // `grammar.js`'s `wor_tier_body` declares an optional `language_code`
    // field, and real transcripts use it heavily (`%wor:\t[- zho] ...` in the
    // Chinese and bilingual corpora). Without this the whole tier failed to
    // parse: 510 E316 across 8 of 2,158 sampled files, every one of which
    // tree-sitter reads cleanly. Same shape as `main_tier::tier_body_parser`.
    let langcode = main_tier::spaced_language_precode(source);

    let separator = select! {
        Token::Comma(lexeme) => (lexeme, WorSeparator::Comma),
        Token::TagMarker(lexeme) => (lexeme, WorSeparator::Tag),
        Token::VocativeMarker(lexeme) => (lexeme, WorSeparator::Vocative),
    }
    .try_map(move |(lexeme, marker), span| {
        let span = source.span_of(lexeme).ok_or(TokenFault::at(span))?;
        Ok(WorItem::Separator {
            marker,
            location: span.into(),
        })
    });

    // Standalone syntax cannot consume or erase main-tier annotations.
    // grammar.js wor_tier_body: every item, a bullet included, is followed
    // by REQUIRED whitespace, so a word meets its bullet across a space.
    let word_with_bullet = main_tier::standalone_word(source)
        .then(required_ws().ignore_then(timing_bullet()).or_not())
        .try_map(move |(mut word, bullet), span| {
            if let Some(bullet) = bullet {
                let model = crate::convert::bullet_from_token(bullet, source)
                    .into_parsed()
                    .map_err(|_| TokenFault::at(span))?;
                word = word.with_inline_bullet(model);
            }
            Ok(WorItem::from_word(word))
        });

    // Unassociated timing rejects the tier so file recovery retains the source.
    let wor_item = choice((word_with_bullet, separator));

    // repeat(seq(item, whitespaces)), optional(choice(terminator, item)),
    // newline: items cannot touch, and the line ends in the terminator or,
    // in a tier without one, in its last item with no space after it. `%wor`
    // mirrors its main tier, which in a CA transcript may have no terminator.
    let ending = choice((
        terminator.map(WorEnding::Terminator),
        wor_item.clone().map(WorEnding::LastItem),
    ));
    ws().ignore_then(langcode.or_not())
        .then(ws_terminated(wor_item))
        .then(ending.or_not())
        .then_ignore(opt_newline())
        .map(move |((langcode, mut items), ending)| {
            let terminator = match ending {
                Some(WorEnding::Terminator(terminator)) => Some(terminator),
                Some(WorEnding::LastItem(item)) => {
                    items.push(item);
                    None
                }
                None => None,
            };
            talkbank_model::WorTier::new(location, items)
                .with_language_code(langcode.map(|precode| precode.code))
                .with_terminator(terminator)
        })
}

/// What stands where a `%wor` terminator may: the terminator itself, or the
/// last item of a tier that has none.
#[derive(Clone)]
enum WorEnding {
    Terminator(talkbank_model::Terminator),
    LastItem(talkbank_model::model::dependent_tier::wor::WorItem),
}
