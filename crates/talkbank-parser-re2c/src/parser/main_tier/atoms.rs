//! The grammar's atoms: pauses, separators, overlap points, markers,
//! freecodes, events, inline bullets: every item that is not a word or a
//! bracketed group.

use super::*;

/// Admit a shared pause with the full extent already issued by the lexer.
pub(super) fn pause<'tokens, 'a: 'tokens>()
-> impl Parser<'tokens, Tokens<'tokens, 'a>, ContentItem<'a>, Faulted> + Clone {
    use crate::lexical::span;
    use talkbank_model::model::{Pause, PauseDuration, TimedPause};
    select! {
        Token::PauseLong(s) => Ok(ContentItem::Pause(Pause::new(span(s.extent()), PauseDuration::Long))),
        Token::PauseMedium(s) => Ok(ContentItem::Pause(Pause::new(span(s.extent()), PauseDuration::Medium))),
        Token::PauseShort(s) => Ok(ContentItem::Pause(Pause::new(span(s.extent()), PauseDuration::Short))),
        Token::PauseTimed(s) => TimedPause::new(s.text())
            .map(|duration| ContentItem::Pause(Pause::new(span(s.extent()), PauseDuration::Timed(duration)))),
    }.try_map(|pause, span| pause.map_err(|_| TokenFault::at(span)))
}

/// Main-tier separator grammar, producing a located model value.
pub(super) fn separator<'tokens, 'a: 'tokens>(
    source: SourceText<'a>,
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, talkbank_model::model::Separator, Faulted> + Clone {
    use talkbank_model::{Location, model::Separator};
    type Constructor = fn(Location) -> Separator;
    select! {
        Token::Comma(s) => (s, (|location| Separator::Comma { location }) as Constructor),
        Token::Semicolon(s) => (s, (|location| Separator::Semicolon { location }) as Constructor),
        Token::Colon(s) => (s, (|location| Separator::Colon { location }) as Constructor),
        Token::CaContinuationMarker(s) => (s, (|location| Separator::CaContinuation { location }) as Constructor),
        Token::TagMarker(s) => (s, (|location| Separator::Tag { location }) as Constructor),
        Token::VocativeMarker(s) => (s, (|location| Separator::Vocative { location }) as Constructor),
        Token::UnmarkedEnding(s) => (s, (|location| Separator::UnmarkedEnding { location }) as Constructor),
        Token::UptakeSymbol(s) => (s, (|location| Separator::Uptake { location }) as Constructor),
        Token::CaNoBreak(s) => (s, (|location| Separator::CaNoBreak { location }) as Constructor),
        Token::CaTechnicalBreak(s) => (s, (|location| Separator::CaTechnicalBreak { location }) as Constructor),
        Token::RisingToHigh(s) => (s, (|location| Separator::RisingToHigh { location }) as Constructor),
        Token::RisingToMid(s) => (s, (|location| Separator::RisingToMid { location }) as Constructor),
        Token::LevelPitch(s) => (s, (|location| Separator::Level { location }) as Constructor),
        Token::FallingToMid(s) => (s, (|location| Separator::FallingToMid { location }) as Constructor),
        Token::FallingToLow(s) => (s, (|location| Separator::FallingToLow { location }) as Constructor),
    }
    .try_map(move |(lexeme, construct): (&str, Constructor), span| {
        let span = source
            .span_of(lexeme)
            .ok_or(TokenFault::at(span))?;
        Ok(construct(Location::Located(span)))
    })
}

/// Parse an overlap point token.
pub(super) fn overlap_point<'tokens, 'a: 'tokens>()
-> impl Parser<'tokens, Tokens<'tokens, 'a>, ContentItem<'a>, Faulted> + Clone {
    // The token variant only routes here; the glyph in its lexeme names the
    // kind, read once by the model's spelling reader.
    select! {
        Token::OverlapTopBegin(s)
        | Token::OverlapTopEnd(s)
        | Token::OverlapBottomBegin(s)
        | Token::OverlapBottomEnd(s) => s,
    }
    // A written index outside 2-9 builds no point; the token is refused at
    // its place. The grammar's fault names a place only, so the refusal's
    // reason (`InvalidOverlapIndex`) ends at this edge.
    .try_map(|raw, span| match overlap_item(raw) {
        Some(Ok(item)) => Ok(item),
        Some(Err(_)) | None => Err(TokenFault::at(span)),
    })
}

/// Parse structural marker tokens (underlines, long features, nonvocals).
pub(super) fn structural_markers<'tokens, 'a: 'tokens>(
    source: SourceText<'a>,
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, ContentItem<'a>, Faulted> + Clone {
    // Each token kind fixes the marker meaning; its source lexeme supplies the
    // location, and its extracted label crosses the model's checked boundary.
    // An arm that cannot admit its marker yields `None`, refused below at the
    // token's place.
    macro_rules! admit {
        ($text:ident, $variant:ident, $label:ident) => {
            source.span_of($text.lexeme()).and_then(|span| {
                talkbank_model::$label::new($text.text())
                    .ok()
                    .map(|label| ContentItem::$variant(talkbank_model::$variant::new(span, label)))
            })
        };
    }
    select! {
        Token::UnderlineBegin(s) => Some(ContentItem::UnderlineBegin(s)),
        Token::UnderlineEnd(s) => Some(ContentItem::UnderlineEnd(s)),
        Token::LongFeatureBegin(s) => admit!(s, LongFeatureBegin, LongFeatureLabel),
        Token::LongFeatureEnd(s) => admit!(s, LongFeatureEnd, LongFeatureLabel),
        Token::NonvocalBegin(s) => admit!(s, NonvocalBegin, NonvocalLabel),
        Token::NonvocalEnd(s) => admit!(s, NonvocalEnd, NonvocalLabel),
        Token::NonvocalSimple(s) => admit!(s, NonvocalSimple, NonvocalLabel),
    }
    .try_map(|item, span| item.ok_or(TokenFault::at(span)))
}

