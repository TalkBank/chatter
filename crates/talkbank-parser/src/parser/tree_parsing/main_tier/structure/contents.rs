#![deny(clippy::wildcard_enum_match_arm)]

//! Parse `contents` subtrees into `UtteranceContent` sequences.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#CA_Overlaps>

use crate::error::ErrorSink;
use crate::generated_views::{
    AsRawNode, BaseContentItemNode, ContentItemNode, ContentsNode, GroupWithAnnotationsNode,
    IllegalCurlyQuoteNode, LinkerChoice, MainPhoGroupNode, MainSinGroupNode, OverlapPointNode,
    Placement, QuotationWithOptionalAnnotationsNode, Recovery, SeparatorNode, SourceBound,
    SourceMember, WhitespacesNode, content_item,
};
use crate::model::UtteranceContent;
use crate::node_types::{CONTENT_ITEM, CONTENTS};
use crate::parser::tree_parsing::parser_helpers::{
    check_not_missing, parse_separator_node, surface_displaced_node,
};
use crate::parser::typed_cst::Classified;
use crate::parser::typed_cst::{
    CstFailure, GeneratedPosition, report_admission, report_cst_failure,
};
use talkbank_model::ParseOutcome;

use super::super::content::{
    Bracketed, Flank, illegal_curly_quote_error, keep_item, misplaced_linker_error,
    parse_base_content, parse_group_content, parse_overlap_point, parse_pho_group_content,
    parse_quotation_with_annotations_content, parse_sin_group_content, unreadable_item,
};

