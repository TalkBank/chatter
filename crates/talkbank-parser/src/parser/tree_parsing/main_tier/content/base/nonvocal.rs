//! Parsing for nonvocal markers in base content, over the generated typed
//! traversal.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Group_Scopes>

use super::labeled_marker::MarkerSource;
use crate::error::ErrorSink;
use crate::generated_views::{
    AsRawNode, NonvocalBeginNode, NonvocalEndNode, NonvocalNode, NonvocalSimpleNode, SourceBound,
    nonvocal,
};
use crate::model::UtteranceContent;
use crate::parser::tree_parsing::parser_helpers::surface_view_displaced;
use crate::parser::typed_cst::{report_admission, required_view_member};
use talkbank_model::ParseOutcome;

pub(crate) fn parse_nonvocal<'tree>(
    typed: SourceBound<'tree, '_, NonvocalNode<'tree>>,
    errors: &impl ErrorSink,
) -> ParseOutcome<UtteranceContent> {
    const RULE: &str = "nonvocal";
    let view =
        crate::generated_views::nonvocal::SourceView::of(typed).map_err(crate::CstFailure::from);
    let Ok(view) = report_admission(view, typed.raw_node(), typed.source(), errors) else {
        return ParseOutcome::Rejected;
    };
    surface_view_displaced(view.walk(), RULE, errors);
    let marker = match view.body() {
        nonvocal::Choice0::Alternative0(member) => {
            required_view_member::<NonvocalBeginNode>(member, RULE, "NonvocalBegin")
                .map(MarkerSource::NonvocalBegin)
        }
        nonvocal::Choice0::Alternative1(member) => {
            required_view_member::<NonvocalEndNode>(member, RULE, "NonvocalEnd")
                .map(MarkerSource::NonvocalEnd)
        }
        nonvocal::Choice0::Alternative2(member) => {
            required_view_member::<NonvocalSimpleNode>(member, RULE, "NonvocalSimple")
                .map(MarkerSource::NonvocalSimple)
        }
        nonvocal::Choice0::Absent => return ParseOutcome::Rejected,
    };
    match report_admission(marker, typed.raw_node(), typed.source(), errors) {
        Ok(marker) => marker.parse(errors),
        Err(_) => ParseOutcome::Rejected,
    }
}
