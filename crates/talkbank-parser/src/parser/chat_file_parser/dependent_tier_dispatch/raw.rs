//! Lower simple text, timing and Phon companion tiers from admitted envelopes.
//!
//! The generated carrier owns optional body and parent source ranges. Each
//! typed tier returns one entry or reports its refusal.

use crate::CstFailure;
use crate::error::ErrorSink;
use crate::generated_views::{
    AltDependentTierNode, AsRawNode, CohDependentTierNode, DefDependentTierNode,
    EngDependentTierNode, ErrDependentTierNode, FacDependentTierNode, FloDependentTierNode,
    GlsDependentTierNode, ModsylDependentTierNode, OrtDependentTierNode, ParDependentTierNode,
    PhoalnDependentTierNode, PhointDependentTierNode, PhosylDependentTierNode, SourceBound,
    TimDependentTierNode,
};
use crate::model::dependent_tier::DependentTier;
use crate::parser::tier_parsers::located::{
    TierLowered, admit_body, locate_flat_tier, located_envelope,
};
use crate::parser::tier_parsers::standard_tier::StandardTierNode;
use talkbank_model::generated::dependent_tier_labels::StandardDependentTierKind;
use talkbank_model::generated::phon_tier_labels::PhonTierKind;
use talkbank_model::model::dependent_tier::{PhonLineSyntax, PlainTextTierKind, StandardTierBody};
use talkbank_model::{ParseOutcome, TierFindings};

use super::helpers::{read_optional_tier_body, read_optional_tier_body_text};
use tree_sitter::TreeCursor;

/// Lower ten plain-text tiers with their original geometry. Optional
/// absence still yields a complete tier so E756 can judge the declaration.
macro_rules! plain_text_tiers {
    ($(
        $(#[$meta:meta])*
        $name:ident : $node:ident / $rule:ident / $prefix:ident => $variant:ident;
    )*) => {
        $(
            located_envelope!($node, $rule, $prefix, TextWithBulletsNode, part2);
            // Checked when this crate is compiled: the row's kind is the
            // plain-text kind of the node's own tier, so a row cannot store
            // one tier's text under another tier's variant.
            const _: () = assert!(matches!(
                <$node<'static> as StandardTierNode>::TIER.body(),
                StandardTierBody::PlainText(PlainTextTierKind::$variant)
            ));
            $(#[$meta])*
            /// Lower this tier's optional text body into one entry.
            pub(super) fn $name<'tree, S: ErrorSink + ?Sized>(
                node: SourceBound<'tree, '_, $node<'tree>>,
                errors: &TierFindings<'_, S>,
                cursor: &mut TreeCursor<'tree>,
            ) -> Result<TierLowered, CstFailure> {
                let tier = locate_flat_tier(node, cursor)?;
                if let Some(marker) = tier.unreadable_text(errors) {
                    return Ok(Ok(tier.into_entry(marker)));
                }
                tier.report_displaced($node::KIND.name, errors);
                let body = read_optional_tier_body_text(tier.span(), &tier, errors);
                Ok(admit_body(body, tier.span(), errors)
                    .map(|body| tier.into_entry(PlainTextTierKind::$variant.lower(body))))
            }
        )*
    };
}

plain_text_tiers! {
    lower_ort: OrtDependentTierNode / ort_dependent_tier / ort_tier_prefix => Ort;
    lower_eng: EngDependentTierNode / eng_dependent_tier / eng_tier_prefix => Eng;
    lower_gls: GlsDependentTierNode / gls_dependent_tier / gls_tier_prefix => Gls;
    lower_alt: AltDependentTierNode / alt_dependent_tier / alt_tier_prefix => Alt;
    lower_coh: CohDependentTierNode / coh_dependent_tier / coh_tier_prefix => Coh;
    lower_def: DefDependentTierNode / def_dependent_tier / def_tier_prefix => Def;
    lower_err: ErrDependentTierNode / err_dependent_tier / err_tier_prefix => Err;
    lower_fac: FacDependentTierNode / fac_dependent_tier / fac_tier_prefix => Fac;
    lower_flo: FloDependentTierNode / flo_dependent_tier / flo_tier_prefix => Flo;
    lower_par: ParDependentTierNode / par_dependent_tier / par_tier_prefix => Par;
}

/// Lower Phon companion lines through the shared model's one lowering edge.
///
/// This backend decides only what it owns: whether the line is well-formed
/// CHAT tier text. It hands the complete observed line to
/// [`PhonTierKind::lower`], which applies the section grammar and returns the
/// parsed tier or the recovery variant carrying its typed refusal (or, for a
/// line this backend mislabelled, the line kept as text with the defect
/// reported). Whatever it returns is attached; nothing is decided here. Nothing is
/// reported here for a body the Phon grammar refuses: validation reports that
/// rule after source presence and group pause, in the specification's order,
/// and the recovery variant withdraws only its own tier's alignment trust.
///
/// Each row pairs a typed node with its Phon kind; the kind selects the
/// grammar, the parsed variant and the recovery variant together, so a row
/// cannot pair one tier's node with another tier's lowering.
macro_rules! phon_companion_tiers {
    ($(
        $name:ident : $node:ident / $rule:ident / $prefix:ident => $kind:ident;
    )*) => {
        $(
            located_envelope!($node, $rule, $prefix, TextWithBulletsNode, part2);
            // Checked when this crate is compiled: the row's Phon kind is
            // the node's own tier.
            const _: () = assert!(matches!(
                <$node<'static> as StandardTierNode>::TIER,
                StandardDependentTierKind::Phon(PhonTierKind::$kind)
            ));
            /// Read the admitted line and lower the shared model's one outcome.
            pub(super) fn $name<'tree, S: ErrorSink + ?Sized>(
                node: SourceBound<'tree, '_, $node<'tree>>,
                errors: &TierFindings<'_, S>,
                cursor: &mut TreeCursor<'tree>,
            ) -> Result<TierLowered, CstFailure> {
                let tier = locate_flat_tier(node, cursor)?;
                tier.report_displaced($node::KIND.name, errors);
                let owner = tier.parent();
                // Body admission reports CHAT-level damage. The Phon model
                // reads the exact retained line and owns its section syntax.
                let syntax = match read_optional_tier_body(&tier, errors) {
                    ParseOutcome::Parsed(_) if owner.raw_node().has_error() => PhonLineSyntax::Damaged,
                    ParseOutcome::Parsed(_) => PhonLineSyntax::Clean,
                    ParseOutcome::Rejected => PhonLineSyntax::Damaged,
                };
                // A line the shared model refuses to observe is refused with
                // the finding of the tool failure it reported.
                let line = talkbank_model::dependent_tier::ObservedTierLine::for_parser(
                    tier.span(), owner.text(), errors,
                );
                Ok(line.map(|line| tier.into_entry(PhonTierKind::$kind.lower(line, syntax, errors))))
            }
        )*
    };
}

