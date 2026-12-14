//! Nonword content parsing over source-bound generated traversal.
//!
//! Handles events (`&=action`) and the standalone zero/action (`0`). Other
//! spoken events (`&*SPEAKER`) belong to `base/other_spoken.rs`. A nonword's
//! annotations are separate items of `contents`; the typed pass attaches them.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Action_Code>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Group_Scopes>

use crate::error::ErrorSink;
use crate::generated_views::{
    AsRawNode, EventNode, NonwordNode, SourceBound, SourceMember, SourceSelectedMember, nonword,
};
use crate::model::{Action, Event, EventType};
use crate::parser::node_span::span_of;
use crate::parser::tree_parsing::parser_helpers::{check_not_missing, surface_view_displaced};
use crate::parser::typed_cst::{report_admission, selected_view_member};
use talkbank_model::ParseOutcome;

use super::Lowered;
use super::marker_chain::MarkerSeed;
use super::report_tree_shape;
use tree_sitter::TreeCursor;

/// Lower one `nonword` to the pass's host item.
pub(crate) fn parse_nonword<'tree>(
    typed: SourceBound<'tree, '_, NonwordNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> ParseOutcome<Lowered> {
    match nonword_core(typed, errors, cursor) {
        Some(seed) => ParseOutcome::parsed(Lowered::Host(seed)),
        None => ParseOutcome::Rejected,
    }
}

fn nonword_core<'tree>(
    typed: SourceBound<'tree, '_, NonwordNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> Option<MarkerSeed> {
    const RULE: &str = "nonword";
    let view = crate::generated_views::nonword::SourceView::of(typed, cursor)
        .map_err(crate::CstFailure::from);
    let view = report_admission(view, typed.raw_node(), errors).ok()?;
    surface_view_displaced(view.walk(), RULE, errors);
    use nonword::Choice0 as C;
    match view.body() {
        C::Alternative0(member @ SourceSelectedMember::Present(_)) => report_admission(
            selected_view_member::<EventNode>(member, RULE),
            typed.raw_node(),
            errors,
        )
        .ok()
        .and_then(|event| event_of(event, errors, cursor)),
        C::Alternative1(SourceSelectedMember::Present(zero)) => {
            Some(MarkerSeed::Action(Action::new(span_of(zero.raw_node()))))
        }
        C::Alternative0(SourceSelectedMember::Missing(node))
        | C::Alternative1(SourceSelectedMember::Missing(node)) => {
            check_not_missing(node.raw_node(), errors, RULE);
            None
        }
        C::Absent => None,
    }
}

fn event_of<'tree>(
    event: SourceBound<'tree, '_, EventNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> Option<MarkerSeed> {
    const RULE: &str = "event";
    let view = crate::generated_views::event::SourceView::of(event, cursor)
        .map_err(crate::CstFailure::from);
    let view = report_admission(view, event.raw_node(), errors).ok()?;
    surface_view_displaced(view.walk(), RULE, errors);
    let description = match view.body().description() {
        SourceMember::Present(description) => description,
        SourceMember::Missing(node) => {
            check_not_missing(node.raw_node(), errors, RULE);
            return None;
        }
        SourceMember::Absent => return None,
    };
    let raw = event.raw_node();
    let event_type = match EventType::new(description.text()) {
        Ok(event_type) => event_type,
        Err(error) => {
            report_tree_shape(raw, error.to_string(), errors);
            return None;
        }
    };
    Some(MarkerSeed::Event(Event::new(span_of(raw), event_type)))
}
