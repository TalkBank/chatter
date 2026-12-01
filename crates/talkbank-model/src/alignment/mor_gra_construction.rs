//! Co-construction primitive for `(MorTier, GraTier)` pairs that
//! enforces alignment as a constructor invariant.
//!
//! [`try_align_mor_gra`] takes word-side mors, word-side gra
//! relations, and a [`MorGraTerminatorSlot`] (the terminator and its
//! paired dependency relation), validates that chunks and relations
//! line up, and produces both tiers together. Either both come out
//! aligned, or construction fails with a typed
//! [`MorGraConstructionError`].

use crate::model::content::Terminator;
use crate::model::dependent_tier::{GraTier, GrammaticalRelation, Mor, MorTier};

/// Terminator and its paired `%gra` relation, traveling together.
///
/// Both halves are required to construct a paired `(MorTier, GraTier)`
/// via [`try_align_mor_gra`]; supplying the morphology terminator
/// without its dependency relation (or vice versa) is impossible at
/// the type level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MorGraTerminatorSlot {
    /// Typed CHAT terminator (`.`, `?`, `!`, CA-prosody arrow, …).
    pub terminator: Terminator,
    /// `%gra` relation paired with the terminator slot. Conventionally
    /// `index = total_chunks + 1, head = root_chunk_idx, relation = PUNCT`.
    pub relation: GrammaticalRelation,
}

/// Construction-time error class for the co-construction primitive.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum MorGraConstructionError {
    /// Item-side chunk count from `MorItem`s does not match the
    /// item-side `GrammaticalRelation` count.
    #[error("%mor/%gra count mismatch: {mor_chunks} mor chunks vs {gra_relations} gra relations")]
    CountMismatch {
        /// Total chunks across `mor_items` (sum of `Mor::count_chunks`).
        mor_chunks: usize,
        /// Number of supplied item-side `GrammaticalRelation`s.
        gra_relations: usize,
    },
}

/// Build paired `(MorTier, GraTier)` enforcing chunk-relation alignment.
///
/// `item_relations` covers word/clitic chunks only and excludes the
/// terminator's relation; the terminator slot is supplied separately
/// as a [`MorGraTerminatorSlot`]. Returns `(MorTier, GraTier)` where
/// `mor.count_chunks() == gra.relation_count()` is guaranteed by construction.
pub fn try_align_mor_gra(
    mor_items: Vec<Mor>,
    item_relations: Vec<GrammaticalRelation>,
    terminator_slot: MorGraTerminatorSlot,
    location: impl Into<crate::Location>,
) -> Result<(MorTier, GraTier), MorGraConstructionError> {
    let location: crate::Location = location.into();
    let mor_chunks: usize = mor_items
        .iter()
        .map(super::super::model::dependent_tier::mor::item::Mor::count_chunks)
        .sum();
    if mor_chunks != item_relations.len() {
        return Err(MorGraConstructionError::CountMismatch {
            mor_chunks,
            gra_relations: item_relations.len(),
        });
    }
    let MorGraTerminatorSlot {
        terminator,
        relation: terminator_relation,
    } = terminator_slot;
    let mor = MorTier::new_mor(location, mor_items, terminator);
    let all_relations = crate::model::NonEmptyVec::with_last(item_relations, terminator_relation);
    let gra = GraTier::new_gra(location, all_relations);
    Ok((mor, gra))
}

#[cfg(test)]
mod tests {
    //! These build their inputs by hand ON PURPOSE: `try_align_mor_gra` is a
    //! CONSTRUCTOR fed by a tagger with `Mor` items and relations it made,
    //! never by parsed text, so a hand-built argument list is exactly what
    //! production hands it. Every `crate::Location::Unlocated` here is the constructor's
    //! own span argument.
    use super::*;
    use crate::model::dependent_tier::test_relation;
    use crate::model::dependent_tier::{
        MorStem, MorStemRefusal, MorWord, PosCategory, PosCategoryLiteral,
    };

    /// A one-word item; the stem is admitted at run time, so a refused
    /// lemma fails the test through `?` rather than a panic.
    fn simple_mor(pos: PosCategoryLiteral, lemma: &str) -> Result<Mor, MorStemRefusal> {
        Ok(Mor::new(MorWord::new(
            PosCategory::from(pos),
            MorStem::new(lemma)?,
        )))
    }

    fn term_slot(
        index: u32,
        head: u32,
    ) -> Result<MorGraTerminatorSlot, Box<dyn std::error::Error>> {
        Ok(MorGraTerminatorSlot {
            terminator: Terminator::Period {
                location: crate::Location::Unlocated,
            },
            relation: test_relation(index, head, "PUNCT")?,
        })
    }

