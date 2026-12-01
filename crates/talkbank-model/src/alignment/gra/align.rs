//! `%mor` chunk to `%gra` relation alignment.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier>

use crate::model::{GraTier, MorChunk, MorTier};
use crate::{ErrorCode, ParseError};

use super::{ComputedGraRows, GraAlignment, GraRows, ProjectionHeads};
use crate::alignment::format::format_positional_mismatch;
use crate::alignment::helpers::{TierPosition, to_chat_display_string as to_string};
use crate::alignment::{GraHeadRef, SemanticWordIndex1};

/// Align %mor tier to %gra tier
///
/// Performs 1-1 alignment validation between `%mor` chunks and `%gra` relations.
/// Continues alignment even on mismatch, creating error placeholders.
///
/// This API also accepts independently constructed tiers. Their zero word
/// indices report E712 when counts match; source parsing rejects that spelling
/// earlier with E709. Count mismatches report E720 instead of cascading range
/// findings. Alignment does not certify dependency-tree validity.
///
/// # Important: Chunks vs Items
///
/// %gra aligns with %mor **chunks**, not items!
/// - A single %mor item can produce multiple chunks due to clitics
/// - Example: `pro|it~v|be&PRES` → 2 chunks (pre-clitic + main)
/// - Use `MorTier::count_chunks()` to get the correct count
///
/// # Algorithm
///
/// 1. Count %mor tier chunks (including clitics)
/// 2. Count %gra tier relations
/// 3. Pair up indices 1-1 up to `min(mor_chunks`, `gra_relations`)
/// 4. Create error placeholders for extras
/// 5. Return alignment with collected errors
#[must_use]
pub fn align_mor_to_gra(mor: &MorTier, gra: &GraTier) -> GraAlignment {
    MorChunkInventory::observe(mor).align(gra)
}

/// The native chunk population belongs to the borrowed morphology tier.
#[derive(Clone, Copy)]
pub(crate) struct MorChunkInventory<'mor> {
    tier: &'mor MorTier,
    count: super::SourceCount<crate::alignment::GraIndex>,
}

impl<'mor> MorChunkInventory<'mor> {
    pub(crate) fn observe(tier: &'mor MorTier) -> Self {
        Self {
            tier,
            count: super::SourceCount::new(tier.count_chunks()),
        }
    }

    pub(crate) const fn tier(self) -> &'mor MorTier {
        self.tier
    }

    pub(crate) const fn count(self) -> usize {
        self.count.get()
    }

    pub(crate) fn align(self, gra: &GraTier) -> GraAlignment {
        GraInputs::observe(self, gra).admit().finish()
    }
}

