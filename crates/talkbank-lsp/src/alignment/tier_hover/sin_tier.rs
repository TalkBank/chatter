//! Dependent hover retains selected membership and its canonical source payload.

use crate::alignment::formatters::format_sin_item_details;
use crate::alignment::types::AlignmentHoverInfo;
use crate::alignment::view::{NativeUtteranceView, Sign, TierView};
use talkbank_model::model::WriteChat;

pub fn find_sin_tier_hover_info(
    source_view: &NativeUtteranceView<'_>,
) -> Option<AlignmentHoverInfo> {
    let view = TierView::<Sign, _>::new(source_view)?;
    let selected = view.at_target()?;
    let (content, details) = format_sin_item_details(selected.item());
    let mut info =
        AlignmentHoverInfo::new("Gesture/Sign Annotation", content).with_details(details);
    info.aligned_to_main = selected.source().map(|source| source.to_chat_string());
    Some(info)
}
