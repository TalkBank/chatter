//! Tier-level `%mor` parsing.
//!
//! A native recovery-free envelope supplies the source-bound contents. The
//! deterministic view owns its placed child ranges and distinguishes an item
//! list from a bare terminator. A rejected item makes the collection unusable
//! while the remaining siblings are still visited.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#MOR_Format>

use super::item::parse_mor_content;
use crate::generated_views::{
    AsRawNode, MorContentsNode, SourceBound, SourceSlice, TerminatorChoice, mor_contents,
};
use crate::node_types::MOR_CONTENTS;
use crate::parser::node_span::span_of;
use crate::parser::tier_parsers::located::HealthyTierEnvelope;
use crate::parser::tree_parsing::main_tier::structure::terminator::terminator_from_choice;
use crate::parser::typed_cst::{
    CstFailure, report_cst_failure, require_clean_view, required_view_member, required_view_slice,
    selected_view_slice,
};
use talkbank_model::model::{Mor, MorTier, MorTierType, Terminator};
use talkbank_model::{ErrorSink, ParseOutcome, Span};
use tree_sitter::Node;
use tree_sitter::TreeCursor;

/// Lower the same admitted body that located this document tier.
pub(in crate::parser) fn parse_healthy_mor_envelope<'tree, 'source>(
    selected: HealthyTierEnvelope<'tree, 'source, MorContentsNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> ParseOutcome<MorTier> {
    selected.lower(|contents, _, span| {
        match parse_mor_contents_body(contents, span, errors, cursor) {
            Ok(outcome) => outcome,
            Err(failure) => {
                report_cst_failure(contents.raw_node(), failure, errors);
                ParseOutcome::Rejected
            }
        }
    })
}

/// Lower the contents' body while sustaining each item's provenance.
fn parse_mor_contents_body<'tree>(
    typed: SourceBound<'tree, '_, MorContentsNode<'tree>>,
    span: Span,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> Result<ParseOutcome<MorTier>, CstFailure> {
    let view = crate::generated_views::mor_contents::SourceView::of(typed, cursor)
        .map_err(crate::CstFailure::from)?;
    require_clean_view(view.walk(), MOR_CONTENTS)?;
    let (items, terminator) = match view.body().part0() {
        mor_contents::Choice0::Alternative0(list) => {
            let mut items = MorItems::Collecting(Vec::new());
            let members = std::iter::once(list.mor_content())
                .chain(list.part1().iter().map(|pair| pair.mor_content()));
            for member in members {
                let item = required_view_member(member, MOR_CONTENTS, "mor_content")?;
                match parse_mor_content(item, errors, cursor) {
                    Ok(ParseOutcome::Parsed(mor)) => items.push(mor),
                    Ok(ParseOutcome::Rejected) => items.reject(),
                    Err(failure) => {
                        report_cst_failure(item.raw_node(), failure, errors);
                        items.reject();
                    }
                }
            }
            let terminator = list
                .part2()
                .map(|ending| {
                    read_terminator(required_view_slice(
                        ending.part1(),
                        MOR_CONTENTS,
                        "terminator",
                    )?)
                })
                .transpose()?;
            (items, terminator)
        }
        mor_contents::Choice0::Alternative1(ending) => (
            MorItems::Collecting(Vec::new()),
            Some(read_terminator(selected_view_slice(ending, MOR_CONTENTS)?)?),
        ),
        mor_contents::Choice0::Absent => {
            return Err(CstFailure::DeterministicRuleMismatch { rule: MOR_CONTENTS });
        }
    };

    Ok(finish_mor_tier(
        items,
        terminator,
        span,
        typed.raw_node(),
        errors,
    ))
}

fn read_terminator(source: SourceSlice<'_, '_>) -> Result<Terminator, CstFailure> {
    let choice = source
        .typed::<TerminatorChoice>()
        .ok_or(CstFailure::DeterministicRuleMismatch { rule: MOR_CONTENTS })?;
    Ok(terminator_from_choice(&choice))
}

/// Collected items and admission health cannot be supplied independently.
/// Reporting continues after rejection, but later items cannot revive a tier.
enum MorItems {
    Collecting(Vec<Mor>),
    Rejected,
}

impl MorItems {
    fn reject(&mut self) {
        *self = Self::Rejected;
    }

    fn push(&mut self, item: Mor) {
        if let Self::Collecting(items) = self {
            items.push(item);
        }
    }
}

/// Shared tail: enforce the "any item/terminator failure rejects the whole
/// tier" policy, then the "a terminator must have been found" policy, in that
/// order. Rejected collection precedes the terminator-missing check.
fn finish_mor_tier(
    items: MorItems,
    terminator: Option<Terminator>,
    span: Span,
    mor_contents_node: Node,
    errors: &impl ErrorSink,
) -> ParseOutcome<MorTier> {
    let MorItems::Collecting(items) = items else {
        return ParseOutcome::Rejected;
    };
    let Some(typed_terminator) = terminator else {
        report_missing_terminator(mor_contents_node, errors);
        return ParseOutcome::Rejected;
    };
    ParseOutcome::Parsed(MorTier::new(
        span,
        MorTierType::Mor,
        items,
        typed_terminator,
    ))
}

/// Report the shared unterminated-body diagnostic at the selected body.
fn report_missing_terminator(mor_contents_node: Node, errors: &impl ErrorSink) {
    errors.report(talkbank_model::unterminated_mor_body(span_of(
        mor_contents_node,
    )));
}
