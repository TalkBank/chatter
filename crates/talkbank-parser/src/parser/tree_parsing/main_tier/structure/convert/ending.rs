//! Utterance-end tail extraction for `main_tier` conversion.
//!
//! Driven by the generated typed visitor: one `extract_utterance_end` call yields
//! the optional terminator (as a typed per-position `UtteranceEndChild0Choice`),
//! the optional `final_codes` (postcodes), the optional trailing media `bullet`
//! (nested one level under an explicit-whitespace group), an explicit trailing
//! `whitespace` slot, and the required `newline`, all as typed slots. This
//! replaces the previous flat positional `node.kind()` loop (the removed
//! `parse_utterance_end` in `utterance_end.rs`), so the 13 terminator subtypes
//! are now a compiler-exhaustive typed match (the shared `terminator_from_choice`)
//! instead of a `node.kind()` string dispatch. Slot recovery and displaced
//! nodes retain their region-specific reporter; structured bullet rejection
//! remains distinct from malformed syntax and source-admission failure.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Terminators>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Postcodes>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Working_with_Media>

use crate::error::ErrorSink;
use crate::generated_views::{
    AsRawNode, BulletNode, FinalCodesNode, Placement, PostcodeNode, Recovery, SourceBound,
    SourceMember, SourceWalk, TerminatorChoice, UtteranceEndNode,
};
use crate::model::{Postcode, Terminator};
use crate::parser::tree_parsing::media_bullet::{
    BulletRejection, parse_bullet_node, report_bullet_rejection,
};
use crate::parser::tree_parsing::parser_helpers::surface_displaced_node;
use crate::parser::tree_parsing::postcode::parse_postcode_node;

use talkbank_model::ParseOutcome;

use super::super::super::content::classify_main_tier_recovery;
use super::super::terminator::terminator_from_choice;

/// The decoded ending; only ordinary syntax recovery may yield an empty tail.
#[derive(Default)]
pub(in crate::parser) struct UtteranceEndTail {
    pub terminator: Option<Terminator>,
    pub postcodes: Vec<Postcode>,
    pub bullet: Option<talkbank_model::BulletState>,
}

/// Read the ending once. Native ERROR children remain available to both
/// local diagnostics and the tier's unreadable-tail policy.
pub(super) fn parse_utterance_end<'tree>(
    typed: SourceBound<'tree, '_, UtteranceEndNode<'tree>>,
    errors: &impl ErrorSink,
) -> Result<UtteranceEndTail, crate::CstFailure> {
    const RULE: &str = "utterance_end";
    let view = crate::generated_views::utterance_end::SourceView::of(typed)
        .map_err(crate::CstFailure::from)?;
    let body = view.body();
    let terminator = match body.part0() {
        SourceMember::Present(node) => {
            let choice = node
                .typed::<TerminatorChoice>()
                .ok_or(crate::CstFailure::DeterministicRuleMismatch { rule: RULE })?;
            Some(terminator_from_choice(&choice))
        }
        SourceMember::Missing(_) | SourceMember::Absent => None,
    };
    let postcodes = match body.part1() {
        SourceMember::Present(node) => {
            let codes = node
                .typed::<FinalCodesNode>()
                .ok_or(crate::CstFailure::DeterministicRuleMismatch { rule: RULE })?;
            parse_final_codes(codes, errors)?
        }
        SourceMember::Missing(_) | SourceMember::Absent => Vec::new(),
    };
    let bullet = match body.part2().map(|group| group.bullet()) {
        Some(SourceMember::Present(node)) => {
            let bullet = node
                .typed::<BulletNode>()
                .ok_or(crate::CstFailure::DeterministicRuleMismatch { rule: RULE })?;
            Some(parse_tail_bullet(bullet, errors)?)
        }
        Some(SourceMember::Missing(_) | SourceMember::Absent) | None => None,
    };
    report_unplaced_ending(view.walk(), RULE, errors);
    Ok(UtteranceEndTail {
        terminator,
        postcodes,
        bullet,
    })
}

pub(in crate::parser) fn parse_final_codes<'tree>(
    final_codes: SourceBound<'tree, '_, FinalCodesNode<'tree>>,
    errors: &impl ErrorSink,
) -> Result<Vec<Postcode>, crate::CstFailure> {
    const RULE: &str = "final_codes";
    let view = crate::generated_views::final_codes::SourceView::of(final_codes)
        .map_err(crate::CstFailure::from)?;
    let body = view.body();
    let members = std::iter::once(body.part0().postcode())
        .chain(body.part1().iter().map(|group| group.postcode()));
    let mut postcodes = Vec::new();
    for member in members {
        if let SourceMember::Present(node) = member {
            let postcode = node
                .typed::<PostcodeNode>()
                .ok_or(crate::CstFailure::DeterministicRuleMismatch { rule: RULE })?;
            if let ParseOutcome::Parsed(postcode) = parse_postcode_node(postcode, errors) {
                postcodes.push(postcode);
            }
        }
    }
    report_unplaced_ending(view.walk(), RULE, errors);
    Ok(postcodes)
}

fn report_unplaced_ending<R>(walk: &SourceWalk<'_, '_, R>, rule: &str, errors: &impl ErrorSink) {
    for &(node, placement) in walk.children() {
        match placement {
            Placement::Listed(Recovery::Error) => {
                errors.report(classify_main_tier_recovery(node.raw_node(), node.source()));
            }
            Placement::Listed(Recovery::Unexpected) => {
                surface_displaced_node(node.language_node(), node.source(), rule, errors);
            }
            Placement::Placed { .. } | Placement::Extra => {}
        }
    }
}

/// Retain either a parsed terminal bullet or its exact unreadable bytes.
/// A producer failure is reported at the caller's source boundary.
pub(in crate::parser) fn parse_tail_bullet<'tree>(
    node: SourceBound<'tree, '_, BulletNode<'tree>>,
    errors: &impl ErrorSink,
) -> Result<talkbank_model::BulletState, crate::CstFailure> {
    match parse_bullet_node(node, errors) {
        Ok(bullet) => Ok(bullet.into()),
        Err(BulletRejection::Producer(fault)) => Err(fault),
        Err(why) => {
            report_bullet_rejection(node.raw_node(), node.source(), &why, errors);
            Ok(talkbank_model::UnparsedBullet::new(
                crate::parser::node_span::span_of(node.raw_node()),
                node.text(),
            )
            .into())
        }
    }
}
