//! Shared lookup helpers for tier hover resolvers.
//!
//! Text-tier source selection and model-owned MOR/GRA label presentation.
//! Canonical relationship and native item admission live in `alignment::view`.

use talkbank_model::alignment::{GraHeadRef, MorItemIndex, SemanticWordIndex1};
use talkbank_model::model::{GrammaticalRelation, MorTier, Utterance};

/// Format a `%mor` chunk label for a 1-indexed semantic word position from `%gra`.
///
/// `%gra` relation indices address the `%mor` **chunk** sequence (each item's
/// main word, then its post-clitics, then the terminator), not the smaller
/// `items` list. The actual chunk walk lives in `talkbank-model` as
/// [`MorTier::chunk_at`]; this helper is a thin presentation adapter that
/// takes the typed 1-indexed semantic position and asks the model for its
/// 0-indexed chunk and falls back to a `"word N"` placeholder when the
/// index is out of range (e.g. points at the terminator, which has no lemma,
/// or past the end of the tier).
fn format_mor_word_label(mor_tier: &MorTier, word_index: SemanticWordIndex1) -> String {
    mor_tier
        .chunk_at(word_index.to_chunk_index().as_usize())
        .and_then(|chunk| chunk.lemma().map(str::to_owned))
        .unwrap_or_else(|| format!("word {word_index}"))
}

/// Resolve a MOR item's first chunk through the model-owned index bridge and
/// computed GRA alignment. An item index cannot be used directly as a chunk.
pub(super) fn gra_relation_for_mor_item(
    utterance: &Utterance,
    item: MorItemIndex,
) -> Option<&GrammaticalRelation> {
    utterance.gra_pairing().ok()?.relation_for_host(item)
}

/// Format the `%gra` summary shown alongside aligned `%mor`/main-tier hover info.
pub fn format_gra_alignment_text(mor_tier: &MorTier, relation: &GrammaticalRelation) -> String {
    let (head_word, head_role) = match relation.head() {
        GraHeadRef::Root => ("ROOT".to_string(), "root of sentence"),
        GraHeadRef::Word(idx) => (
            format!("{} (word {idx})", format_mor_word_label(mor_tier, idx),),
            "dependent",
        ),
    };

    format!("{} → {head_word} ({head_role})", relation.relation())
}
