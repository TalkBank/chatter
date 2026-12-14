//! Parsing for angle-bracket groups (`< ... >`), over the generated typed
//! traversal.
//!
//! A group's annotations are separate items of `contents` since the lenient
//! main-tier grammar; the typed pass attaches them and requires at least one.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Group>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Annotations>

use crate::error::ErrorSink;
use crate::generated_views::{AsRawNode, GroupNode, SourceBound, SourceMember};
use crate::model::Group;
use talkbank_model::{ParseOutcome, Span};
use tree_sitter::TreeCursor;

use super::super::Lowered;
use super::super::marker_chain::MarkerSeed;
use super::super::recovery::{Bracketed, Flank};
use super::contents::{Construct, lower_bracketed_contents};
use crate::parser::tree_parsing::parser_helpers::check_not_missing;
use crate::parser::typed_cst::report_admission;

/// Parse one `group` node into the pass's host item.
///
/// Grammar: `seq(less_than, field('content', contents), greater_than)`. The
/// delimiters are structure, the contents go through the one shared enclosed
/// walk, and a group with no items is rejected.
pub(crate) fn parse_group_content<'tree>(
    typed: SourceBound<'tree, '_, GroupNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> Bracketed<Lowered> {
    let mut past = Flank::none();
    let outcome = parse_group_content_inner(typed, errors, &mut past, cursor);
    Bracketed::new(outcome, past)
}

/// [`parse_group_content`], placing the stretches beside the item in `past`.
fn parse_group_content_inner<'tree>(
    typed: SourceBound<'tree, '_, GroupNode<'tree>>,
    errors: &impl ErrorSink,
    past: &mut Flank,
    cursor: &mut TreeCursor<'tree>,
) -> ParseOutcome<Lowered> {
    const RULE: &str = "group";
    let view = crate::generated_views::group::SourceView::of(typed, cursor)
        .map_err(crate::CstFailure::from);
    let Ok(view) = report_admission(view, typed.raw_node(), errors) else {
        return ParseOutcome::Rejected;
    };
    let fields = view.body();
    let open = match fields.less_than() {
        SourceMember::Present(open) => open.raw_node().start_byte(),
        SourceMember::Missing(open) => {
            check_not_missing(open.raw_node(), errors, RULE);
            return ParseOutcome::Rejected;
        }
        SourceMember::Absent => return ParseOutcome::Rejected,
    };
    let close = fields.greater_than();
    let end = match close {
        SourceMember::Present(close) | SourceMember::Missing(close) => close.raw_node().end_byte(),
        SourceMember::Absent => return ParseOutcome::Rejected,
    };
    let ParseOutcome::Parsed(bracketed) = lower_bracketed_contents(
        view.walk(),
        fields.content(),
        close,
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
    ParseOutcome::parsed(Lowered::Host(MarkerSeed::Group(Group::new(
        Span::new(open, end),
        bracketed,
    ))))
}
