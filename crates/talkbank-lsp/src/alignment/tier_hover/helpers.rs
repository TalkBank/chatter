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
pub fn format_mor_word_label(mor_tier: Option<&MorTier>, word_index: SemanticWordIndex1) -> String {
    mor_tier
        .and_then(|mor| mor.chunk_at(word_index.to_chunk_index().as_usize()))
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
            format!(
                "{} (word {idx})",
                format_mor_word_label(Some(mor_tier), idx),
            ),
            "dependent",
        ),
    };

    format!("{} → {head_word} ({head_role})", relation.relation())
}

#[cfg(test)]
mod tests {
    use super::format_mor_word_label;
    use talkbank_model::alignment::SemanticWordIndex1;

    fn word(position: u32) -> SemanticWordIndex1 {
        SemanticWordIndex1::new(position).expect("positive test position")
    }
    use crate::test_fixtures::{first_utterance, valid_chat};

    /// A `%gra` relation on a post-clitic must resolve to the clitic's lemma,
    /// not to the next `%mor` item's lemma.
    ///
    /// `*CHI: it's cookie .` under `%mor: pron|it~aux|be n|cookie .` expands
    /// to four `%gra` chunks: `it` (item 0), `be` (post-clitic of item 0),
    /// `cookie` (item 1), terminator. Semantic word indices used by `%gra`
    /// relations are 1-indexed over that chunk sequence, so word 2 is the
    /// `be` clitic, not `cookie`.
    ///
    /// Before the fix, `format_mor_word_label` indexed `mor.items` directly
    /// with `word_index - 1`, so word 2 returned `"cookie"` and word 3 fell
    /// off the end into a `"word 3"` fallback. Root cause: semantic word
    /// indices address mor *chunks*, not mor *items*.
    /// Guards: GRA display labels resolve authored one-based positions through expanded MOR chunks.
    /// Kind: boundary
    /// Not a type: MOR chunks carry host/clitic classification, and the model owns one-based
    ///   semantic conversion. Actual parsed pronoun-clitic-cookie bytes must supply the it be
    ///   and cookie lemmas displayed for authored semantic positions one two and three.
    /// State: One quiet native model review retains actual parsing and completed alignment.
    /// Concurrency: The parser review and presentation buffers are local immutable owners.
    #[test]
    fn gra_word_label_with_post_clitic_resolves_to_clitic_lemma() -> Result<(), String> {
        let file = valid_chat(
            "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n\
             @ID:\teng|corpus|CHI|||||Target_Child|||\n\
             *CHI:\tit's cookie .\n%mor:\tpron|it~aux|be n|cookie .\n@End\n",
        )?;
        let utterance = first_utterance(&file)?;
        let mor = utterance
            .mor_tier()
            .ok_or_else(|| "the %mor line built no tier".to_string())?;

        // Semantic word 1: chunk 0, the main word of item 0.
        assert_eq!(format_mor_word_label(Some(mor), word(1)), "it");
        // Semantic word 2: chunk 1, the post-clitic of item 0, which the
        // items-indexed version returned as "cookie".
        assert_eq!(format_mor_word_label(Some(mor), word(2)), "be");
        // Semantic word 3: chunk 2, the main word of item 1, which the
        // items-indexed version fell off the end of into "word 3".
        assert_eq!(format_mor_word_label(Some(mor), word(3)), "cookie");
        Ok(())
    }
}
