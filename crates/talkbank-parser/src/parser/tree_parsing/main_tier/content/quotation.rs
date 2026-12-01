//! Parsing for quoted main-tier segments, over the generated typed
//! traversal.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#QuotationFollows_Linker>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Group_Scopes>

use crate::error::ErrorSink;
use crate::generated_views::{
    AsRawNode, QuotationNode, QuotationWithOptionalAnnotationsNode, SourceBound,
};
use crate::model::UtteranceContent;
use talkbank_model::ParseOutcome;

use super::group::lower_bracketed_contents;
use super::recovery::{Bracketed, Flank, keep_view_beside};
use crate::generated_views::BaseAnnotationsNode;
use crate::parser::node_span::span_of;
use crate::parser::typed_cst::{optional_view_member, report_admission, required_view_member};

/// Parse a bare `quotation` node.
///
/// Grammar: `seq(left_double_quote, contents, right_double_quote)`. The
/// quote marks are structure, the contents go through the one shared
/// walker, and a quotation with no items is rejected.
///
/// PRIVATE to this module since 2026-08-26. It was `pub(crate)` and reached
/// from four `node.kind()` dispatch arms, and those arms became unreachable
/// when `content_item` stopped offering a bare `quotation`: `$.quotation` now
/// has exactly ONE parent in the grammar (`quotation_with_optional_annotations`,
/// verified against `node-types.json`, not by reading the JS). Narrowing the
/// visibility is what makes that structural fact hold, rather than leaving four
/// callers that a future grammar change could quietly revive.
fn parse_quotation_content<'tree>(
    typed: SourceBound<'tree, '_, QuotationNode<'tree>>,
    errors: &impl ErrorSink,
    past: &mut Flank,
) -> ParseOutcome<crate::model::Quotation> {
    const RULE: &str = "quotation";
    let view =
        crate::generated_views::quotation::SourceView::of(typed).map_err(crate::CstFailure::from);
    let Ok(view) = report_admission(view, typed.raw_node(), typed.source(), errors) else {
        return ParseOutcome::Rejected;
    };
    let fields = view.body();
    lower_bracketed_contents(
        view.walk(),
        fields.contents(),
        fields.right_double_quote(),
        RULE,
        errors,
        past,
    )
    .map(|body| crate::model::Quotation::new(span_of(typed.raw_node()), body))
}

/// Fold optional source-bound annotations over one admitted quotation.
pub(crate) fn parse_quotation_with_annotations_content<'tree>(
    typed: SourceBound<'tree, '_, QuotationWithOptionalAnnotationsNode<'tree>>,
    errors: &impl ErrorSink,
) -> Bracketed<UtteranceContent> {
    let mut past = Flank::none();
    let outcome = parse_quotation_with_annotations_content_inner(typed, errors, &mut past);
    Bracketed::new(outcome, past)
}

/// [`parse_quotation_with_annotations_content`], placing the stretches beside the item in `past`.
fn parse_quotation_with_annotations_content_inner<'tree>(
    typed: SourceBound<'tree, '_, QuotationWithOptionalAnnotationsNode<'tree>>,
    errors: &impl ErrorSink,
    past: &mut Flank,
) -> ParseOutcome<UtteranceContent> {
    const RULE: &str = "quotation_with_optional_annotations";
    let view = crate::generated_views::quotation_with_optional_annotations::SourceView::of(typed)
        .map_err(crate::CstFailure::from);
    let Ok(view) = report_admission(view, typed.raw_node(), typed.source(), errors) else {
        return ParseOutcome::Rejected;
    };
    let fields = view.body();
    let selected = required_view_member::<QuotationNode>(fields.quotation(), RULE, "quotation");
    let Ok(quotation) = report_admission(selected, typed.raw_node(), typed.source(), errors) else {
        return ParseOutcome::Rejected;
    };
    past.append(keep_view_beside(
        view.walk(),
        RULE,
        quotation.raw_node().byte_range(),
        errors,
    ));
    let ParseOutcome::Parsed(content) = parse_quotation_content(quotation, errors, past) else {
        return ParseOutcome::Rejected;
    };
    let annotations =
        optional_view_member::<BaseAnnotationsNode>(fields.annotations(), RULE, "annotations");
    let Ok(annotations) = report_admission(annotations, typed.raw_node(), typed.source(), errors)
    else {
        return ParseOutcome::Rejected;
    };
    let markers = match annotations {
        Some(node) => super::super::annotations::parse_scoped_annotations(node, errors),
        None => Ok(Vec::new()),
    };
    let Ok(markers) = markers else {
        return ParseOutcome::Rejected;
    };
    let span = span_of(typed.raw_node());
    ParseOutcome::parsed(super::marker_chain::fold_marker_chain(
        super::marker_chain::MarkerSeed::Quotation(content),
        markers,
        span,
    ))
}
