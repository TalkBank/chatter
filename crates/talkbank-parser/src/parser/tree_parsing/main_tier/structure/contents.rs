#![deny(clippy::wildcard_enum_match_arm)]

//! Parse `contents` subtrees into the typed pass's item sequence.
//!
//! A `contents` node is a flat repeat of every main-tier item (content,
//! separators, overlap points, annotations, replacements, terminators,
//! postcodes) with explicit whitespace. This module lowers each child to its
//! model value, in written order, and hands the sequence to
//! [`super::attach::Pass`]: the tier pass for a tier's own contents, the
//! enclosed pass inside a group, quotation, phonological or sign group. The
//! pass owns attachment and order; this walker owns only the CST-to-item
//! lowering.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#CA_Overlaps>

use crate::error::ErrorSink;
use crate::generated_views::{
    AsRawNode, BaseAnnotationChoice, ContentItemNode, ContentsNode, LinkerChoice, OverlapPointNode,
    Placement, PostcodeNode, Recovery, ReplacementNode, SeparatorNode, SourceBound,
    TerminatorChoice, UnknownBracketedCodeNode, WhitespacesNode, content_item,
};
use crate::model::{ScopedUnknown, UtteranceContent};
use crate::node_types::{CONTENT_ITEM, CONTENTS};
use crate::parser::node_span::span_of;
use crate::parser::tree_parsing::parser_helpers::{
    check_not_missing, parse_separator_node, surface_displaced_node,
};
use crate::parser::typed_cst::Classified;
use crate::parser::typed_cst::{
    CstFailure, GeneratedPosition, report_admission, report_cst_failure, required_view_slice,
};
use talkbank_model::{ParseOutcome, Span};
use tree_sitter::TreeCursor;

use super::super::annotations::{parse_replacement, parse_single_annotation};
use super::super::content::{
    Bracketed, Host, Item, Lowered, TierContents, enclosed_pass, illegal_curly_quote_error,
    keep_item, misplaced_linker_error, parse_base_content, parse_group_content,
    parse_overlap_point, parse_pho_group_content, parse_quotation_content, parse_sin_group_content,
    tier_pass, unreadable, unreadable_item,
};
use crate::parser::tree_parsing::main_tier::structure::terminator::terminator_from_choice;
use crate::parser::tree_parsing::postcode::parse_postcode_node;

/// Lower one tier's `contents` and run the tier pass.
pub fn parse_main_tier_contents<'tree>(
    typed: SourceBound<'tree, '_, ContentsNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> Result<TierContents, CstFailure> {
    let source = typed.source();
    let items = walk_contents(typed, errors, cursor)?;
    Ok(tier_pass(source, items, errors))
}

/// Lower a bracketed construct's `contents` and run the enclosed pass.
pub(crate) fn parse_enclosed_contents<'tree>(
    typed: SourceBound<'tree, '_, ContentsNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> Result<Vec<UtteranceContent>, CstFailure> {
    let source = typed.source();
    let items = walk_contents(typed, errors, cursor)?;
    Ok(enclosed_pass(source, items, errors))
}

