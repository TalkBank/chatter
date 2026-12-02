//! Word body parser, scans a `&str` body for internal structure.
//!
//! The lexer determines word boundaries and extracts prefix/suffixes.
//! The body contains: text segments, shortenings, lengthening,
//! compound markers, stress, overlap points, syllable pause,
//! clitic boundary, CA elements/delimiters, underline markers.
//!
//! This is char-level scanning, not token-level, chumsky does not
//! apply here.

use crate::ast::*;
use crate::ast::{ShorteningBodyItem, ShorteningParsed};
use talkbank_model::content::word::WrittenWordText;
use talkbank_model::generated::symbol_sets::is_word_segment_rest_char;
use talkbank_model::model::NonEmptyVec;
use talkbank_model::model::{CADelimiterType, CAElementType, EmptyText, WordStressMarkerType};

/// A word body cannot supply the lexical structure required by the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum WordBodyError {
    /// A lexical segment has no content.
    #[error(transparent)]
    EmptySegment(#[from] EmptyText),
    /// A text segment is not admissible word text. The scan stops a segment
    /// at the registry class, which refuses every join, so this is the
    /// scanner and the model disagreeing.
    #[error("parser fault: a scanned word segment is not word text: {0}")]
    SegmentText(#[from] talkbank_model::WordTextRefusal),
    /// An opening shortening delimiter has no observed closing delimiter.
    #[error("shortening has no closing parenthesis")]
    UnclosedShortening,
    /// An underline prefix is missing its begin/end discriminator.
    #[error("underline prefix is not followed by a begin or end marker")]
    MalformedUnderline,
    /// An overlap point carries a digit that is not an index (2-9).
    #[error(transparent)]
    OverlapIndex(#[from] talkbank_model::model::InvalidOverlapIndex),
}

/// A shortening admitted only after consuming its closing delimiter.
struct ClosedShortening<'a>(ShorteningParsed<'a>);

impl<'a> ClosedShortening<'a> {
    /// The scanner has consumed the opening delimiter at `open`; read the body
    /// up to the closing one, splitting it at each `_` into text and linkage
    /// items, as the body outside a shortening is split.
    fn consume(
        body: &'a str,
        open: usize,
        chars: &mut std::iter::Peekable<std::str::CharIndices<'a>>,
    ) -> Result<Self, WordBodyError> {
        let &(start, _) = chars.peek().ok_or(WordBodyError::UnclosedShortening)?;
        let (end, _) = chars
            .find(|&(_, ch)| ch == ')')
            .ok_or(WordBodyError::UnclosedShortening)?;
        let mut items = Vec::new();
        let mut run = start;
        for (offset, ch) in body[start..end].char_indices() {
            if ch == '_' {
                let at = start + offset;
                if run < at {
                    items.push(ShorteningBodyItem::Text(WrittenWordText::new(
                        &body[run..at],
                    )?));
                }
                items.push(ShorteningBodyItem::Linkage(&body[at..=at]));
                run = at + 1;
            }
        }
        if run < end {
            items.push(ShorteningBodyItem::Text(WrittenWordText::new(
                &body[run..end],
            )?));
        }
        let body_items =
            NonEmptyVec::try_from(items).map_err(|_| WordBodyError::EmptySegment(EmptyText))?;
        Ok(Self(ShorteningParsed {
            open: &body[open..start],
            body: body_items,
            close: &body[end..=end],
        }))
    }

    fn into_item(self) -> WordBodyItem<'a> {
        WordBodyItem::Shortening(self.0)
    }
}

