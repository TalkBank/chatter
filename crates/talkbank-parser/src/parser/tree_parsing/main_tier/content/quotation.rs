//! Parsing for quoted main-tier segments, over the generated typed
//! traversal.
//!
//! A quotation's annotations are separate items of `contents` since the
//! lenient main-tier grammar; the typed pass attaches them.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#QuotationFollows_Linker>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Group_Scopes>

use crate::error::ErrorSink;
use crate::generated_views::{AsRawNode, QuotationNode, SourceBound, SourceMember};
use talkbank_model::ParseOutcome;
use tree_sitter::TreeCursor;

use super::Lowered;
use super::group::{Construct, lower_bracketed_contents};
use super::marker_chain::MarkerSeed;
use super::recovery::{Bracketed, Flank};
use crate::parser::node_span::span_of;
use crate::parser::tree_parsing::parser_helpers::check_not_missing;
use crate::parser::typed_cst::report_admission;

/// Lower a `quotation` node. The quote marks are structure, the contents go
/// through the one shared enclosed walk, and a quotation with no items is
/// rejected.
pub(crate) fn parse_quotation_content<'tree>(
    typed: SourceBound<'tree, '_, QuotationNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> Bracketed<Lowered> {
    let mut past = Flank::none();
    let outcome = parse_quotation_content_inner(typed, errors, &mut past, cursor);
    Bracketed::new(outcome, past)
}

/// [`parse_quotation_content`], placing the stretches beside the item in `past`.
fn parse_quotation_content_inner<'tree>(
    typed: SourceBound<'tree, '_, QuotationNode<'tree>>,
    errors: &impl ErrorSink,
    past: &mut Flank,
    cursor: &mut TreeCursor<'tree>,
) -> ParseOutcome<Lowered> {
    const RULE: &str = "quotation";
    let view = crate::generated_views::quotation::SourceView::of(typed, cursor)
        .map_err(crate::CstFailure::from);
    let Ok(view) = report_admission(view, typed.raw_node(), errors) else {
        return ParseOutcome::Rejected;
    };
    let fields = view.body();
    match fields.left_double_quote() {
        SourceMember::Present(_) => {}
        SourceMember::Missing(open) => {
            check_not_missing(open.raw_node(), errors, RULE);
            return ParseOutcome::Rejected;
        }
        SourceMember::Absent => return ParseOutcome::Rejected,
    }
    let ParseOutcome::Parsed(body) = lower_bracketed_contents(
        view.walk(),
        fields.contents(),
        fields.right_double_quote(),
        Construct {
            rule: RULE,
            close_fault: crate::error::ErrorCode::UnbalancedQuotation,
        },
        errors,
        past,
        cursor,
    ) else {
        return ParseOutcome::Rejected;
    };
    ParseOutcome::parsed(Lowered::Host(MarkerSeed::Quotation(
        crate::model::Quotation::new(span_of(typed.raw_node()), body),
    )))
}
