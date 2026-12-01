//! Phon companion hover carries native word selection into model-owned source binding.

use crate::alignment::AlignmentHoverInfo;
use crate::alignment::view::{NativeUtteranceView, SelectedCompanion};
use talkbank_model::model::dependent_tier::{ModsylRelation, PhoalnRelation, PhosylRelation};

pub fn find_modsyl_tier_hover_info(view: &NativeUtteranceView<'_>) -> Option<AlignmentHoverInfo> {
    Some(
        SelectedCompanion::<ModsylRelation>::at(view)?
            .resolve()
            .into_hover(),
    )
}
pub fn find_phosyl_tier_hover_info(view: &NativeUtteranceView<'_>) -> Option<AlignmentHoverInfo> {
    Some(
        SelectedCompanion::<PhosylRelation>::at(view)?
            .resolve()
            .into_hover(),
    )
}
pub fn find_phoaln_tier_hover_info(view: &NativeUtteranceView<'_>) -> Option<AlignmentHoverInfo> {
    Some(
        SelectedCompanion::<PhoalnRelation>::at(view)?
            .resolve()
            .into_hover(),
    )
}