/// Parse a word body string into structured `WordBodyItem` list.
///
/// The body is the interior of a word (no prefix, no suffixes).
/// Empty segments and unclosed shortenings reject instead of fabricating structure.
///
/// # Errors
/// Returns [`WordBodyError`] when a lexical segment is empty or a shortening
/// has no closing parenthesis, or an underline prefix is malformed. This
/// scanner does not certify whole-word validity.
pub fn parse_word_body(body: &str) -> Result<Vec<WordBodyItem<'_>>, WordBodyError> {
    let mut items = Vec::new();
    let mut chars = body.char_indices().peekable();

    while let Some(&(i, ch)) = chars.peek() {
        if let Some((run, remainder)) = LengtheningRun::take_prefix(&body[i..]) {
            let end = body.len() - remainder.len();
            // Advance the cursor over the admitted extent, without classifying
            // the colons again or pairing the run with independent text.
            while chars.next_if(|&(offset, _)| offset < end).is_some() {}
            items.push(WordBodyItem::Lengthening(run));
            continue;
        }
        if let Some(point) = WordOverlapPoint::take_prefix(&body[i..]) {
            let (point, remainder) = point?;
            let end = body.len() - remainder.len();
            while chars.next_if(|&(offset, _)| offset < end).is_some() {}
            items.push(WordBodyItem::OverlapPoint(point));
            continue;
        }
        match ch {
            // Shortening: (text)
            '(' => {
                chars.next();
                items.push(ClosedShortening::consume(body, i, &mut chars)?.into_item());
            }
            // Compound marker
            '+' => {
                chars.next();
                items.push(WordBodyItem::CompoundMarker(&body[i..i + ch.len_utf8()]));
            }
            // Stress markers
            '\u{02C8}' => {
                chars.next();
                items.push(WordBodyItem::Stress(
                    WordStressMarkerType::Primary,
                    &body[i..i + ch.len_utf8()],
                ));
            }
            '\u{02CC}' => {
                chars.next();
                items.push(WordBodyItem::Stress(
                    WordStressMarkerType::Secondary,
                    &body[i..i + ch.len_utf8()],
                ));
            }
            // Syllable pause
            '^' => {
                chars.next();
                items.push(WordBodyItem::SyllablePause(&body[i..i + ch.len_utf8()]));
            }
            // Clitic boundary
            '~' => {
                chars.next();
                items.push(WordBodyItem::CliticBoundary(&body[i..i + ch.len_utf8()]));
            }
            // Linkage marker: `_` joins the parts of one word
            '_' => {
                chars.next();
                items.push(WordBodyItem::LinkageMarker(&body[i..i + ch.len_utf8()]));
            }
            // Underline markers
            '\u{0002}' => {
                chars.next();
                // Admit a complete structural marker. A failed marker is not
                // lexical text, even when this scanner is called directly.
                let item = match chars.next() {
                    Some((end, '\u{0001}')) => WordBodyItem::UnderlineBegin(&body[i..=end]),
                    Some((end, '\u{0002}')) => WordBodyItem::UnderlineEnd(&body[i..=end]),
                    Some(_) | None => return Err(WordBodyError::MalformedUnderline),
                };
                items.push(item);
            }
            // CA elements
            _ if let Some(kind) = CAElementType::from_char(ch) => {
                chars.next();
                items.push(WordBodyItem::CaElement(kind, &body[i..i + ch.len_utf8()]));
            }
            // CA delimiters
            _ if let Some(kind) = CADelimiterType::from_char(ch) => {
                chars.next();
                items.push(WordBodyItem::CaDelimiter(kind, &body[i..i + ch.len_utf8()]));
            }
            // Text segment: everything else until a special char
            _ => {
                chars.next();
                // Consume the registry-owned continuation class. In particular,
                // a backslash starts a new segment rather than extending this one.
                while let Some(&(_, c)) = chars.peek() {
                    if !is_word_segment_rest_char(c) {
                        break;
                    }
                    chars.next();
                }
                let end = chars.peek().map_or(body.len(), |&(j, _)| j);
                items.push(WordBodyItem::Text(WrittenWordText::new(&body[i..end])?));
            }
        }
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards: Shortenings require observed closing parentheses and a nonempty segment.
    /// Kind: boundary
    /// Not a type: Word-body admission returns complete lexical components and explicit refusal
    ///   before incomplete shortening or underline markers can enter the parsed AST. Three compiled
    ///   reference words mutated to missing closing trailing open and empty segments exercise
    ///   native text admission.
    /// State: none
    /// Concurrency: none
    #[test]
    fn shortening_requires_observed_closing_delimiter() -> Result<(), Box<dyn std::error::Error>> {
        let reference =
            include_str!("../../../../corpus/reference/content/shortenings-in-words.cha");
        let mut checked = 0;
        for word in reference
            .lines()
            .filter(|line| line.starts_with('*'))
            .flat_map(str::split_whitespace)
            .filter(|word| word.contains('(') && word.contains(')'))
        {
            assert!(parse_word_body(word).is_ok(), "legal control: {word}");
            let missing_close = word.replace(')', "");
            assert!(matches!(
                parse_word_body(&missing_close),
                Err(WordBodyError::UnclosedShortening)
            ));
            let trailing_open = format!("{word}(");
            assert!(matches!(
                parse_word_body(&trailing_open),
                Err(WordBodyError::UnclosedShortening)
            ));
            let (prefix, shortening) = word
                .split_once('(')
                .ok_or("expected an opening parenthesis in the word")?;
            let (_, suffix) = shortening
                .split_once(')')
                .ok_or("expected a closing parenthesis in the shortening")?;
            let empty = format!("{prefix}(){suffix}");
            assert!(matches!(
                parse_word_body(&empty),
                Err(WordBodyError::EmptySegment(EmptyText))
            ));
            checked += 1;
        }
        assert_eq!(checked, 3);
        Ok(())
    }

    /// The public scanner refuses malformed structural controls rather than
    /// manufacturing lexical text. This is a scanner-boundary test, not a
    /// claim that the lexer emits malformed rich word tokens.
    /// Guards: Underline controls require a complete supported two-byte discriminator.
    /// Kind: boundary
    /// Not a type: Word-body admission returns complete lexical components and explicit refusal
    ///   before incomplete shortening or underline markers can enter the parsed AST. Both compiled
    ///   begin and end markers mutated to wrong or truncated discriminators exercise raw control
    ///   interpretation.
    /// State: none
    /// Concurrency: none
    #[test]
    fn underline_prefix_requires_its_structural_discriminator()
    -> Result<(), Box<dyn std::error::Error>> {
        use crate::{lexer::Lexer, token::Token};

        let reference = include_str!("../../../../corpus/reference/content/words-prosody.cha");
        let mut checked = std::collections::BTreeSet::new();
        for (token, _) in Lexer::new(reference, crate::lexer::COND_INITIAL) {
            let Token::Word { body, .. } = token else {
                continue;
            };
            if !body.contains('\u{0002}') {
                continue;
            }
            let admitted = parse_word_body(body)
                .map_err(|error| format!("expected the reference word body to parse: {error:?}"))?;
            assert!(admitted.iter().any(|item| matches!(
                item,
                WordBodyItem::UnderlineBegin(_) | WordBodyItem::UnderlineEnd(_)
            )));
            for marker in ["\u{0002}\u{0001}", "\u{0002}\u{0002}"] {
                if !body.contains(marker) {
                    continue;
                }
                let malformed = body.replace(marker, "\u{0002}x");
                assert!(
                    matches!(
                        parse_word_body(&malformed),
                        Err(WordBodyError::MalformedUnderline)
                    ),
                    "{malformed:?}"
                );
                checked.insert(marker);
            }
            let truncated = format!("{body}\u{0002}");
            assert!(matches!(
                parse_word_body(&truncated),
                Err(WordBodyError::MalformedUnderline)
            ));
        }
        assert_eq!(
            checked,
            std::collections::BTreeSet::from(["\u{0002}\u{0001}", "\u{0002}\u{0002}"]),
            "both marker kinds must come from the reference fixture"
        );
        Ok(())
    }
}
