//! The utterance-end node for `main_tier` conversion.
//!
//! The terminator, postcodes and terminal bullet are ordinary items of
//! `contents` since the lenient main-tier grammar, read by the typed pass in
//! [`super::super::super::content::attach`]. `utterance_end` is the newline,
//! so this module only admits it and reports anything recovery placed inside
//! it.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Terminators>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Postcodes>

use crate::error::ErrorSink;
use crate::generated_views::{
    AsRawNode, Placement, Recovery, SourceBound, SourceWalk, UtteranceEndNode,
};
use crate::parser::tree_parsing::parser_helpers::surface_displaced_node;

use super::super::super::content::classify_main_tier_recovery;
use tree_sitter::TreeCursor;

/// Admit the tier's `utterance_end` and report what recovery placed in it.
pub(super) fn parse_utterance_end<'tree>(
    typed: SourceBound<'tree, '_, UtteranceEndNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> Result<(), crate::CstFailure> {
    const RULE: &str = "utterance_end";
    let view = crate::generated_views::utterance_end::SourceView::of(typed, cursor)
        .map_err(crate::CstFailure::from)?;
    report_unplaced_ending(view.walk(), RULE, errors);
    Ok(())
}

fn report_unplaced_ending<R>(walk: &SourceWalk<'_, '_, R>, rule: &str, errors: &impl ErrorSink) {
    for &(node, placement) in walk.children() {
        match placement {
            Placement::Listed(Recovery::Error) => {
                errors.report(classify_main_tier_recovery(node.raw_node(), node.source()));
            }
            Placement::Listed(Recovery::Unexpected) => {
                surface_displaced_node(node.language_node(), node.source(), rule, errors);
            }
            Placement::Placed { .. } | Placement::Extra => {}
        }
    }
}
