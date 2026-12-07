//! Shared primitives used by `%mor/%pho/%sin/%wor` alignment passes.
//!
//! These helpers centralize domain policy (what counts as alignable, when to
//! ignore annotations, and how replacement branches expand). Keeping those rules
//! in one place prevents drift between per-tier aligners.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Word_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier>

mod count;
mod descent;
mod domain;
mod measurement;
pub mod overlap;
mod position_word;
mod positions;
mod rules;
mod walk;

pub use count::{
    MorAlignableWordCount, MorItemCount, MorLexicalPosition, MorPosition, MorPositionPayload,
    PhoPosition, PhoWordPosition, SinPosition, TierPosition, collect_tier_items,
    count_tier_positions, try_visit_mor_positions, try_visit_pho_positions,
    try_visit_sin_positions, visit_mor_positions, visit_pho_positions, visit_pho_words,
    visit_sin_positions,
};
pub(crate) use count::{MorphologyAndSignPositions, PhoSlot, visit_pho_slots};

/// Render any [`WriteChat`](crate::model::WriteChat) value into owned text
/// for alignment diagnostic messages.
///
/// Uses the shared infallible owned-string sink; no write error is discarded.
pub fn to_chat_display_string<T: crate::model::WriteChat>(item: &T) -> String {
    item.to_chat_string()
}
pub use domain::{NotPositional, PositionalDomain, TierDomain};
pub use overlap::{OverlapMarkerInfo, OverlapRegion, OverlapRegionKind, extract_overlap_info};
pub use positions::MorTagPosition;
pub use rules::{
    SpokenOriginal, TierWord, annotations_have_alignment_ignore, is_tag_marker_separator,
    spoken_replacement,
};
pub use walk::{
    BoundedWordStep, ContentItem, ContentItemMut, LanguageScope, WordItem, WordItemMut,
    try_walk_content, try_walk_words, try_walk_words_scoped, visit_counted_words,
    walk_code_switch_spans, walk_content, walk_content_mut, walk_words, walk_words_bounded,
    walk_words_mut, walk_words_scoped,
};