enum ContentsLeaf<'tree, 'source> {
    ContentItem(SourceBound<'tree, 'source, ContentItemNode<'tree>>),
    Separator(SourceBound<'tree, 'source, SeparatorNode<'tree>>),
    OverlapPoint(SourceBound<'tree, 'source, OverlapPointNode<'tree>>),
}

/// The placed walk puts both present content and ERROR stretches in the
/// order they were written. No separate recovery buffer needs merging here.
pub fn parse_main_tier_contents<'tree>(
    typed: SourceBound<'tree, '_, ContentsNode<'tree>>,
    errors: &impl ErrorSink,
) -> Result<Vec<UtteranceContent>, CstFailure> {
    let view =
        crate::generated_views::contents::SourceView::of(typed).map_err(crate::CstFailure::from)?;
    let mut content = Vec::new();
    for &(child, placement) in view.walk().children() {
        match placement {
            Placement::Placed { .. } if child.raw_node().is_missing() => {
                check_not_missing(child.raw_node(), child.source(), errors, CONTENTS);
            }
            Placement::Placed { .. } => {
                let leaf = if let Some(item) = child.typed::<ContentItemNode>() {
                    ContentsLeaf::ContentItem(item)
                } else if let Some(separator) = child.typed::<SeparatorNode>() {
                    ContentsLeaf::Separator(separator)
                } else if let Some(point) = child.typed::<OverlapPointNode>() {
                    ContentsLeaf::OverlapPoint(point)
                } else if child.typed::<WhitespacesNode>().is_some() {
                    continue;
                } else {
                    return Err(CstFailure::DeterministicRuleMismatch { rule: CONTENTS });
                };
                push_leaf(leaf, errors, &mut content);
            }
            Placement::Listed(Recovery::Error) => {
                content.extend(
                    unreadable_item(child.raw_node(), child.source(), errors)
                        .map(UtteranceContent::Unreadable),
                );
            }
            Placement::Listed(Recovery::Unexpected) => {
                surface_displaced_node(child.language_node(), child.source(), CONTENTS, errors);
            }
            Placement::Extra => {}
        }
    }
    Ok(content)
}

/// Parse one `contents` leaf and push what it yields: a refused leaf is
/// kept as one unreadable stretch holding its bytes, and a content
/// item's flanking stretches are kept beside it.
fn push_leaf(
    leaf: ContentsLeaf<'_, '_>,
    errors: &impl ErrorSink,
    content: &mut Vec<UtteranceContent>,
) {
    let (item, node, source) = match leaf {
        ContentsLeaf::Separator(node) => (
            Bracketed::bare(parse_separator_node(node, errors).map(UtteranceContent::Separator)),
            node.raw_node(),
            node.source(),
        ),
        ContentsLeaf::OverlapPoint(node) => (
            Bracketed::bare(parse_overlap_point(node, errors)),
            node.raw_node(),
            node.source(),
        ),
        ContentsLeaf::ContentItem(node) => (
            parse_content_item(node, errors),
            node.raw_node(),
            node.source(),
        ),
    };
    content.extend(keep_item(item, node, source, UtteranceContent::Unreadable));
}

fn parse_content_item<'tree>(
    typed: SourceBound<'tree, '_, ContentItemNode<'tree>>,
    errors: &impl ErrorSink,
) -> Bracketed<UtteranceContent> {
    let view = crate::generated_views::content_item::SourceView::of(typed)
        .map_err(crate::CstFailure::from);
    let Ok(view) = report_admission(view, typed.raw_node(), typed.source(), errors) else {
        return Bracketed::bare(ParseOutcome::Rejected);
    };
    let choice = view.body();
    let mut past = Flank::none();
    let mut selected = None;
    let mut outcome = ParseOutcome::Rejected;
    macro_rules! lower {
        ($kind:ident, $member:expr, $lower:expr) => {{
            match $member {
                SourceMember::Present(node) => {
                    selected = Some(node.raw_node().byte_range());
                    match node.typed::<$kind>() {
                        Some(node) => outcome = $lower(node).into_outcome(&mut past),
                        None => report_cst_failure(
                            node.raw_node(),
                            node.source(),
                            CstFailure::DeterministicRuleMismatch { rule: CONTENT_ITEM },
                            errors,
                        ),
                    }
                }
                SourceMember::Missing(node) => {
                    selected = Some(node.raw_node().byte_range());
                    check_not_missing(node.raw_node(), node.source(), errors, CONTENT_ITEM);
                }
                SourceMember::Absent => {}
            }
        }};
    }
    use content_item::Choice0 as C;
    match choice {
        C::Alternative0(member) => lower!(BaseContentItemNode, member, |n| Bracketed::bare(
            parse_base_content(n, errors)
        )),
        C::Alternative1(member) => {
            lower!(GroupWithAnnotationsNode, member, |n| parse_group_content(
                n, errors
            ))
        }
        C::Alternative2(member) => lower!(QuotationWithOptionalAnnotationsNode, member, |n| {
            parse_quotation_with_annotations_content(n, errors)
        }),
        C::Alternative3(member) => lower!(IllegalCurlyQuoteNode, member, |n: SourceBound<
            'tree,
            '_,
            IllegalCurlyQuoteNode<'tree>,
        >| {
            errors.report(illegal_curly_quote_error(n.raw_node(), n.source()));
            Bracketed::bare(ParseOutcome::Rejected)
        }),
        C::Alternative4(member) => lower!(MainPhoGroupNode, member, |n| parse_pho_group_content(
            n, errors
        )),
        C::Alternative5(member) => lower!(MainSinGroupNode, member, |n| parse_sin_group_content(
            n, errors
        )),
        C::Alternative6(member) => match member {
            SourceMember::Present(node) => {
                selected = Some(node.raw_node().byte_range());
                match Classified::<LinkerChoice>::of(node) {
                    Some(linker) => errors.report(misplaced_linker_error(linker)),
                    None => report_cst_failure(
                        node.raw_node(),
                        node.source(),
                        CstFailure::DeterministicRuleMismatch { rule: CONTENT_ITEM },
                        errors,
                    ),
                }
            }
            SourceMember::Missing(node) => {
                selected = Some(node.raw_node().byte_range());
                check_not_missing(node.raw_node(), node.source(), errors, CONTENT_ITEM);
            }
            SourceMember::Absent => {}
        },
        C::Absent => {}
    }
    for &(child, placement) in view.walk().children() {
        match placement {
            Placement::Listed(Recovery::Error) => {
                let raw = child.raw_node();
                let Some(stretch) = unreadable_item(raw, child.source(), errors) else {
                    continue;
                };
                if let Some(range) = &selected {
                    if raw.end_byte() <= range.start {
                        past.push_ahead(stretch);
                    } else {
                        past.push_past(stretch);
                    }
                } else {
                    selected = Some(raw.byte_range());
                    outcome = ParseOutcome::Parsed(UtteranceContent::Unreadable(stretch));
                }
            }
            Placement::Listed(Recovery::Unexpected) => {
                surface_displaced_node(child.language_node(), child.source(), CONTENT_ITEM, errors);
            }
            Placement::Extra | Placement::Placed { .. } => {}
        }
    }
    if selected.is_none() {
        report_cst_failure(
            typed.raw_node(),
            typed.source(),
            CstFailure::AbsentRequiredPosition {
                rule: CONTENT_ITEM,
                position: GeneratedPosition::new("content"),
            },
            errors,
        );
    }
    Bracketed::new(outcome, past)
}
