//! Parsing for overlap-point tokens (`⌈`, `⌉`, `⌊`, `⌋` with optional indices).
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#OverlapMarkers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>

use crate::error::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError};
use crate::generated_views::{AsRawNode, OverlapPointNode, SourceBound};
use crate::model::{OverlapIndex, OverlapPoint, OverlapPointKind, UtteranceContent};
use crate::parser::node_span::span_of;
use talkbank_model::ParseOutcome;

/// Converts one overlap-point token node into `UtteranceContent`.
///
/// **Grammar Rule:**
/// ```text
/// overlap_point: $ => token(prec(5, /[\u2308\u2309\u230A\u230B][1-9]?/))
/// ```
///
/// **Atomic token structure:**
/// - Overlap markers are single atomic tokens (e.g., "⌈", "⌊2", "⌉3")
/// - Index is embedded in the token text, not a separate child node
/// - Parser extracts marker kind and optional index from token text; an
///   index outside 2-9 is reported (E373) and the token builds no point
pub(crate) fn parse_overlap_point<'tree>(
    typed: SourceBound<'tree, '_, OverlapPointNode<'tree>>,
    errors: &impl ErrorSink,
) -> ParseOutcome<UtteranceContent> {
    match parse_overlap_point_token(typed, errors) {
        ParseOutcome::Parsed(point) => ParseOutcome::parsed(UtteranceContent::OverlapPoint(point)),
        ParseOutcome::Rejected => ParseOutcome::rejected(),
    }
}

/// The overlap point an `overlap_point` token names, wherever the token
/// sits: as a content item of its own (the caller above) or inside a word,
/// as in `butt⌈er⌉`, where the word converter used to keep a second copy of
/// the marker table with a `TopOverlapBegin` fallback for a character the
/// grammar cannot produce.
pub(crate) fn parse_overlap_point_token<'tree>(
    typed: SourceBound<'tree, '_, OverlapPointNode<'tree>>,
    errors: &impl ErrorSink,
) -> ParseOutcome<OverlapPoint> {
    let node = typed.raw_node();
    let source = typed.source();
    let text = typed.text();

    let mut chars = text.chars();

    // First character: overlap marker (⌈⌉⌊⌋)
    let marker = match chars.next() {
        Some(c) => c,
        None => {
            errors.report(ParseError::new(
                ErrorCode::TreeParsingError,
                DiagnosticLocation::new(span_of(node)),
                ErrorContext::new(source, span_of(node), text),
                "Empty overlap point token".to_string(),
            ));
            return ParseOutcome::rejected();
        }
    };

    // Map marker character to kind
    let kind = match marker {
        '\u{2308}' => OverlapPointKind::TopOverlapBegin, // ⌈
        '\u{2309}' => OverlapPointKind::TopOverlapEnd,   // ⌉
        '\u{230A}' => OverlapPointKind::BottomOverlapBegin, // ⌊
        '\u{230B}' => OverlapPointKind::BottomOverlapEnd, // ⌋
        other => {
            errors.report(ParseError::new(
                ErrorCode::UnbalancedOverlap,
                DiagnosticLocation::new(span_of(node)),
                ErrorContext::new(source, span_of(node), text),
                format!(
                    "Unknown overlap point marker '{}' (U+{:04X})",
                    other, other as u32
                ),
            ));
            return ParseOutcome::rejected();
        }
    };

    // Second character (optional): the index digit. The grammar reads 1-9;
    // the model admits only 2-9, so `⌈1` is reported here (E373) and builds
    // no point.
    let span = span_of(node);
    let index = match chars.next().and_then(|digit_char| digit_char.to_digit(10)) {
        None => None,
        Some(digit) => match OverlapIndex::new(digit) {
            Ok(index) => Some(index),
            Err(refused) => {
                errors.report(
                    ParseError::new(
                        ErrorCode::InvalidOverlapIndex,
                        DiagnosticLocation::new(span),
                        ErrorContext::new(source, span, text),
                        format!("Overlap index {} is invalid", refused.value()),
                    )
                    .with_suggestion("Overlap indices must be a single digit from 2 to 9"),
                );
                return ParseOutcome::rejected();
            }
        },
    };

    ParseOutcome::parsed(OverlapPoint::new(span, kind, index))
}