/// Source tiers and their completed populations travel together into count admission.
struct GraInputs<'a> {
    mor: &'a MorTier,
    gra: &'a GraTier,
    counts: super::GraCardinality,
}
enum CountAdmission<'a> {
    Equal(EqualGra<'a>),
    Unequal(UnequalGra<'a>),
}
struct EqualGra<'a>(GraInputs<'a>);
struct UnequalGra<'a> {
    input: GraInputs<'a>,
    mismatch: CountMismatch,
}
enum CountMismatch {
    MissingRelations,
    ExtraRelations,
}
impl CountMismatch {
    const fn suggestion(self) -> &'static str {
        match self {
            Self::MissingRelations => {
                "Each %mor chunk (including pre/post-clitics) needs a %gra relation"
            }
            Self::ExtraRelations => "Remove extra %gra relations or add corresponding %mor chunks",
        }
    }
}
impl<'a> GraInputs<'a> {
    fn observe(mor: MorChunkInventory<'a>, gra: &'a GraTier) -> Self {
        Self {
            mor: mor.tier,
            gra,
            counts: super::GraCardinality::observe(mor.count, gra),
        }
    }
    fn admit(self) -> CountAdmission<'a> {
        match self.counts.mor_chunks().cmp(&self.counts.gra_relations()) {
            std::cmp::Ordering::Equal => CountAdmission::Equal(EqualGra(self)),
            std::cmp::Ordering::Greater => CountAdmission::Unequal(UnequalGra {
                input: self,
                mismatch: CountMismatch::MissingRelations,
            }),
            std::cmp::Ordering::Less => CountAdmission::Unequal(UnequalGra {
                input: self,
                mismatch: CountMismatch::ExtraRelations,
            }),
        }
    }
    fn matched_relations(&self) -> impl Iterator<Item = &crate::model::GrammaticalRelation> {
        self.gra.relations().iter().take(self.counts.common())
    }

    fn outside_head(
        &self,
        relation: &crate::model::GrammaticalRelation,
    ) -> Option<SemanticWordIndex1> {
        match relation.head() {
            GraHeadRef::Root => None,
            GraHeadRef::Word(head) => (head.as_usize() > self.counts.mor_chunks()).then_some(head),
        }
    }

    fn into_rows(self, outside: Option<SemanticWordIndex1>) -> GraRows {
        GraRows::Computed(ComputedGraRows {
            counts: self.counts,
            heads: outside.map_or(ProjectionHeads::WithinInventory, ProjectionHeads::Outside),
        })
    }
}
impl CountAdmission<'_> {
    fn finish(self) -> GraAlignment {
        match self {
            Self::Equal(equal) => equal.finish(),
            Self::Unequal(unequal) => unequal.finish(),
        }
    }
}
impl EqualGra<'_> {
    /// Count equality is the sole admission edge for authored index findings.
    fn finish(self) -> GraAlignment {
        let input = self.0;
        let max_index = input.counts.mor_chunks();
        let mut errors = Vec::new();
        let mut first_outside = None;
        for relation in input.matched_relations() {
            if relation.index().as_usize() > max_index {
                errors.push(
                    ParseError::at_location(
                        ErrorCode::GraInvalidWordIndex,
                        input.gra.location,
                        format!(
                            "%gra relation word index {} is out of bounds for %mor chunk count {}",
                            relation.index(),
                            max_index
                        ),
                    )
                    .with_suggestion(format!("Use word indices in range 1..={max_index}")),
                );
            }

            if let Some(head) = input.outside_head(relation) {
                first_outside.get_or_insert(head);
                errors.push(
                    ParseError::at_location(
                        ErrorCode::GraInvalidHeadIndex,
                        input.gra.location,
                        format!(
                            "%gra relation head index {} is out of bounds for %mor chunk count {}",
                            head.as_usize(),
                            max_index
                        ),
                    )
                    .with_suggestion(format!(
                        "Use head indices in range 0..={max_index} (0 marks ROOT)"
                    )),
                );
            }
        }
        GraAlignment {
            rows: input.into_rows(first_outside),
            errors,
        }
    }
}
impl UnequalGra<'_> {
    fn finish(self) -> GraAlignment {
        let input = self.input;
        let detailed_message = format_positional_mismatch(
            "%mor chunks",
            "%gra relations",
            &extract_mor_chunk_items(input.mor),
            &extract_gra_relation_items(input.gra),
        );
        let error = ParseError::at_location(
            ErrorCode::MorGraCountMismatch,
            input.mor.location,
            detailed_message,
        )
        .with_label_at(input.mor.location, "%mor tier")
        .with_label_at(input.gra.location, "%gra tier")
        .with_suggestion(self.mismatch.suggestion());
        // E720 already owns the diagnostic. Projection only needs the first
        // refused head, so subsequent matched rows need no membership check.
        let first_outside = input
            .matched_relations()
            .find_map(|relation| input.outside_head(relation));
        GraAlignment {
            rows: input.into_rows(first_outside),
            errors: vec![error],
        }
    }
}

/// Extract %mor chunks as individual [`TierPosition`]s for diagnostic display.
///
/// Delegates the chunk walk to [`MorTier::chunks`] so there is exactly one
/// definition of "the %mor chunk sequence" in the workspace. The only
/// responsibility here is rendering each chunk as a display string and
/// attaching the `description` label that downstream diagnostic formatting
/// expects for non-main chunks.
fn extract_mor_chunk_items(mor: &MorTier) -> Vec<TierPosition> {
    mor.chunks()
        .map(|chunk| match chunk {
            MorChunk::Main(item) => TierPosition {
                text: to_string(&item.main),
                description: None,
            },
            MorChunk::PostClitic(_, clitic) => TierPosition {
                text: to_string(clitic),
                description: Some("post-clitic".to_owned()),
            },
            MorChunk::Terminator(term) => TierPosition {
                text: term.to_string(),
                description: Some("terminator".to_owned()),
            },
        })
        .collect()
}

/// Extract %gra relations as `TierPositions` for diagnostic display.
fn extract_gra_relation_items(gra: &GraTier) -> Vec<TierPosition> {
    gra.relations()
        .iter()
        .map(|rel| TierPosition {
            text: to_string(rel),
            description: None,
        })
        .collect()
}
