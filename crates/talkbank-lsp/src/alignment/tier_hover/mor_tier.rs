//! Dependent hover retains selected membership and its canonical source payload.

use super::helpers::{format_gra_alignment_text, gra_relation_for_mor_item};
use crate::alignment::formatters::format_mor_item;
use crate::alignment::types::AlignmentHoverInfo;
use crate::alignment::view::{Morphology, NativeUtteranceView, TierView};
use talkbank_model::model::WriteChat;

pub fn find_mor_tier_hover_info(
    source_view: &NativeUtteranceView<'_>,
) -> Option<AlignmentHoverInfo> {
    let utterance = source_view.utterance();
    let view = TierView::<Morphology, _>::new(source_view)?;
    let selected = view.at_target()?;
    let mut info = AlignmentHoverInfo::new("Morphology Element", format_mor_item(selected.item()));
    info.aligned_to_main = selected.source().map(|source| source.to_chat_string());
    if let Some(relation) = gra_relation_for_mor_item(utterance, selected.index())
        && let Some(mor) = utterance.mor_tier()
    {
        info.aligned_to_gra = Some(format_gra_alignment_text(mor, relation));
    }
    Some(info)
}