/// Parse a freecode annotation.
pub(super) fn freecode<'tokens, 'a: 'tokens>()
-> impl Parser<'tokens, Tokens<'tokens, 'a>, ContentItem<'a>, Faulted> + Clone {
    select! { Token::Freecode(s) => ContentItem::Freecode(s) }
}

/// Parse an other-spoken-event: &*SPK:word
pub(super) fn other_spoken_event<'tokens, 'a: 'tokens>(
    source: SourceText<'a>,
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, ContentItem<'a>, Faulted> + Clone {
    select! { Token::OtherSpokenPrefix(prefix) => prefix }
        .then(unannotated_word(source))
        .try_map(move |(prefix, word), span| {
            let prefix_span = source
                .span_of(prefix.lexeme())
                .ok_or(TokenFault::at(span))?;
            let word_span = word.source().span();
            if prefix_span.end() != word_span.start() {
                return Err(TokenFault::at(span));
            }
            let location = talkbank_model::Span::new(prefix_span.start(), word_span.end());
            let word = crate::convert::word_from_parsed_or_fault(&word)
                .map_err(|_| TokenFault::at(span))?;
            Ok(ContentItem::OtherSpokenEvent(
                talkbank_model::OtherSpokenEvent::new(location, prefix.text(), word),
            ))
        })
}

/// Parse inline media bullet (within content, not utterance-end).
pub(super) fn inline_media_bullet<'tokens, 'a: 'tokens>()
-> impl Parser<'tokens, Tokens<'tokens, 'a>, ContentItem<'a>, Faulted> + Clone {
    select! {
        Token::MediaBullet { bullet } => ContentItem::MediaBullet { bullet }
    }
}

/// Parse the standalone zero action separately from lexical words.
/// Source admission precedes annotation folding; actions have no word fields.
pub(super) fn zero_action<'tokens, 'a: 'tokens>(
    source: SourceText<'a>,
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, ContentItem<'a>, Faulted> + Clone {
    select! { Token::Zero(zero) => zero }
        .try_map(move |zero, span| {
            let source = source.bind_slice(zero).ok_or(TokenFault::at(span))?;
            ZeroAction::new(source).map_err(|_| TokenFault::at(span))
        })
        .then(trailing_base_annotations(source))
        .map(|(zero, annotations)| {
            Chain::Action(zero, Vec::new())
                .fold(annotations)
                .into_content_item()
        })
}

/// Parse an event with optional trailing annotations.
///
/// A retrace marker on an event used to be dropped here as "not semantically
/// valid", which was a judgement made in a lowering. The tree-sitter side folds
/// it (`content/marker_chain.rs`), so the two backends disagreed on
/// `I know it &=laughs [//] you were good .`, a shape attested six times in the
/// corpora. Lower it faithfully and let validation judge, which is the same
/// rule the retrace work settled on everywhere else.
pub(super) fn event<'tokens, 'a: 'tokens>(
    source: SourceText<'a>,
) -> impl Parser<'tokens, Tokens<'tokens, 'a>, ContentItem<'a>, Faulted> + Clone {
    select! { Token::Event(event) => event }
        .try_map(move |event, span| {
            let source = source
                .bind_slice(event.lexeme())
                .ok_or(TokenFault::at(span))?;
            let event_type =
                talkbank_model::EventType::new(event.text()).map_err(|_| TokenFault::at(span))?;
            Ok(ParsedEvent::new(source, event_type))
        })
        .then(trailing_base_annotations(source))
        .map(|(event, annotations)| {
            Chain::Event(event, Vec::new())
                .fold(annotations)
                .into_content_item()
        })
}

/// Build an overlap content item from a token's lexeme, read by the model's
/// [`OverlapSpelling`](talkbank_model::model::OverlapSpelling), the one owner
/// of "glyph, then an index digit" that the Tree-sitter parser and the re2c
/// word-body scanner read with too.
///
/// `None` when the lexeme does not start with an overlap glyph (the lexer
/// emits these tokens only for one); the refusal when a digit is written
/// but is not an admitted index (2-9).
pub(super) fn overlap_item(
    raw: &str,
) -> Option<Result<ContentItem<'_>, talkbank_model::model::InvalidOverlapIndex>> {
    Some(
        talkbank_model::model::OverlapSpelling::read(raw)?.map(|spelling| {
            ContentItem::OverlapPoint {
                kind: spelling.kind(),
                index: spelling.index(),
                text: raw,
            }
        }),
    )
}