/// The one source-bound walk both passes share.
fn walk_contents<'tree>(
    typed: SourceBound<'tree, '_, ContentsNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> Result<Vec<Item>, CstFailure> {
    let view = crate::generated_views::contents::SourceView::of(typed, cursor)
        .map_err(crate::CstFailure::from)?;
    let source = typed.source();
    let mut items = Vec::new();
    for &(child, placement) in view.walk().children() {
        match placement {
            Placement::Placed { .. } if child.raw_node().is_missing() => {
                check_not_missing(child.raw_node(), errors, CONTENTS);
            }
            Placement::Placed { .. } => {
                let node = child.raw_node();
                let span = crate::parser::node_span::span_of(node);
                if let Some(item) = child.typed::<ContentItemNode>() {
                    for lowered in lower_content_item(item, errors, cursor) {
                        items.push(into_item(lowered, span));
                    }
                } else if let Some(separator) = child.typed::<SeparatorNode>() {
                    let lowered = Bracketed::bare(
                        parse_separator_node(separator, errors, cursor)
                            .map(UtteranceContent::Separator)
                            .map(Lowered::Other),
                    );
                    for lowered in keep_item(lowered, node, source, Lowered::unreadable) {
                        items.push(into_item(lowered, span));
                    }
                } else if let Some(point) = child.typed::<OverlapPointNode>() {
                    let lowered =
                        Bracketed::bare(parse_overlap_point(point, errors).map(Lowered::Other));
                    for lowered in keep_item(lowered, node, source, Lowered::unreadable) {
                        items.push(into_item(lowered, span));
                    }
                } else if let Some(annotation) = child.typed::<BaseAnnotationChoice>() {
                    match parse_single_annotation(annotation, errors, cursor) {
                        Ok(ParseOutcome::Parsed(mark)) => items.push(Item::Annotation(mark)),
                        Ok(ParseOutcome::Rejected) | Err(_) => {
                            push_unreadable(&mut items, span, source)
                        }
                    }
                } else if let Some(replacement) = child.typed::<ReplacementNode>() {
                    match parse_replacement(replacement, errors, cursor) {
                        Ok(ParseOutcome::Parsed(replacement)) => {
                            items.push(Item::Replacement { replacement, span })
                        }
                        Ok(ParseOutcome::Rejected) | Err(_) => {
                            push_unreadable(&mut items, span, source)
                        }
                    }
                } else if let Some(terminator) = child.typed::<TerminatorChoice>() {
                    items.push(Item::Terminator {
                        terminator: terminator_from_choice(&terminator),
                        span,
                    });
                } else if let Some(postcode) = child.typed::<PostcodeNode>() {
                    match parse_postcode_node(postcode, errors) {
                        ParseOutcome::Parsed(postcode) => {
                            items.push(Item::Postcode { postcode, span })
                        }
                        ParseOutcome::Rejected => push_unreadable(&mut items, span, source),
                    }
                } else if let Some(unknown) = child.typed::<UnknownBracketedCodeNode>() {
                    let code = read_unknown_code(unknown, cursor)?;
                    items.push(Item::UnknownCode { code, span });
                } else if child.typed::<WhitespacesNode>().is_some() {
                    continue;
                } else {
                    return Err(CstFailure::DeterministicRuleMismatch { rule: CONTENTS });
                }
            }
            Placement::Listed(Recovery::Error) => {
                if let Some(stretch) = unreadable_item(child.raw_node(), child.source(), errors) {
                    let span = stretch
                        .location
                        .span()
                        .unwrap_or_else(|| crate::parser::node_span::span_of(child.raw_node()));
                    items.push(Item::Other {
                        content: UtteranceContent::Unreadable(stretch),
                        span,
                    });
                }
            }
            Placement::Listed(Recovery::Unexpected) => {
                surface_displaced_node(child.language_node(), child.source(), CONTENTS, errors);
            }
            Placement::Extra => {}
        }
    }
    Ok(items)
}

/// Classify one lowered child as the pass's item.
fn into_item(lowered: Lowered, fallback: Span) -> Item {
    match lowered {
        Lowered::Host(seed) => Item::Host(Host {
            seed,
            span: fallback,
        }),
        Lowered::Bullet(bullet) => Item::Bullet {
            bullet,
            span: fallback,
        },
        Lowered::Other(content) => {
            let span = content.structure().location().span().unwrap_or(fallback);
            Item::Other { content, span }
        }
    }
}

/// Keep a refused child's bytes as an unreadable item.
fn push_unreadable(items: &mut Vec<Item>, span: Span, source: &str) {
    if let Some(stretch) = unreadable(span, source) {
        items.push(Item::Other {
            content: UtteranceContent::Unreadable(stretch),
            span,
        });
    }
}

/// The label and text of the grammar's `unknown_bracketed_code`, read from
/// its two tokens, never by scanning the item's text: the marker is `[` and
/// the label (`["` gives `"`), the rest is the text and the closing `]`.
fn read_unknown_code<'tree>(
    node: SourceBound<'tree, '_, UnknownBracketedCodeNode<'tree>>,
    cursor: &mut TreeCursor<'tree>,
) -> Result<ScopedUnknown, CstFailure> {
    const RULE: &str = "unknown_bracketed_code";
    let view = crate::generated_views::unknown_bracketed_code::SourceView::of(node, cursor)
        .map_err(CstFailure::from)?;
    let body = view.body();
    let marker = required_view_slice(body.marker(), RULE, "marker")?.text();
    let rest = required_view_slice(body.rest(), RULE, "rest")?.text();
    // Both strips hold by the tokens' regular expressions; a token that
    // breaks them is a grammar fault, reported as one.
    let mismatch = || CstFailure::DeterministicRuleMismatch { rule: RULE };
    let label = marker.strip_prefix('[').ok_or_else(mismatch)?;
    let text = rest.strip_suffix(']').ok_or_else(mismatch)?;
    Ok(ScopedUnknown {
        marker: label.into(),
        text: text.trim().into(),
    })
}

