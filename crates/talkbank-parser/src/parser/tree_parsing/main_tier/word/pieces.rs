//! The pieces of a word body: one enum over the thirteen leaf tokens, the
//! exhaustive lowerings from the generated traversal's position choices,
//! and the one conversion of a piece to its `WordContent`.

use crate::error::ErrorSink;
use crate::generated_views::{
    AsRawNode, CaDelimiterNode, CaElementNode, LengtheningNode, OverlapPointNode, PlusNode,
    ShorteningNode, SourceBound, SourceMember, StressMarkerNode, SyllablePauseNode, TildeNode,
    UnderlineBeginNode, UnderlineEndNode, UnderscoreNode, WordSegmentNode, shortening,
};
use crate::parser::node_span::span_of;
use crate::parser::tree_parsing::main_tier::content::{
    parse_overlap_point_token, report_tree_shape,
};
use crate::parser::tree_parsing::parser_helpers::{
    parse_ca_delimiter_node, parse_ca_element_node, surface_view_displaced,
};
use crate::parser::typed_cst::{ReportedCstFailure, report_admission};
use talkbank_model::ParseOutcome;
use talkbank_model::content::word::{
    ShorteningItem, ShorteningMarker, UnderlineMarker, WordCliticBoundary, WordCompoundMarker,
    WordLengthening, WordLinkageMarker, WordShortening, WordStressMarker, WordStressMarkerType,
    WordSyllablePause, WrittenWordBodyBuilder, WrittenWordText,
};

