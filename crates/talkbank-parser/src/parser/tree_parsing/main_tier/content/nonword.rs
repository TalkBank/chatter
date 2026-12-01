//! Nonword content parsing over source-bound generated traversal.
//!
//! Handles events (`&=action`) and the standalone zero/action (`0`). Other
//! spoken events (`&*SPEAKER`) belong to `base/other_spoken.rs`.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Action_Code>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Group_Scopes>

use crate::error::ErrorSink;
use crate::generated_views::{
    AsRawNode, BaseAnnotationsNode, EventNode, NonwordNode, NonwordWithOptionalAnnotationsNode,
    SourceBound, SourceMember, nonword,
};
use crate::model::{Action, Event, EventType, UtteranceContent};
use crate::parser::node_span::span_of;
use crate::parser::tree_parsing::parser_helpers::{check_not_missing, surface_view_displaced};
use crate::parser::typed_cst::{optional_view_member, report_admission, required_view_member};
use talkbank_model::ParseOutcome;

use super::super::annotations::parse_scoped_annotations;
use super::marker_chain::{MarkerSeed, fold_marker_chain};
use super::report_tree_shape;

pub(crate) fn parse_nonword_content<'tree>(
    typed: SourceBound<'tree, '_, NonwordWithOptionalAnnotationsNode<'tree>>,
    errors: &impl ErrorSink,
) -> ParseOutcome<UtteranceContent> {
    const RULE: &str = "nonword_with_optional_annotations";
    let view = crate::generated_views::nonword_with_optional_annotations::SourceView::of(typed)
        .map_err(crate::CstFailure::from);
    let node = typed.raw_node();
    let source = typed.source();
    let Ok(view) = report_admission(view, node, source, errors) else {
        return ParseOutcome::Rejected;
    };
    let fields = view.body();
    let core = report_admission(
        required_view_member::<NonwordNode>(fields.nonword(), RULE, "nonword"),
        node,
        source,
        errors,
    )
    .ok()
    .and_then(|nonword| nonword_core(nonword, errors));
    let markers = report_admission(
        optional_view_member::<BaseAnnotationsNode>(fields.annotations(), RULE, "annotations"),
        node,
        source,
        errors,
    );
    surface_view_displaced(view.walk(), RULE, errors);
    let Ok(markers) = markers else {
        return ParseOutcome::Rejected;
    };
    let markers = match markers
        .map(|node| parse_scoped_annotations(node, errors))
        .transpose()
    {
        Ok(markers) => markers.unwrap_or_default(),
        Err(_) => return ParseOutcome::Rejected,
    };
    ParseOutcome::from(core.map(|core| fold_marker_chain(core, markers, span_of(node))))
}

fn nonword_core<'tree>(
    typed: SourceBound<'tree, '_, NonwordNode<'tree>>,
    errors: &impl ErrorSink,
) -> Option<MarkerSeed> {
    const RULE: &str = "nonword";
    let view =
        crate::generated_views::nonword::SourceView::of(typed).map_err(crate::CstFailure::from);
    let view = report_admission(view, typed.raw_node(), typed.source(), errors).ok()?;
    surface_view_displaced(view.walk(), RULE, errors);
    use nonword::Choice0 as C;
    match view.body() {
        C::Alternative0(member @ SourceMember::Present(_)) => report_admission(
            required_view_member::<EventNode>(member, RULE, "event"),
            typed.raw_node(),
            typed.source(),
            errors,
        )
        .ok()
        .and_then(|event| event_of(event, errors)),
        C::Alternative1(SourceMember::Present(zero)) => {
            Some(MarkerSeed::Action(Action::new(span_of(zero.raw_node()))))
        }
        C::Alternative0(SourceMember::Missing(node))
        | C::Alternative1(SourceMember::Missing(node)) => {
            check_not_missing(node.raw_node(), node.source(), errors, RULE);
            None
        }
        C::Alternative0(SourceMember::Absent)
        | C::Alternative1(SourceMember::Absent)
        | C::Absent => None,
    }
}

fn event_of<'tree>(
    event: SourceBound<'tree, '_, EventNode<'tree>>,
    errors: &impl ErrorSink,
) -> Option<MarkerSeed> {
    const RULE: &str = "event";
    let view =
        crate::generated_views::event::SourceView::of(event).map_err(crate::CstFailure::from);
    let view = report_admission(view, event.raw_node(), event.source(), errors).ok()?;
    surface_view_displaced(view.walk(), RULE, errors);
    let description = match view.body().description() {
        SourceMember::Present(description) => description,
        SourceMember::Missing(node) => {
            check_not_missing(node.raw_node(), node.source(), errors, RULE);
            return None;
        }
        SourceMember::Absent => return None,
    };
    let raw = event.raw_node();
    let event_type = match EventType::new(description.text()) {
        Ok(event_type) => event_type,
        Err(error) => {
            report_tree_shape(raw, error.to_string(), event.source(), errors);
            return None;
        }
    };
    Some(MarkerSeed::Event(Event::new(span_of(raw), event_type)))
}
