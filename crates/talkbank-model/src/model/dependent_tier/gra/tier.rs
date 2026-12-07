//! `%gra` tier model and structural validation helpers.
//!
//! CHAT reference anchors:
//! - [Grammatical relations tier](https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier)
//! - [Morphological tier](https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier)

use super::super::WriteChat;
use super::relation::GrammaticalRelation;
use super::tier_type::GraTierType;
use crate::alignment::indices::SemanticWordIndex1;
use crate::model::NonEmptyVec;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift};

/// Grammatical relations tier (%gra).
///
/// Contains dependency syntax annotations using Universal Dependencies relations.
/// Each relation specifies how morphological chunks in the %mor tier relate syntactically.
///
/// # Alignment with %mor
///
/// The %gra tier aligns with **morphological chunks**, not individual %mor items:
/// - Clitics in %mor (e.g., `pro|it~v|be`) produce **two** %gra relations
/// - Non-clitic words produce **one** %gra relation each
/// - Terminators get their own %gra relation (typically PUNCT)
///
/// # Dependency Relations
///
/// Uses Universal Dependencies relation types including:
/// - **ROOT**: Main predicate of sentence (head = 0)
/// - **NSUBJ**: Nominal subject
/// - **OBJ**: Direct object
/// - **IOBJ**: Indirect object
/// - **DET**: Determiner
/// - **AMOD**: Adjectival modifier
/// - **ADVMOD**: Adverbial modifier
/// - **PUNCT**: Punctuation
///
/// A label is a UD universal relation, optionally followed by a
/// language-specific subtype (`NMOD-POSS`, `ACL-RELCL`). The head is a
/// closed set of 37 and is enforced by validation (`E761`); subtypes are
/// open by UD's own design and are not checked.
///
/// # CHAT Manual Reference
///
/// - [Grammatical Relations Tier](https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier)
/// - [Universal Dependencies](https://universaldependencies.org/)
///
/// Note: The legacy CLAN MOR manual has been removed from the TalkBank
/// website. GRA now follows UD-oriented conventions documented in the
/// CHAT manual.
///
/// # Example
///
/// ```
/// use talkbank_model::Location;
/// use talkbank_model::model::{GraTier, GrammaticalRelation, NonEmptyVec};
///
/// // Create a %gra tier
/// let first = GrammaticalRelation::from_numbers(1, 2, "NSUBJ".try_into().unwrap()).unwrap();
/// let remaining = [
///     GrammaticalRelation::from_numbers(2, 0, "ROOT".try_into().unwrap()).unwrap(),
///     GrammaticalRelation::from_numbers(3, 2, "OBJ".try_into().unwrap()).unwrap(),
///     GrammaticalRelation::from_numbers(4, 2, "PUNCT".try_into().unwrap()).unwrap(),
/// ];
/// let gra = GraTier::new_gra(Location::Unlocated, NonEmptyVec::new(first, remaining));
/// ```
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
pub struct GraTier {
    /// Type of grammatical relations tier.
    pub tier_type: GraTierType,

    /// Dependency relations for each morphological chunk.
    ///
    /// Each relation specifies `word_index`, `head_index`, and `relation_type`.
    /// Relations are in the same order as morphological chunks in the %mor tier.
    relations: NonEmptyVec<GrammaticalRelation>,

    /// Source span for error reporting (not serialized to JSON)
    #[serde(skip, default = "crate::Location::unlocated")]
    #[schemars(skip)]
    pub location: crate::Location,
}

impl GraTier {
    /// Constructs a grammatical-relations tier from at least one relation.
    ///
    /// This builder does not certify source origin or validity. Parsers record
    /// observed outcomes with [`super::GraLowering`], which rejects the entire
    /// construction if any relation was rejected.
    pub fn new_gra(
        location: impl Into<crate::Location>,
        relations: NonEmptyVec<GrammaticalRelation>,
    ) -> Self {
        Self {
            tier_type: GraTierType::Gra,
            relations,
            location: location.into(),
        }
    }

    /// Borrows the list of grammatical relations.
    #[must_use]
    pub fn relations(&self) -> &[GrammaticalRelation] {
        self.relations.as_slice()
    }

    /// Return the relation at a 1-indexed `%gra` semantic position.
    ///
    /// This is the typed accessor for callers that already work in the
    /// author-written `%gra` index/head space and want to avoid ad hoc
    /// `index - 1` conversions.
    #[must_use]
    pub fn relation_at_semantic_index(
        &self,
        index: SemanticWordIndex1,
    ) -> Option<&GrammaticalRelation> {
        self.relations.get(index.to_chunk_index().as_usize())
    }

    /// Consumes the tier and returns the underlying grammatical relations.
    #[must_use]
    pub fn into_relations(self) -> Vec<GrammaticalRelation> {
        self.relations.into_vec()
    }

    pub(crate) fn replace_relations(&mut self, relations: NonEmptyVec<GrammaticalRelation>) {
        self.relations = relations;
    }

    /// Number of dependency edges in this tier.
    #[must_use]
    pub fn relation_count(&self) -> usize {
        self.relations.len()
    }

    /// Serialize full `%gra` line to an owned string.
    #[must_use]
    pub fn to_chat(&self) -> String {
        crate::model::ChatString::render(|w| self.write_chat(w))
    }

    /// Write tier content only (relations), without the tier prefix (%gra:\t).
    ///
    /// This is used for roundtrip testing against golden data that contains
    /// content-only, and for the `TreeSitterParser` API which expects content-only input.
    pub fn write_content<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        for (i, rel) in self.relations.iter().enumerate() {
            if i > 0 {
                w.write_char(' ')?;
            }
            rel.write_chat(w)?;
        }

        Ok(())
    }

    /// Serialize content-only `%gra` payload to an owned string.
    #[must_use]
    pub fn to_content(&self) -> String {
        crate::model::ChatString::render(|w| self.write_content(w))
    }
}

impl WriteChat for GraTier {
    /// Serializes one full `%gra` line.
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        // Write tier type prefix
        match self.tier_type {
            GraTierType::Gra => w.write_str("%gra:\t")?,
        }

        self.write_content(w)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{GraLowering, test_relation};
    use crate::ParseOutcome;

    /// Rejection before, between or after accepted relations cannot produce a graph.
    /// Guards: A rejection at any relation position refuses the whole lowered tier.
    /// Kind: boundary
    /// Not a type: `GraLowering` consumes raw producer outcomes. A refusal at the first, middle,
    ///   or final position still must take the same all-or-rejected transition.
    /// State: Pure local relation outcomes enter the actual lowering boundary.
    /// Concurrency: Each lowering owns the inputs it consumes.
    #[test]
    fn rejected_lowering_never_constructs_a_partial_tier() -> Result<(), Box<dyn std::error::Error>>
    {
        for rejected_at in 0..3 {
            let observe = |index: u32| {
                if index == rejected_at {
                    Ok(ParseOutcome::Rejected)
                } else {
                    test_relation(index + 1, 0, "ROOT").map(ParseOutcome::Parsed)
                }
            };
            let mut lowering = GraLowering::start(observe(0)?, 3);
            for index in 1..3 {
                lowering.record(observe(index)?);
            }
            assert!(matches!(
                lowering.finish(crate::Location::Unlocated),
                ParseOutcome::Rejected
            ));
        }
        Ok(())
    }
}
