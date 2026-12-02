//! Parsing for overlap-point tokens (`⌈`, `⌉`, `⌊`, `⌋` with optional indices).
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#OverlapMarkers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>

use crate::error::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError};
use crate::generated_views::{AsRawNode, OverlapPointNode, SourceBound};
use crate::model::{OverlapPoint, OverlapSpelling, UtteranceContent};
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
    let span = span_of(node);

    // The model's spelling reader reads the glyph and its optional index
    // digit, as both re2c paths do. The grammar reads a digit 1-9; the model
    // admits only 2-9, so `⌈1` is reported here (E373) and builds no point.
    match OverlapSpelling::read(text) {
        Some(Ok(spelling)) => {
            ParseOutcome::parsed(OverlapPoint::new(span, spelling.kind(), spelling.index()))
        }
        Some(Err(refused)) => {
            errors.report(
                ParseError::new(
                    ErrorCode::InvalidOverlapIndex,
                    DiagnosticLocation::new(span),
                    ErrorContext::new(source, span, text),
                    format!("Overlap index {} is invalid", refused.value()),
                )
                .with_suggestion("Overlap indices must be a single digit from 2 to 9"),
            );
            ParseOutcome::rejected()
        }
        // The grammar's token always starts with a glyph; a token that does
        // not is reported as before, empty or with its unknown character.
        None => {
            errors.report(match text.chars().next() {
                None => ParseError::new(
                    ErrorCode::TreeParsingError,
                    DiagnosticLocation::new(span),
                    ErrorContext::new(source, span, text),
                    "Empty overlap point token".to_string(),
                ),
                Some(other) => ParseError::new(
                    ErrorCode::UnbalancedOverlap,
                    DiagnosticLocation::new(span),
                    ErrorContext::new(source, span, text),
                    format!(
                        "Unknown overlap point marker '{}' (U+{:04X})",
                        other, other as u32
                    ),
                ),
            });
            ParseOutcome::rejected()
        }
    }
}
