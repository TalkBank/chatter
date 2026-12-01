//! Main-tier hover consumes each domain's completed relationship independently.

use super::helpers::{format_gra_alignment_text, gra_relation_for_mor_item};
use crate::alignment::formatters::{
    format_content_item, format_mor_item, format_pho_item, format_sin_item,
};
use crate::alignment::types::AlignmentHoverInfo;
use crate::alignment::view::{
    ModelPhonology, Morphology, NativeUtteranceView, Phonology, Sign, TierView,
};
use crate::editor_target::find_content_at_offset;

pub fn find_main_tier_hover_info(
    source_view: &NativeUtteranceView<'_>,
) -> Option<AlignmentHoverInfo> {
    let utterance = source_view.utterance();
    let offset = source_view.cursor().offset();
    let content = find_content_at_offset(&utterance.main.content.content, offset)?;
    let mut info =
        AlignmentHoverInfo::new("Main Tier Word", format_content_item(content.content()));

    if let Some(view) = TierView::<Morphology, _>::new(source_view)
        && let Some(link) = view.at_main()
    {
        info.aligned_to_mor = Some(format_mor_item(link.item()));
        if let Some(mor) = utterance.mor_tier()
            && let Some(relation) = gra_relation_for_mor_item(utterance, link.index())
        {
            info.aligned_to_gra = Some(format_gra_alignment_text(mor, relation));
        }
    }
    if let Some(view) = TierView::<Phonology, _>::new(source_view)
        && let Some(link) = view.at_main()
    {
        info.aligned_to_pho = Some(format_pho_item(link.item()));
    }
    if let Some(view) = TierView::<ModelPhonology, _>::new(source_view)
        && let Some(link) = view.at_main()
    {
        info.aligned_to_mod = Some(format_pho_item(link.item()));
    }
    if let Some(view) = TierView::<Sign, _>::new(source_view)
        && let Some(link) = view.at_main()
    {
        info.aligned_to_sin = Some(format_sin_item(link.item()));
    }
    Some(info)
}
