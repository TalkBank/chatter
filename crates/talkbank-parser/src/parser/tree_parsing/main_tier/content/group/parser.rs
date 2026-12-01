//! Parsing for annotated angle-bracket groups (`< ... >[...]`), over the
//! generated typed traversal.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Group>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Annotations>

use crate::error::ErrorSink;
use crate::generated_views::{
    AsRawNode, BaseAnnotationsNode, GroupWithAnnotationsNode, SourceBound, SourceMember,
};
use crate::model::{Group, UtteranceContent};
use talkbank_model::{ParseOutcome, Span};

use super::super::super::annotations::parse_scoped_annotations;
use super::super::marker_chain::{MarkerSeed, fold_marker_chain};
use super::super::recovery::{Bracketed, Flank};
use super::contents::lower_bracketed_contents;
use crate::parser::node_span::span_of;
use crate::parser::typed_cst::{report_admission, required_view_member};

/// Parse one `group_with_annotations` node into group utterance content, preserving the `<...>[...]` semantics.
///
/// Grammar: `seq(less_than, field('content', contents), greater_than,
/// field('annotations', base_annotations))`. `extract_group_with_annotations`
/// places the four in typed slots; the delimiters are structure, the
/// contents go through the one shared walker, and the annotations fold onto
/// the group through `fold_marker_chain`, giving a bare `Group` or an
/// `AnnotatedGroup`. A group with no items is rejected. Until 2026-09-08
/// this walked the children by index and `node.kind()`, with a reporter per
/// position that only an ERROR at that position ever reached.
pub(crate) fn parse_group_content<'tree>(
    typed: SourceBound<'tree, '_, GroupWithAnnotationsNode<'tree>>,
    errors: &impl ErrorSink,
) -> Bracketed<UtteranceContent> {
    let mut past = Flank::none();
    let outcome = parse_group_content_inner(typed, errors, &mut past);
    Bracketed::new(outcome, past)
}

/// [`parse_group_content`], placing the stretches beside the item in `past`.
fn parse_group_content_inner<'tree>(
    typed: SourceBound<'tree, '_, GroupWithAnnotationsNode<'tree>>,
    errors: &impl ErrorSink,
    past: &mut Flank,
) -> ParseOutcome<UtteranceContent> {
    const RULE: &str = "group_with_annotations";
    let view = crate::generated_views::group_with_annotations::SourceView::of(typed)
        .map_err(crate::CstFailure::from);
    let Ok(view) = report_admission(view, typed.raw_node(), typed.source(), errors) else {
        return ParseOutcome::Rejected;
    };
    let fields = view.body();
    let open = match fields.less_than() {
        SourceMember::Present(open) | SourceMember::Missing(open) => open.raw_node().start_byte(),
        SourceMember::Absent => return ParseOutcome::Rejected,
    };
    let close = fields.greater_than();
    let end = match close {
        SourceMember::Present(close) | SourceMember::Missing(close) => close.raw_node().end_byte(),
        SourceMember::Absent => return ParseOutcome::Rejected,
    };
    let annotations = report_admission(
        required_view_member::<BaseAnnotationsNode>(fields.annotations(), RULE, "annotations"),
        typed.raw_node(),
        typed.source(),
        errors,
    );
    let contents =
        lower_bracketed_contents(view.walk(), fields.content(), close, RULE, errors, past);
    let markers = annotations
        .ok()
        .map(|node| parse_scoped_annotations(node, errors));
    let (ParseOutcome::Parsed(bracketed), Some(Ok(markers))) = (contents, markers) else {
        return ParseOutcome::Rejected;
    };
    let span = span_of(typed.raw_node());
    let brackets = Span::new(open, end);
    let group = Group::new(brackets, bracketed);

    ParseOutcome::parsed(fold_marker_chain(MarkerSeed::Group(group), markers, span))
}
