//! Parsing for long-feature markers in base content, over the generated
//! typed traversal.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Group_Scopes>

use super::labeled_marker::MarkerSource;
use crate::error::ErrorSink;
use crate::generated_views::{
    AsRawNode, LongFeatureBeginNode, LongFeatureEndNode, LongFeatureNode, SourceBound, long_feature,
};
use crate::model::UtteranceContent;
use crate::parser::tree_parsing::parser_helpers::surface_view_displaced;
use crate::parser::typed_cst::{report_admission, selected_view_member};
use talkbank_model::ParseOutcome;
use tree_sitter::TreeCursor;

pub(crate) fn parse_long_feature<'tree>(
    typed: SourceBound<'tree, '_, LongFeatureNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> ParseOutcome<UtteranceContent> {
    const RULE: &str = "long_feature";
    let view = crate::generated_views::long_feature::SourceView::of(typed, cursor)
        .map_err(crate::CstFailure::from);
    let Ok(view) = report_admission(view, typed.raw_node(), errors) else {
        return ParseOutcome::Rejected;
    };
    surface_view_displaced(view.walk(), RULE, errors);
    let marker = match view.body() {
        long_feature::Choice0::Alternative0(member) => {
            selected_view_member::<LongFeatureBeginNode>(member, RULE)
                .map(MarkerSource::LongFeatureBegin)
        }
        long_feature::Choice0::Alternative1(member) => {
            selected_view_member::<LongFeatureEndNode>(member, RULE)
                .map(MarkerSource::LongFeatureEnd)
        }
        long_feature::Choice0::Absent => return ParseOutcome::Rejected,
    };
    match report_admission(marker, typed.raw_node(), errors) {
        Ok(marker) => marker.parse(errors, cursor),
        Err(_) => ParseOutcome::Rejected,
    }
}