/// One piece of a word body, whichever of the grammar's positions it came
/// through.
///
/// `word_body` is two sequences (segment-initial and marker-initial), each
/// a first position followed by a repeat, and the generated traversal names
/// the choice at every position separately, including the part of each
/// compound join (`_compound_join`, a `+` run and the part it joins). This
/// is their one set of thirteen leaves, so the conversion of a leaf is
/// written once; the `From` impls below are the exhaustive lowerings, and a
/// new leaf in the grammar breaks them at compile time.
#[derive(Debug, Clone, Copy)]
pub(super) enum Piece<'tree, 'source> {
    Segment(SourceBound<'tree, 'source, WordSegmentNode<'tree>>),
    Shortening(SourceBound<'tree, 'source, ShorteningNode<'tree>>),
    Stress(SourceBound<'tree, 'source, StressMarkerNode<'tree>>),
    Lengthening(SourceBound<'tree, 'source, LengtheningNode<'tree>>),
    Overlap(SourceBound<'tree, 'source, OverlapPointNode<'tree>>),
    CaElement(SourceBound<'tree, 'source, CaElementNode<'tree>>),
    CaDelimiter(SourceBound<'tree, 'source, CaDelimiterNode<'tree>>),
    UnderlineBegin(SourceBound<'tree, 'source, UnderlineBeginNode<'tree>>),
    UnderlineEnd(SourceBound<'tree, 'source, UnderlineEndNode<'tree>>),
    SyllablePause(SourceBound<'tree, 'source, SyllablePauseNode<'tree>>),
    Tilde(SourceBound<'tree, 'source, TildeNode<'tree>>),
    Underscore(SourceBound<'tree, 'source, UnderscoreNode<'tree>>),
    Plus(SourceBound<'tree, 'source, PlusNode<'tree>>),
}

enum ShorteningPiece<'tree, 'source> {
    Segment(SourceBound<'tree, 'source, WordSegmentNode<'tree>>),
    Underscore(SourceBound<'tree, 'source, UnderscoreNode<'tree>>),
}

/// One item of a shortening's body: word text, or a linkage join. Text the
/// model refuses (empty, which the grammar's token cannot be) is reported
/// and left out.
fn shortening_item(
    piece: ShorteningPiece<'_, '_>,
    errors: &impl ErrorSink,
) -> Option<ShorteningItem> {
    match piece {
        ShorteningPiece::Segment(segment) => match WrittenWordText::new(segment.text()) {
            Ok(text) => Some(ShorteningItem::text(text)),
            Err(refusal) => {
                report_tree_shape(
                    segment.raw_node(),
                    format!("shortening word_segment is not word text: {refusal}"),
                    segment.source(),
                    errors,
                );
                None
            }
        },
        ShorteningPiece::Underscore(underscore) => Some(ShorteningItem::Linkage(
            WordLinkageMarker::new(span_of(underscore.raw_node())),
        )),
    }
}

/// Convert one word piece to its `WordContent`, or report why it has none.
///
/// The leaf tokens are single characters or character runs by grammar, so
/// the "empty" and "unknown" arms below are unreachable from a parse; they
/// are reported rather than silently skipped, which is what the old walk
/// did with them.
pub(super) fn push_piece(
    piece: Piece<'_, '_>,
    errors: &impl ErrorSink,
    items: &mut WrittenWordBodyBuilder,
) -> Result<(), ReportedCstFailure> {
    match piece {
        Piece::Segment(node) => {
            let raw = node.raw_node();
            let source = node.source();
            let text = node.text();
            // The grammar's word_segment token refuses every join, so only
            // an empty token is not word text; and its overlap_point token
            // takes a following index digit, so no segment after an
            // unindexed point begins with one. Either is a tree fault.
            let appended = WrittenWordText::new(text)
                .map_err(|refusal| format!("word_segment token is not word text: {refusal}"))
                .and_then(|text| {
                    items.push_text(text).map_err(|refusal| {
                        format!("word_segment token cannot follow its overlap point: {refusal}")
                    })
                });
            if let Err(message) = appended {
                report_tree_shape(raw, message, source, errors);
            }
        }
        Piece::Shortening(node) => {
            const RULE: &str = "shortening";
            let view = crate::generated_views::shortening::SourceView::of(node)
                .map_err(crate::CstFailure::from);
            let view = report_admission(view, node.raw_node(), node.source(), errors)?;
            surface_view_displaced(view.walk(), RULE, errors);
            let fields = view.body();
            let parenthesis = |member| match member {
                SourceMember::Present(token) => Some(span_of(token.raw_node())),
                SourceMember::Missing(_) | SourceMember::Absent => None,
            };
            macro_rules! item {
                ($choice:ident, $value:expr) => {
                    match $value {
                        shortening::$choice::Alternative0(SourceMember::Present(node)) => node
                            .typed::<WordSegmentNode>()
                            .map(ShorteningPiece::Segment)
                            .and_then(|piece| shortening_item(piece, errors)),
                        shortening::$choice::Alternative1(SourceMember::Present(node)) => node
                            .typed::<UnderscoreNode>()
                            .map(ShorteningPiece::Underscore)
                            .and_then(|piece| shortening_item(piece, errors)),
                        shortening::$choice::Alternative0(
                            SourceMember::Missing(_) | SourceMember::Absent,
                        )
                        | shortening::$choice::Alternative1(
                            SourceMember::Missing(_) | SourceMember::Absent,
                        )
                        | shortening::$choice::Absent => None,
                    }
                };
            }
            let first = item!(Choice0, fields.part1());
            match (
                parenthesis(fields.part0()),
                first,
                parenthesis(fields.part3()),
            ) {
                (Some(open), Some(first), Some(close)) => {
                    let rest = fields
                        .part2()
                        .iter()
                        .filter_map(|member| item!(Choice1, member));
                    items.push_shortening(WordShortening::from_written(
                        ShorteningMarker::new(open),
                        first,
                        rest,
                        ShorteningMarker::new(close),
                    ));
                }
                (None, _, _) | (_, None, _) | (_, _, None) => report_tree_shape(
                    node.raw_node(),
                    "Shortening without both parentheses and a body".to_string(),
                    node.source(),
                    errors,
                ),
            }
        }
        Piece::Stress(node) => {
            let raw = node.raw_node();
            let source = node.source();
            let text = node.text();
            let marker_type = match text.chars().next() {
                Some('\u{02C8}') => WordStressMarkerType::Primary,
                Some('\u{02CC}') => WordStressMarkerType::Secondary,
                // The token is `choice('\u{02C8}', '\u{02CC}')`: one of the
                // two characters, exactly. Widening the token without a new
                // arm here would drop the piece with this report.
                other => {
                    report_tree_shape(
                        raw,
                        format!("Unknown stress marker {other:?}"),
                        source,
                        errors,
                    );
                    return Ok(());
                }
            };
            items.push_stress(WordStressMarker {
                marker_type,
                location: span_of(raw).into(),
            });
        }
        Piece::Lengthening(node) => {
            let raw = node.raw_node();
            let text = node.text();
            // The grammar's lengthening token consists only of colons. A
            // failed extraction already reports its error; do not turn its
            // empty fallback into an invented one-colon marker.
            // The token is a maximal run of colons, so no lengthening comes
            // right after another; one that did is a tree fault.
            if let Some(count) = std::num::NonZeroUsize::new(text.len())
                && let Err(refusal) =
                    items.push_lengthening(WordLengthening::with_count(span_of(raw), count))
            {
                report_tree_shape(
                    raw,
                    format!("lengthening token cannot follow a lengthening: {refusal}"),
                    node.source(),
                    errors,
                );
            }
        }
        Piece::Overlap(node) => {
            // An overlap marker inside a word (`butt⌈er⌉`): the same token as
            // a standalone one, decoded by the same function.
            if let ParseOutcome::Parsed(point) = parse_overlap_point_token(node, errors) {
                items.push_overlap(point);
            }
        }
        Piece::CaElement(node) => {
            if let ParseOutcome::Parsed(element) = parse_ca_element_node(node, errors) {
                items.push_ca_element(element);
            }
        }
        Piece::CaDelimiter(node) => {
            if let ParseOutcome::Parsed(delimiter) = parse_ca_delimiter_node(node, errors) {
                items.push_ca_delimiter(delimiter);
            }
        }
        Piece::UnderlineBegin(node) => {
            items.push_underline_begin(UnderlineMarker::new(span_of(node.raw_node())));
        }
        Piece::UnderlineEnd(node) => {
            items.push_underline_end(UnderlineMarker::new(span_of(node.raw_node())));
        }
        Piece::SyllablePause(node) => {
            items.push_syllable_pause(WordSyllablePause::new(span_of(node.raw_node())));
        }
        Piece::Tilde(node) => {
            items.push_clitic(WordCliticBoundary::new(span_of(node.raw_node())));
        }
        Piece::Underscore(node) => {
            items.push_linkage(WordLinkageMarker::new(span_of(node.raw_node())));
        }
        Piece::Plus(node) => items.push_compound(WordCompoundMarker {
            location: span_of(node.raw_node()).into(),
        }),
    }
    Ok(())
}
