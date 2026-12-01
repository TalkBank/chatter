//! `%gra` hover resolver, shows the grammatical relation with dependency context.
//!
//! Resolves the `%gra` relation under the cursor (e.g. `1|2|NSUBJ`), then looks
//! up the aligned `%mor` item and main-tier word to provide a rich hover card
//! showing the full dependency triple alongside the word and its morphology.

use super::helpers::format_mor_word_label;
use crate::alignment::formatters::format_mor_item;
use crate::alignment::types::AlignmentHoverInfo;
use crate::alignment::view::{GraView, NativeUtteranceView};
use talkbank_model::alignment::GraHeadRef;
use talkbank_model::model::WriteChat;

/// Build hover info for a `%gra` relation under the cursor.
pub fn find_gra_tier_hover_info(
    source_view: &NativeUtteranceView<'_>,
) -> Option<AlignmentHoverInfo> {
    let utterance = source_view.utterance();
    let gra_tier = utterance.gra_tier()?;
    let view = GraView::new(source_view)?;
    let selected = view.at_target()?;
    let gra_relation = selected.relation();

    // Get mor tier to resolve word stems
    let mor_tier = utterance.mor_tier();

    // The dependent's position is 1-indexed over the %mor chunk sequence;
    // `format_mor_word_label` does the chunk projection.
    let word_stem = format_mor_word_label(mor_tier, gra_relation.index());

    // The head is ROOT or another word's position.
    let head_stem = match gra_relation.head() {
        GraHeadRef::Root => "ROOT".to_string(),
        GraHeadRef::Word(idx) => format_mor_word_label(mor_tier, idx),
    };

    // Find all children (words that depend on this word)
    let children: Vec<String> = gra_tier
        .relations()
        .iter()
        .filter(|r| r.head() == GraHeadRef::Word(gra_relation.index()))
        .map(|r| {
            let child_stem = format_mor_word_label(mor_tier, r.index());
            format!("{} ({})", child_stem, r.relation())
        })
        .collect();

    // Build hover info
    let mut details = vec![
        ("Word".to_string(), word_stem),
        ("Relation".to_string(), gra_relation.relation().to_string()),
        ("Head".to_string(), head_stem),
    ];

    // Add children if any
    if !children.is_empty() {
        details.push(("Dependents".to_string(), children.join(", ")));
    }

    let mut info = AlignmentHoverInfo::new("Grammatical Relation", gra_relation.to_string())
        .with_details(details);

    if let Some(host) = selected.host() {
        info.aligned_to_mor = Some(format_mor_item(host.item()));
        info.aligned_to_main = Some(host.source().to_chat_string());
    }

    Some(info)
}
