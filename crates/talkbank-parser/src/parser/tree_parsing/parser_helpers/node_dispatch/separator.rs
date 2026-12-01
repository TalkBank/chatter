//! Separator-node parsing utilities.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Terminators>

use crate::error::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError};
use crate::generated_views::{
    AsRawNode, NonColonSeparatorNode, Placement, Recovery, SeparatorNode, SourceBound,
    SourceMember, SourceWalk, non_colon_separator, separator,
};
use crate::model::Separator;
use crate::parser::node_span::span_of;
use crate::parser::tree_parsing::parser_helpers::{check_not_missing, surface_view_displaced};
use crate::parser::typed_cst::report_admission;
use talkbank_model::ParseOutcome;
use tree_sitter::Node;

fn parse_non_colon_separator<'tree>(
    typed: SourceBound<'tree, '_, NonColonSeparatorNode<'tree>>,
    errors: &impl ErrorSink,
) -> ParseOutcome<Separator> {
    const RULE: &str = "non_colon_separator";
    let view = crate::generated_views::non_colon_separator::SourceView::of(typed)
        .map_err(crate::CstFailure::from);
    let Ok(view) = report_admission(view, typed.raw_node(), typed.source(), errors) else {
        return ParseOutcome::Rejected;
    };
    surface_view_displaced(view.walk(), RULE, errors);
    macro_rules! separator {
        ($variant:ident, $member:expr) => {
            match $member {
                SourceMember::Present(child) => ParseOutcome::parsed(Separator::$variant {
                    location: span_of(child.raw_node()).into(),
                }),
                SourceMember::Missing(child) => {
                    check_not_missing(child.raw_node(), child.source(), errors, RULE);
                    ParseOutcome::Rejected
                }
                SourceMember::Absent => reject_empty(view.walk(), RULE, errors),
            }
        };
    }
    use non_colon_separator::Choice0 as C;
    match view.body() {
        C::Alternative0(member) => separator!(Comma, member),
        C::Alternative1(member) => separator!(Semicolon, member),
        C::Alternative2(member) => separator!(Tag, member),
        C::Alternative3(member) => separator!(Vocative, member),
        C::Alternative4(member) => separator!(CaContinuation, member),
        C::Alternative5(member) => separator!(UnmarkedEnding, member),
        C::Alternative6(member) => separator!(Uptake, member),
        C::Alternative7(member) => separator!(CaNoBreak, member),
        C::Alternative8(member) => separator!(CaTechnicalBreak, member),
        C::Alternative9(member) => separator!(RisingToHigh, member),
        C::Alternative10(member) => separator!(RisingToMid, member),
        C::Alternative11(member) => separator!(Level, member),
        C::Alternative12(member) => separator!(FallingToMid, member),
        C::Alternative13(member) => separator!(FallingToLow, member),
        C::Absent => reject_empty(view.walk(), RULE, errors),
    }
}

fn reject_empty<R>(
    walk: &SourceWalk<'_, '_, R>,
    rule: &str,
    errors: &impl ErrorSink,
) -> ParseOutcome<Separator> {
    let parent = walk.source();
    match walk.children().iter().find_map(|&(node, placement)| {
        (placement == Placement::Listed(Recovery::Error)).then_some(node)
    }) {
        Some(error) => reject(
            error.raw_node(),
            error.source(),
            errors,
            format!("{rule} contains an ERROR node"),
        ),
        None => reject(
            parent.raw_node(),
            parent.source(),
            errors,
            format!("{rule} has no separator content"),
        ),
    }
}

/// Report a tree-parsing rejection at `node`.
fn reject(
    node: Node,
    source: &str,
    errors: &impl ErrorSink,
    message: impl Into<String>,
) -> ParseOutcome<Separator> {
    errors.report(ParseError::new(
        ErrorCode::TreeParsingError,
        DiagnosticLocation::new(span_of(node)),
        ErrorContext::new(source, span_of(node), ""),
        message.into(),
    ));
    ParseOutcome::rejected()
}

/// Parse the separator alternative produced by `contents`.
///
/// The producer already classified the carrier. Bare colon/non-colon leaves
/// cannot enter this boundary; recovery inside the separator remains explicit.
pub(crate) fn parse_separator_node<'tree>(
    typed: SourceBound<'tree, '_, SeparatorNode<'tree>>,
    errors: &impl ErrorSink,
) -> ParseOutcome<Separator> {
    let node = typed.raw_node();
    // Preserve the childless recovery policy: only the three punctuation
    // spellings have a text interpretation, and empty/unknown text rejects.
    if node.child_count() == 0 {
        let span = span_of(node);
        return match typed.text() {
            ":" => ParseOutcome::parsed(Separator::Colon {
                location: span.into(),
            }),
            "," => ParseOutcome::parsed(Separator::Comma {
                location: span.into(),
            }),
            ";" => ParseOutcome::parsed(Separator::Semicolon {
                location: span.into(),
            }),
            _ => ParseOutcome::rejected(),
        };
    }
    const RULE: &str = "separator";
    let view =
        crate::generated_views::separator::SourceView::of(typed).map_err(crate::CstFailure::from);
    let Ok(view) = report_admission(view, typed.raw_node(), typed.source(), errors) else {
        return ParseOutcome::Rejected;
    };
    surface_view_displaced(view.walk(), RULE, errors);
    use separator::Choice0 as C;
    match view.body() {
        C::Alternative0(SourceMember::Present(member)) => {
            let Some(non_colon) = member.typed::<NonColonSeparatorNode>() else {
                return reject(node, typed.source(), errors, "Expected non_colon_separator");
            };
            parse_non_colon_separator(non_colon, errors)
        }
        C::Alternative1(SourceMember::Present(colon)) => ParseOutcome::parsed(Separator::Colon {
            location: span_of(colon.raw_node()).into(),
        }),
        C::Alternative0(SourceMember::Missing(child))
        | C::Alternative1(SourceMember::Missing(child)) => {
            check_not_missing(child.raw_node(), child.source(), errors, RULE);
            ParseOutcome::Rejected
        }
        C::Alternative0(SourceMember::Absent)
        | C::Alternative1(SourceMember::Absent)
        | C::Absent => reject_empty(view.walk(), RULE, errors),
    }
}
