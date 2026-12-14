//! Parsing for main-tier sign/gesture groups (`〔 ... 〕`), over the
//! generated typed traversal.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Sign_Group>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>

use crate::error::ErrorSink;
use crate::generated_views::{AsRawNode, MainSinGroupNode, SourceBound, SourceMember};
use crate::model::UtteranceContent;
use crate::parser::tree_parsing::parser_helpers::check_not_missing;
use crate::parser::typed_cst::report_admission;
use talkbank_model::ParseOutcome;

use super::Lowered;
use super::group::{Construct, lower_bracketed_contents};
use super::recovery::{Bracketed, Flank};
use tree_sitter::TreeCursor;

/// Parse a `main_sin_group` node into `UtteranceContent::SinGroup`.
///
/// Grammar: `seq(sin_begin_group, contents, sin_end_group)`. The delimiters
/// are structure, the contents go through the one shared walker, and a
/// group with no items is rejected. Sign groups carry no annotations.
pub(crate) fn parse_sin_group_content<'tree>(
    typed: SourceBound<'tree, '_, MainSinGroupNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> Bracketed<Lowered> {
    let mut past = Flank::none();
    let outcome = parse_sin_group_content_inner(typed, errors, &mut past, cursor);
    Bracketed::new(outcome, past)
}

/// [`parse_sin_group_content`], placing the stretches beside the item in `past`.
fn parse_sin_group_content_inner<'tree>(
    typed: SourceBound<'tree, '_, MainSinGroupNode<'tree>>,
    errors: &impl ErrorSink,
    past: &mut Flank,
    cursor: &mut TreeCursor<'tree>,
) -> ParseOutcome<Lowered> {
    const RULE: &str = "main_sin_group";
    let view = crate::generated_views::main_sin_group::SourceView::of(typed, cursor)
        .map_err(crate::CstFailure::from);
    let Ok(view) = report_admission(view, typed.raw_node(), errors) else {
        return ParseOutcome::Rejected;
    };
    let fields = view.body();
    match fields.sin_begin_group() {
        SourceMember::Present(_) => {}
        SourceMember::Missing(open) => {
            check_not_missing(open.raw_node(), errors, RULE);
            return ParseOutcome::Rejected;
        }
        SourceMember::Absent => return ParseOutcome::Rejected,
    }
    let ParseOutcome::Parsed(bracketed) = lower_bracketed_contents(
        view.walk(),
        fields.contents(),
        fields.sin_end_group(),
        Construct {
            rule: RULE,
            close_fault: crate::error::ErrorCode::UnparsableContent,
        },
        errors,
        past,
        cursor,
    ) else {
        return ParseOutcome::Rejected;
    };
    ParseOutcome::parsed(Lowered::Other(UtteranceContent::SinGroup(
        crate::model::SinGroup::new(
            crate::parser::node_span::span_of(typed.raw_node()),
            bracketed,
        ),
    )))
}