/// Lower one `content_item` alternative through its own generated member.
fn lower_content_item<'tree>(
    typed: SourceBound<'tree, '_, ContentItemNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> Vec<Lowered> {
    let source = typed.source();
    let view = crate::generated_views::content_item::SourceView::of(typed, cursor)
        .map_err(crate::CstFailure::from);
    let Ok(view) = report_admission(view, typed.raw_node(), errors) else {
        // The failure is reported; the node's bytes are still the author's.
        return keep_bytes(typed.raw_node(), source);
    };
    // ERROR children of this node are invisible to the outer `contents`
    // walk, so they are kept here.
    let mut beside = Vec::new();
    for &(child, placement) in view.walk().children() {
        match placement {
            Placement::Listed(Recovery::Error) => {
                if let Some(stretch) = unreadable_item(child.raw_node(), child.source(), errors) {
                    beside.push(Lowered::unreadable(stretch));
                }
            }
            Placement::Listed(Recovery::Unexpected) => {
                surface_displaced_node(child.language_node(), child.source(), CONTENT_ITEM, errors);
            }
            Placement::Extra | Placement::Placed { .. } => {}
        }
    }
    let choice = view.body();
    macro_rules! lower {
        ($kind:path, $member:expr, $lower:expr) => {{
            match $member {
                crate::generated_views::SourceSelectedMember::Present(node) => {
                    match node.typed::<$kind>() {
                        Some(node) => {
                            keep_item($lower(node), node.raw_node(), source, Lowered::unreadable)
                        }
                        None => {
                            report_cst_failure(
                                node.raw_node(),
                                CstFailure::DeterministicRuleMismatch { rule: CONTENT_ITEM },
                                errors,
                            );
                            keep_bytes(typed.raw_node(), source)
                        }
                    }
                }
                crate::generated_views::SourceSelectedMember::Missing(node) => {
                    check_not_missing(node.raw_node(), errors, CONTENT_ITEM);
                    Vec::new()
                }
            }
        }};
    }
    use content_item::Choice0 as C;
    let mut lowered = match choice {
        C::Alternative0(member) => {
            lower!(crate::generated_views::BaseContentItemNode, member, |n| {
                Bracketed::bare(parse_base_content(n, errors, cursor))
            })
        }
        C::Alternative1(member) => lower!(crate::generated_views::GroupNode, member, |n| {
            parse_group_content(n, errors, cursor)
        }),
        C::Alternative2(member) => lower!(crate::generated_views::QuotationNode, member, |n| {
            parse_quotation_content(n, errors, cursor)
        }),
        C::Alternative3(member) => lower!(
            crate::generated_views::IllegalCurlyQuoteNode,
            member,
            |n: SourceBound<'tree, '_, crate::generated_views::IllegalCurlyQuoteNode<'tree>>| {
                errors.report(illegal_curly_quote_error(n.raw_node()));
                Bracketed::bare(ParseOutcome::Rejected)
            }
        ),
        C::Alternative4(member) => lower!(crate::generated_views::MainPhoGroupNode, member, |n| {
            parse_pho_group_content(n, errors, cursor)
        }),
        C::Alternative5(member) => lower!(crate::generated_views::MainSinGroupNode, member, |n| {
            parse_sin_group_content(n, errors, cursor)
        }),
        C::Alternative6(member) => {
            match member {
                crate::generated_views::SourceSelectedMember::Present(node) => {
                    match Classified::<LinkerChoice>::of(node) {
                        Some(linker) => errors.report(misplaced_linker_error(linker)),
                        None => report_cst_failure(
                            node.raw_node(),
                            CstFailure::DeterministicRuleMismatch { rule: CONTENT_ITEM },
                            errors,
                        ),
                    }
                    // The linker is refused, but its bytes are the author's:
                    // keep them as one unreadable item rather than dropping
                    // them from the model.
                    let span = crate::parser::node_span::span_of(node.raw_node());
                    unreadable(span, source)
                        .map(Lowered::unreadable)
                        .into_iter()
                        .collect()
                }
                crate::generated_views::SourceSelectedMember::Missing(node) => {
                    check_not_missing(node.raw_node(), errors, CONTENT_ITEM);
                    Vec::new()
                }
            }
        }
        C::Absent => {
            report_cst_failure(
                typed.raw_node(),
                CstFailure::AbsentRequiredPosition {
                    rule: CONTENT_ITEM,
                    position: GeneratedPosition::new("content"),
                },
                errors,
            );
            keep_bytes(typed.raw_node(), source)
        }
    };
    if lowered.is_empty() {
        // Nothing was read: keep the node whole rather than losing it.
        lowered = keep_bytes(typed.raw_node(), source);
    } else {
        lowered.append(&mut beside);
    }
    lowered
}

/// The node's own bytes as one unreadable item, for a refusal already
/// reported.
fn keep_bytes(node: tree_sitter::Node<'_>, source: &str) -> Vec<Lowered> {
    unreadable(span_of(node), source)
        .map(Lowered::unreadable)
        .into_iter()
        .collect()
}
