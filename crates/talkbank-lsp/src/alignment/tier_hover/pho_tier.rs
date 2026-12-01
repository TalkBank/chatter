//! Dependent hover retains selected membership and its canonical source payload.

use crate::alignment::formatters::format_pho_item;
use crate::alignment::types::AlignmentHoverInfo;
use crate::alignment::view::{
    ModelPhonology, NativeUtteranceView, Phonology, TierDomain, TierView,
};
use talkbank_model::model::{PhoItem, WriteChat};

pub fn find_pho_tier_hover_info(
    source_view: &NativeUtteranceView<'_>,
) -> Option<AlignmentHoverInfo> {
    find_phonology::<Phonology>(source_view)
}

pub fn find_mod_tier_hover_info(
    source_view: &NativeUtteranceView<'_>,
) -> Option<AlignmentHoverInfo> {
    find_phonology::<ModelPhonology>(source_view)
}

fn find_phonology<D: TierDomain<Item = PhoItem>>(
    source_view: &NativeUtteranceView<'_>,
) -> Option<AlignmentHoverInfo> {
    let view = TierView::<D, _>::new(source_view)?;
    let selected = view.at_target()?;
    let mut info = AlignmentHoverInfo::new(
        "Phonological Transcription",
        format_pho_item(selected.item()),
    );
    info.aligned_to_main = selected.source().map(|source| source.to_chat_string());
    Some(info)
}
