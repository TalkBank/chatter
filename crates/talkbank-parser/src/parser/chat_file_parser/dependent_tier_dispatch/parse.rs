//! Lower one source-bound dependent-tier choice.
//!
//! The generated variant selects the exact geometry, free-text recovery policy
//! and model lowerer. The utterance builder owns the resulting attachment.
//!
//! CHAT reference: <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use crate::CstFailure;
use crate::error::ErrorSink;
use crate::generated_views::{AsRawNode, DependentTierChoice};
use crate::parser::tier_parsers::located::TierLowered;
use crate::parser::tier_parsers::text::lower_document_bullet_tier;
use crate::parser::typed_cst::Classified;
use crate::parser::typed_cst::ReportedCstFailure;
use talkbank_model::TierFindings;

use super::{parsed, raw, user_defined};

/// A native tier contributes one dependent entry, or is refused with the
/// finding of the error reported for its line (a producer fault included),
/// which the utterance records as a dropped tier. Siblings are outside its
/// lowering API, including when recovery keeps the tier as raw source.
pub(crate) fn lower_dependent_tier<'tree, S: ErrorSink + ?Sized>(
    tier: Classified<'tree, '_, DependentTierChoice<'tree>>,
    errors: &TierFindings<'_, S>,
    cursor: &mut tree_sitter::TreeCursor<'tree>,
) -> TierLowered {
    let result = lower_selected(tier.kind(), errors, cursor);
    let line = tier.slice();
    crate::parser::typed_cst::report_admission(result, line.raw_node(), errors)
        .map_err(ReportedCstFailure::finding)?
}

fn lower_selected<'tree, 'source, S: ErrorSink + ?Sized>(
    choice: DependentTierChoice<'tree, crate::generated_views::Bound<'source>>,
    errors: &TierFindings<'_, S>,
    cursor: &mut tree_sitter::TreeCursor<'tree>,
) -> Result<TierLowered, CstFailure> {
    use DependentTierChoice as C;

    match choice {
        C::MorDependentTier(n) => parsed::lower_mor(n, errors, cursor),
        C::GraDependentTier(n) => parsed::lower_gra(n, errors, cursor),
        C::PhoDependentTier(n) => parsed::lower_pho(n, errors, cursor),
        C::ModDependentTier(n) => parsed::lower_mod(n, errors, cursor),
        C::SinDependentTier(n) => parsed::lower_sin(n, errors, cursor),
        C::WorDependentTier(n) => Ok(parsed::lower_wor_entry(n, errors, cursor)),
        C::ComDependentTier(n) => lower_document_bullet_tier(n, errors, cursor),
        C::ExpDependentTier(n) => lower_document_bullet_tier(n, errors, cursor),
        C::AddDependentTier(n) => lower_document_bullet_tier(n, errors, cursor),
        C::SpaDependentTier(n) => lower_document_bullet_tier(n, errors, cursor),
        C::SitDependentTier(n) => lower_document_bullet_tier(n, errors, cursor),
        C::IntDependentTier(n) => lower_document_bullet_tier(n, errors, cursor),
        C::GpxDependentTier(n) => lower_document_bullet_tier(n, errors, cursor),
        C::CodDependentTier(n) => lower_document_bullet_tier(n, errors, cursor),
        C::ActDependentTier(n) => lower_document_bullet_tier(n, errors, cursor),
        C::OrtDependentTier(n) => raw::lower_ort(n, errors, cursor),
        C::EngDependentTier(n) => raw::lower_eng(n, errors, cursor),
        C::GlsDependentTier(n) => raw::lower_gls(n, errors, cursor),
        C::AltDependentTier(n) => raw::lower_alt(n, errors, cursor),
        C::CohDependentTier(n) => raw::lower_coh(n, errors, cursor),
        C::DefDependentTier(n) => raw::lower_def(n, errors, cursor),
        C::ErrDependentTier(n) => raw::lower_err(n, errors, cursor),
        C::FacDependentTier(n) => raw::lower_fac(n, errors, cursor),
        C::FloDependentTier(n) => raw::lower_flo(n, errors, cursor),
        C::ParDependentTier(n) => raw::lower_par(n, errors, cursor),
        C::TimDependentTier(n) => raw::lower_tim(n, errors, cursor),
        C::ModsylDependentTier(n) => raw::lower_modsyl(n, errors, cursor),
        C::PhosylDependentTier(n) => raw::lower_phosyl(n, errors, cursor),
        C::PhoalnDependentTier(n) => raw::lower_phoaln(n, errors, cursor),
        C::PhointDependentTier(n) => raw::lower_phoint(n, errors, cursor),
        C::XDependentTier(n) => user_defined::lower_x_tier(n, errors, cursor),
        C::UnsupportedDependentTier(n) => user_defined::lower_unsupported_tier(n, errors, cursor),
    }
}