phon_companion_tiers! {
    lower_modsyl: ModsylDependentTierNode / modsyl_dependent_tier / modsyl_tier_prefix => Modsyl;
    lower_phosyl: PhosylDependentTierNode / phosyl_dependent_tier / phosyl_tier_prefix => Phosyl;
    lower_phoaln: PhoalnDependentTierNode / phoaln_dependent_tier / phoaln_tier_prefix => Phoaln;
    lower_phoint: PhointDependentTierNode / phoint_dependent_tier / phoint_tier_prefix => Phoint;
}

located_envelope!(
    TimDependentTierNode,
    tim_dependent_tier,
    tim_tier_prefix,
    TextWithBulletsNode,
    part2
);

/// Lower the optional timing body into one entry.
///
/// The only free-text tier with no sibling: it classifies its text into time
/// segments, so it is written out rather than generated. An absent body is
/// `TimTier::Empty`, not a fabricated time and not a dropped tier: E756 judges
/// it and the line roundtrips.
pub(super) fn lower_tim<'tree, S: ErrorSink + ?Sized>(
    node: SourceBound<'tree, '_, TimDependentTierNode<'tree>>,
    errors: &TierFindings<'_, S>,
    cursor: &mut TreeCursor<'tree>,
) -> Result<TierLowered, CstFailure> {
    let tier = locate_flat_tier(node, cursor)?;
    tier.report_displaced(TimDependentTierNode::KIND.name, errors);
    let content = read_optional_tier_body(&tier, errors);
    Ok(admit_body(content, tier.span(), errors).map(|content| {
        let timing = match content {
            Some(text) => crate::model::dependent_tier::TimTier::from_text(
                tier.span(),
                text.into_owned().into(),
            ),
            None => crate::model::dependent_tier::TimTier::empty(tier.span()),
        };
        tier.into_entry(DependentTier::Tim(timing))
    }))
}