    /// Equal counts produce aligned tiers.
    /// Guards: Two MOR items and their terminator produce three aligned chunks.
    /// Kind: boundary
    /// Not a type: The constructor consumes owned morphology and relation lists and admits their
    ///   joint shape. Independently supplied tagger lists require a runtime cardinality comparison.
    /// State: none
    /// Concurrency: none
    #[test]
    fn aligned_inputs_succeed() -> Result<(), Box<dyn std::error::Error>> {
        let mors = vec![
            simple_mor(crate::pos_category!("pron"), "I")?,
            simple_mor(crate::pos_category!("verb"), "go")?,
        ];
        let item_relations = vec![test_relation(1, 2, "NSUBJ")?, test_relation(2, 0, "ROOT")?];
        let (mor, gra) = try_align_mor_gra(
            mors,
            item_relations,
            term_slot(3, 2)?,
            crate::Location::Unlocated,
        )
        .map_err(|error| format!("aligns: {error:?}"))?;
        assert_eq!(mor.count_chunks(), gra.relation_count());
        assert_eq!(mor.count_chunks(), 3);
        Ok(())
    }

    /// Item-side chunk-count mismatch produces a typed `CountMismatch` error.
    /// Guards: One MOR chunk against two relations returns the observed counts.
    /// Kind: boundary
    /// Not a type: The constructor consumes owned morphology and relation lists and admits their
    ///   joint shape. Raw tagger output can disagree before the consuming alignment admission.
    /// State: none
    /// Concurrency: none
    #[test]
    fn mismatched_counts_fail() -> Result<(), Box<dyn std::error::Error>> {
        let mors = vec![simple_mor(crate::pos_category!("pron"), "I")?];
        let item_relations = vec![test_relation(1, 0, "ROOT")?, test_relation(2, 0, "EXTRA")?];
        let err = try_align_mor_gra(
            mors,
            item_relations,
            term_slot(3, 1)?,
            crate::Location::Unlocated,
        )
        .err()
        .ok_or("should mismatch")?;
        assert_eq!(
            err,
            MorGraConstructionError::CountMismatch {
                mor_chunks: 1,
                gra_relations: 2,
            }
        );
        Ok(())
    }

    /// MWT-joined Mor (one item, two chunks) requires two `item_relations`.
    /// Guards: An item containing a post-clitic consumes two item relations.
    /// Kind: boundary
    /// Not a type: The constructor consumes owned morphology and relation lists and admits their
    ///   joint shape. Clitic expansion changes semantic chunk cardinality independently of item
    ///   count.
    /// State: none
    /// Concurrency: none
    #[test]
    fn mwt_chunks_require_matching_relations() -> Result<(), Box<dyn std::error::Error>> {
        // pro|it~aux|be, one Mor, two chunks (main + post-clitic).
        let it = Mor::new(MorWord::new(
            PosCategory::from(crate::pos_category!("pron")),
            MorStem::new("it")?,
        ))
        .with_post_clitic(MorWord::new(
            PosCategory::from(crate::pos_category!("aux")),
            MorStem::new("be")?,
        ));
        let item_relations = vec![test_relation(1, 0, "ROOT")?, test_relation(2, 1, "AUX")?];
        let (mor, gra) = try_align_mor_gra(
            vec![it],
            item_relations,
            term_slot(3, 1)?,
            crate::Location::Unlocated,
        )
        .map_err(|error| format!("aligns: {error:?}"))?;
        assert_eq!(mor.count_chunks(), 3);
        assert_eq!(gra.relation_count(), 3);
        Ok(())
    }

    /// Terminator-only utterance (zero items) succeeds and produces a
    /// length-1 `GraTier` (just the terminator's PUNCT).
    /// Guards: Zero lexical items still bind one punctuation relation.
    /// Kind: boundary
    /// Not a type: The constructor consumes owned morphology and relation lists and admits their
    ///   joint shape. The constructor policy counts an explicit terminator even for empty tagger
    ///   output.
    /// State: none
    /// Concurrency: none
    #[test]
    fn empty_items_succeed() -> Result<(), Box<dyn std::error::Error>> {
        let (mor, gra) =
            try_align_mor_gra(vec![], vec![], term_slot(1, 0)?, crate::Location::Unlocated)
                .map_err(|error| format!("aligns: {error:?}"))?;
        assert_eq!(mor.count_chunks(), 1);
        assert_eq!(gra.relation_count(), 1);
        Ok(())
    }
}
