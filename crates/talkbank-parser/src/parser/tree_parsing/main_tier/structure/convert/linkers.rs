//! Linker decoding through generated first/repeated groups.
//!
//! CHAT reference: <https://talkbank.org/0info/manuals/CHAT.html#Utterance_Linkers>

use crate::CstFailure;
use crate::error::{DiagnosticLocation, ErrorCode, ErrorContext, ErrorSink, ParseError};
use crate::generated_views::{
    AsRawNode, LinkerChoice, LinkersNode, Placement, SourceBound, SourceSlice, WhitespacesNode,
};
use crate::model::{Linker, LinkerKind};
use crate::parser::node_span::span_of;

macro_rules! located_linker {
    ($choice:ident, $value:expr) => {
        match $value {
            $choice::LinkerLazyOverlap(node) => {
                Linker::new(span_of(node.raw_node()), LinkerKind::LazyOverlapPrecedes)
            }
            $choice::LinkerQuickUptake(node) => {
                Linker::new(span_of(node.raw_node()), LinkerKind::OtherCompletion)
            }
            $choice::LinkerQuickUptakeOverlap(node) => {
                Linker::new(span_of(node.raw_node()), LinkerKind::QuickUptakeOverlap)
            }
            $choice::LinkerQuotationFollows(node) => {
                Linker::new(span_of(node.raw_node()), LinkerKind::QuotationFollows)
            }
            $choice::LinkerSelfCompletion(node) => {
                Linker::new(span_of(node.raw_node()), LinkerKind::SelfCompletion)
            }
            $choice::CaTechnicalBreakLinker(node) => {
                Linker::new(span_of(node.raw_node()), LinkerKind::TcuContinuation)
            }
            $choice::CaNoBreakLinker(node) => {
                Linker::new(span_of(node.raw_node()), LinkerKind::NoBreakTcuContinuation)
            }
        }
    };
}

/// The walk already gives source order, including displaced linker tokens.
pub(in crate::parser) fn parse_linkers<'tree>(
    typed: SourceBound<'tree, '_, LinkersNode<'tree>>,
    errors: &impl ErrorSink,
) -> Result<Vec<Linker>, CstFailure> {
    let view =
        crate::generated_views::linkers::SourceView::of(typed).map_err(crate::CstFailure::from)?;
    let mut linkers = Vec::new();
    for &(child, placement) in view.walk().children() {
        if placement == Placement::Extra {
            continue;
        }
        if let Some(token) = child.typed::<LinkerChoice>() {
            linkers.push(located_linker!(LinkerChoice, token));
        } else if child.typed::<WhitespacesNode>().is_none() {
            report_unexpected(child, errors);
        }
    }
    Ok(linkers)
}

fn report_unexpected(node: SourceSlice<'_, '_>, errors: &impl ErrorSink) {
    let source = node.source();
    let node = node.raw_node();
    errors.report(ParseError::new(
        ErrorCode::StructuralOrderError,
        DiagnosticLocation::new(span_of(node)),
        ErrorContext::new(source, span_of(node), ""),
        format!(
            "Expected 'linker' or 'whitespaces' in linkers, found '{}'",
            node.kind()
        ),
    ));
}
