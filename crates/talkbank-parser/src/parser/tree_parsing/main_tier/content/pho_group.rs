//! Parsing for main-tier phonology groups (`‹ ... ›`), over the generated
//! typed traversal.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Phonological_Group>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>

use crate::error::ErrorSink;
use crate::generated_views::{AsRawNode, MainPhoGroupNode, SourceBound};
use crate::model::UtteranceContent;
use crate::parser::typed_cst::report_admission;
use talkbank_model::ParseOutcome;

use super::group::lower_bracketed_contents;
use super::recovery::{Bracketed, Flank};

/// Parse a `main_pho_group` node into `UtteranceContent::PhoGroup`.
///
/// Grammar: `seq(pho_begin_group, contents, pho_end_group)`. The delimiters
/// are structure, the contents go through the one shared walker, and a
/// group with no items is rejected. Phonological groups carry no
/// annotations.
pub(crate) fn parse_pho_group_content<'tree>(
    typed: SourceBound<'tree, '_, MainPhoGroupNode<'tree>>,
    errors: &impl ErrorSink,
) -> Bracketed<UtteranceContent> {
    let mut past = Flank::none();
    let outcome = parse_pho_group_content_inner(typed, errors, &mut past);
    Bracketed::new(outcome, past)
}

/// [`parse_pho_group_content`], placing the stretches beside the item in `past`.
fn parse_pho_group_content_inner<'tree>(
    typed: SourceBound<'tree, '_, MainPhoGroupNode<'tree>>,
    errors: &impl ErrorSink,
    past: &mut Flank,
) -> ParseOutcome<UtteranceContent> {
    const RULE: &str = "main_pho_group";
    let view = crate::generated_views::main_pho_group::SourceView::of(typed)
        .map_err(crate::CstFailure::from);
    let Ok(view) = report_admission(view, typed.raw_node(), typed.source(), errors) else {
        return ParseOutcome::Rejected;
    };
    let fields = view.body();
    let ParseOutcome::Parsed(bracketed) = lower_bracketed_contents(
        view.walk(),
        fields.contents(),
        fields.pho_end_group(),
        RULE,
        errors,
        past,
    ) else {
        return ParseOutcome::Rejected;
    };
    ParseOutcome::parsed(UtteranceContent::PhoGroup(crate::model::PhoGroup::new(
        crate::parser::node_span::span_of(typed.raw_node()),
        bracketed,
    )))
}
