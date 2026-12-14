//! Lowering helpers for the dependent tiers whose dedicated typed parsers need
//! `has_error` gating (`%mor` / `%gra` / `%pho` / `%mod` / `%sin` / `%wor`).
//!
//! These replace the removed raw-`&str` `match tier_kind` in the old
//! `apply_parsed_tier`: the typed dispatch in [`super::parse`] matches the
//! generated `DependentTierChoice` variant and selects the matching helper
//! here, so the concrete tier wrapper (`MorDependentTierNode`, ...) arrives
//! already typed, with no `node.kind()` string dispatch. The gating and
//! recovery policy preserves the source slot. Every admitted recovery
//! carrier reports an error, even when the native walk exposes no individually
//! reportable ERROR/MISSING node.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier>

use crate::error::ErrorSink;
use crate::generated_views::{
    AsRawNode, GraDependentTierNode, ModDependentTierNode, MorDependentTierNode,
    PhoDependentTierNode, SinDependentTierNode, SourceBound, WorDependentTierNode,
};
use crate::model::dependent_tier::DependentTier;
use crate::parser::tier_parsers::gra::parse_healthy_gra_envelope;
use crate::parser::tier_parsers::located::{TierLowered, lower_structured};
use crate::parser::tier_parsers::mor::tier::parse_healthy_mor_envelope;
use crate::parser::tier_parsers::pho::{parse_healthy_mod_envelope, parse_healthy_pho_envelope};
use crate::parser::tier_parsers::sin::parse_healthy_sin_envelope;
use crate::parser::tier_parsers::wor::{LoweredWorTier, WorDisposition, parse_wor_tier};
use talkbank_model::{RecoveryFinding, TierFindings, TierParse};
use tree_sitter::TreeCursor;

/// Lower morphology or retain the original rejected source.
pub(super) fn lower_mor<'tree, S: ErrorSink + ?Sized>(
    node: SourceBound<'tree, '_, MorDependentTierNode<'tree>>,
    errors: &TierFindings<'_, S>,
    cursor: &mut TreeCursor<'tree>,
) -> Result<TierLowered, crate::CstFailure> {
    lower_structured(
        node,
        |selection, errors, cursor| Ok(parse_healthy_mor_envelope(selection, errors, cursor)),
        DependentTier::Mor,
        DependentTier::UnparsedMor,
        errors,
        cursor,
    )
}

/// Lower a complete graph or retain the rejected tier's exact source.
pub(super) fn lower_gra<'tree, S: ErrorSink + ?Sized>(
    node: SourceBound<'tree, '_, GraDependentTierNode<'tree>>,
    errors: &TierFindings<'_, S>,
    cursor: &mut TreeCursor<'tree>,
) -> Result<TierLowered, crate::CstFailure> {
    lower_structured(
        node,
        parse_healthy_gra_envelope,
        DependentTier::Gra,
        DependentTier::UnparsedGra,
        errors,
        cursor,
    )
}

/// Lower %pho or retain the exact rejected source.
pub(super) fn lower_pho<'tree, S: ErrorSink + ?Sized>(
    node: SourceBound<'tree, '_, PhoDependentTierNode<'tree>>,
    errors: &TierFindings<'_, S>,
    cursor: &mut TreeCursor<'tree>,
) -> Result<TierLowered, crate::CstFailure> {
    lower_structured(
        node,
        |selection, errors, cursor| Ok(parse_healthy_pho_envelope(selection, errors, cursor)),
        DependentTier::Pho,
        DependentTier::UnparsedPho,
        errors,
        cursor,
    )
}

/// Lower %mod or retain the exact rejected source.
pub(super) fn lower_mod<'tree, S: ErrorSink + ?Sized>(
    node: SourceBound<'tree, '_, ModDependentTierNode<'tree>>,
    errors: &TierFindings<'_, S>,
    cursor: &mut TreeCursor<'tree>,
) -> Result<TierLowered, crate::CstFailure> {
    lower_structured(
        node,
        |selection, errors, cursor| Ok(parse_healthy_mod_envelope(selection, errors, cursor)),
        DependentTier::Mod,
        DependentTier::UnparsedMod,
        errors,
        cursor,
    )
}

/// Lower %sin or retain the exact rejected source.
pub(super) fn lower_sin<'tree, S: ErrorSink + ?Sized>(
    node: SourceBound<'tree, '_, SinDependentTierNode<'tree>>,
    errors: &TierFindings<'_, S>,
    cursor: &mut TreeCursor<'tree>,
) -> Result<TierLowered, crate::CstFailure> {
    lower_structured(
        node,
        |selection, errors, cursor| Ok(parse_healthy_sin_envelope(selection, errors, cursor)),
        DependentTier::Sin,
        DependentTier::UnparsedSin,
        errors,
        cursor,
    )
}

/// Lower a word tier or retain the rejected source and its body range.
pub(super) fn lower_wor_entry<'tree, S: ErrorSink + ?Sized>(
    node: SourceBound<'tree, '_, WorDependentTierNode<'tree>>,
    errors: &TierFindings<'_, S>,
    cursor: &mut TreeCursor<'tree>,
) -> TierLowered {
    match lower_wor(node, errors, cursor)? {
        WorDisposition::Lowered(tier) => Ok(tier.into_entry()),
        WorDisposition::Rejected(source) => source.into_entry(errors),
    }
}

/// Lower one source-bound word tier without deciding whether to retain it:
/// the tier, only when its lowering reported no error, or the finding of
/// the error that refused it. A tier lowered past a reported error, a
/// rejected body and a producer fault all carry their finding; a refusal
/// with nothing reported is reported here as a tool failure, so no word
/// tier leaves this lowering refused in silence.
pub(crate) fn parse_wor_entry<'tree>(
    n: SourceBound<'tree, '_, WorDependentTierNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> Result<LoweredWorTier, RecoveryFinding> {
    let recorder = TierFindings::new(errors);
    let lowered = lower_wor(n, &recorder, cursor)?;
    match (lowered, recorder.finish()) {
        (WorDisposition::Lowered(tier), TierParse::Clean) => Ok(tier),
        (WorDisposition::Lowered(_) | WorDisposition::Rejected(_), TierParse::Damaged(found)) => {
            Err(found)
        }
        (WorDisposition::Rejected(_), TierParse::Clean) => {
            Err(RecoveryFinding::report_tool_failure(
                errors,
                crate::parser::node_span::span_of(n.raw_node()),
                "a %wor tier was rejected with no error reported",
            ))
        }
    }
}

/// A producer fault is reported here and refuses the tier with its finding.
fn lower_wor<'tree, 'source>(
    node: SourceBound<'tree, 'source, WorDependentTierNode<'tree>>,
    errors: &impl ErrorSink,
    cursor: &mut TreeCursor<'tree>,
) -> Result<WorDisposition<'tree, 'source>, RecoveryFinding> {
    crate::parser::typed_cst::report_admission(
        parse_wor_tier(node, errors, cursor),
        node.raw_node(),
        errors,
    )
    .map_err(crate::parser::typed_cst::ReportedCstFailure::finding)
}
