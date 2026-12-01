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
    use super::super::GraLowering;
    use super::*;
    use crate::model::dependent_tier::test_relation;
    use crate::{ErrorCode, ErrorCollector, ParseOutcome};

    // Test concurrency gra-tier-isolation: each graph, immutable borrow and collector is test-
    // owned.

    // Test state gra-tier-state: local typed relation graphs and private diagnostic collectors
    // exercise the real lowering and analysis owners.

    /// Repeated indices are E721, but every authored dependency edge still
    /// contributes cycle evidence. Their order must not select a parent.
    /// Guards: Repeated authored indices preserve every dependency edge when finding cycles.
    /// Kind: policy
    /// Not a type: `GraLowering` consumes every relation outcome and `GraStructure` borrows one
    ///   immutable tier through whole-tier admission. The actual graph topology and duplicate-edge
    ///   order remain dynamic input properties.
    /// State: [gra-tier-state]
    /// Concurrency: [gra-tier-isolation]
    #[test]
    fn duplicate_indices_do_not_hide_a_cycle_behind_the_first_relation()
    -> Result<(), Box<dyn std::error::Error>> {
        for edges in [
            [(1, 0, "ROOT"), (1, 2, "DEP"), (2, 1, "DEP")],
            [(1, 2, "DEP"), (1, 0, "ROOT"), (2, 1, "DEP")],
        ] {
            let [first, remaining @ ..] = edges;
            let read = |(word, head, label)| test_relation(word, head, label);
            let tier = GraTier::new_gra(
                crate::Location::Unlocated,
                NonEmptyVec::try_new(read(first)?, remaining.into_iter().map(read))?,
            );
            let errors = ErrorCollector::new();
            validate_all(&tier, &errors);
            let codes = errors
                .into_vec()
                .into_iter()
                .map(|error| error.code)
                .collect::<Vec<_>>();
            assert!(codes.contains(&ErrorCode::GraNonSequentialIndex));
            assert!(
                codes.contains(&ErrorCode::GraCircularDependency),
                "{edges:?}: {codes:?}"
            );
        }
        Ok(())
    }

    /// Both graph checks, as dependent-tier validation runs them
    /// on a tier nothing disputes.
    ///
    /// A test of the RULES states its precondition by going through the
    /// witness rather than around it: `&[]` says no alignment diagnostic
    /// disputes this tier. Rejected lowering cannot supply a tier here.
    fn validate_all(tier: &GraTier, errors: &impl crate::ErrorSink) {
        let structure = super::super::structure::GraStructure::analyze(tier);
        structure.report_monotone(errors);
        if let Some(whole) = structure.into_whole(std::iter::empty()) {
            whole.validate_whole_tier(errors);
        }
    }

    /// A tier whose ROOT is its LAST relation has a root.
    ///
    /// The terminator exclusion used to drop a root at
    /// `index == relations.len()`, so this exact tier, which is
    /// `spec/rules/E604/gra-without-mor.cha`, was reported rootless.
    /// The observation snapshot recorded E722 against it as expected output.
    /// Guards: A final head-zero ROOT remains visible to whole-tier analysis.
    /// Kind: policy
    /// Not a type: `GraLowering` consumes every relation outcome and `GraStructure` borrows one
    ///   immutable tier through whole-tier admission. Root selection must inspect all admitted
    ///   relation positions.
    /// State: [gra-tier-state]
    /// Concurrency: [gra-tier-isolation]
    #[test]
    fn a_root_in_the_last_relation_is_still_a_root() -> Result<(), Box<dyn std::error::Error>> {
        let tier = GraTier::new_gra(
            crate::Location::Unlocated,
            NonEmptyVec::new(
                test_relation(1, 2, "NSUBJ")?,
                [test_relation(2, 0, "ROOT")?],
            ),
        );
        let errors = ErrorCollector::new();
        validate_all(&tier, &errors);
        assert!(
            !errors
                .into_vec()
                .iter()
                .any(|e| e.code == ErrorCode::GraNoRoot),
            "a tier ending in `2|0|ROOT` has a ROOT"
        );
        Ok(())
    }

    /// Guards: Both self-headed and head-zero multiple roots report E723 at
    ///   error severity.
    /// Kind: policy
    /// Not a type: `GraLowering` consumes every relation outcome and `GraStructure` borrows one
    ///   immutable tier through whole-tier admission. The graph's actual root multiplicity is
    ///   semantic input requiring analysis.
    /// State: [gra-tier-state]
    /// Concurrency: [gra-tier-isolation]
    #[test]
    fn both_root_encodings_report_multiple_roots() -> Result<(), Box<dyn std::error::Error>> {
        for (first_head, second_head) in [(0, 0), (1, 2)] {
            let tier = GraTier::new_gra(
                crate::Location::Unlocated,
                NonEmptyVec::new(
                    test_relation(1, first_head, "ROOT")?,
                    [
                        test_relation(2, second_head, "ROOT")?,
                        test_relation(3, 2, "PUNCT")?,
                    ],
                ),
            );
            let errors = ErrorCollector::new();
            validate_all(&tier, &errors);
            let diagnostics = errors.into_vec();
            assert!(
                diagnostics
                    .iter()
                    .any(|e| e.code == ErrorCode::GraMultipleRoots),
                "two surviving ROOTs are two ROOTs the author wrote"
            );
        }
        Ok(())
    }

    /// Guards: A dependency cycle in a nonempty tier reports E724.
    /// Kind: policy
    /// Not a type: `GraLowering` consumes every relation outcome and `GraStructure` borrows one
    ///   immutable tier through whole-tier admission. A complete tier can still contain an invalid
    ///   actual graph.
    /// State: [gra-tier-state]
    /// Concurrency: [gra-tier-isolation]
    #[test]
    fn a_dependency_cycle_reports_an_error() -> Result<(), Box<dyn std::error::Error>> {
        let tier = GraTier::new_gra(
            crate::Location::Unlocated,
            NonEmptyVec::new(
                test_relation(1, 2, "NSUBJ")?,
                [test_relation(2, 1, "OBJ")?, test_relation(3, 2, "PUNCT")?],
            ),
        );
        let errors = ErrorCollector::new();
        validate_all(&tier, &errors);
        let diagnostics = errors.into_vec();
        assert!(
            diagnostics
                .iter()
                .any(|e| e.code == ErrorCode::GraCircularDependency),
            "a cycle among the survivors is a cycle the author wrote"
        );
        Ok(())
    }

    /// Rejection before, between or after accepted relations cannot produce a graph.
    /// Guards: A rejection at any relation position refuses the whole lowered tier.
    /// Kind: boundary
    /// Not a type: `GraLowering` consumes every relation outcome and `GraStructure` borrows one
    ///   immutable tier through whole-tier admission. Raw producer outcomes must enter the
    ///   all-or-rejected collection boundary.
    /// State: [gra-tier-state]
    /// Concurrency: [gra-tier-isolation]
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

    /// Successful lowering still admits graph-invalid data for validation.
    /// Construction success is not a certificate of CHAT validity.
    /// Guards: A complete nonsequential rootless tier retains both independent findings.
    /// Kind: policy
    /// Not a type: `GraLowering` consumes every relation outcome and `GraStructure` borrows one
    ///   immutable tier through whole-tier admission. Diagnostic co-reporting over the actual graph
    ///   is a semantic policy.
    /// State: [gra-tier-state]
    /// Concurrency: [gra-tier-isolation]
    #[test]
    fn the_same_tier_reports_both_when_nothing_was_dropped()
    -> Result<(), Box<dyn std::error::Error>> {
        let tier = GraTier::new_gra(
            crate::Location::Unlocated,
            NonEmptyVec::new(test_relation(2, 1, "PUNCT")?, []),
        );
        let errors = ErrorCollector::new();
        validate_all(&tier, &errors);
        let reported = errors.into_vec();
        assert!(reported.iter().any(|e| e.code == ErrorCode::GraNoRoot));
        assert!(
            reported
                .iter()
                .any(|e| e.code == ErrorCode::GraNonSequentialIndex)
        );
        Ok(())
    }

    /// A well-formed dependency set emits no structural diagnostics.
    /// Guards: An ordered self-headed ROOT tree validates without findings.
    /// Kind: policy
    /// Not a type: `GraLowering` consumes every relation outcome and `GraStructure` borrows one
    ///   immutable tier through whole-tier admission. Whole-tier admission establishes completeness
    ///   while root convention is a semantic choice.
    /// State: [gra-tier-state]
    /// Concurrency: [gra-tier-isolation]
    #[test]
    fn test_validate_structure_valid() -> Result<(), Box<dyn std::error::Error>> {
        // TalkBank convention: ROOT head points to self
        let tier = GraTier::new_gra(
            crate::Location::Unlocated,
            NonEmptyVec::new(
                test_relation(1, 2, "DET")?,
                [
                    test_relation(2, 3, "NSUBJ")?,
                    test_relation(3, 3, "ROOT")?,
                    test_relation(4, 3, "PUNCT")?,
                ],
            ),
        );
        let errors = ErrorCollector::new();
        validate_all(&tier, &errors);
        assert_eq!(errors.into_vec().len(), 0);
        Ok(())
    }

    /// Non-sequential indices trigger `E721`.
    /// Guards: A swapped relation index reports the nonsequential-index finding.
    /// Kind: policy
    /// Not a type: `GraLowering` consumes every relation outcome and `GraStructure` borrows one
    ///   immutable tier through whole-tier admission. Raw authored numeric indices remain available
    ///   for contextual validation.
    /// State: [gra-tier-state]
    /// Concurrency: [gra-tier-isolation]
    #[test]
    fn test_validate_structure_non_sequential() -> Result<(), Box<dyn std::error::Error>> {
        let tier = GraTier::new_gra(
            crate::Location::Unlocated,
            NonEmptyVec::new(
                test_relation(1, 3, "NSUBJ")?,
                [
                    test_relation(3, 3, "ROOT")?, // gap: expected 2
                    test_relation(2, 3, "OBJ")?,
                ],
            ),
        );
        let errors = ErrorCollector::new();
        validate_all(&tier, &errors);
        let errs = errors.into_vec();
        assert!(
            errs.iter()
                .any(|e| e.code == ErrorCode::GraNonSequentialIndex)
        );
        Ok(())
    }

    /// `head=0` is accepted as a valid root encoding.
    /// Guards: An ordered head-zero ROOT tree validates cleanly.
    /// Kind: policy
    /// Not a type: `GraLowering` consumes every relation outcome and `GraStructure` borrows one
    ///   immutable tier through whole-tier admission. The accepted root convention is an actual
    ///   graph policy.
    /// State: [gra-tier-state]
    /// Concurrency: [gra-tier-isolation]
    #[test]
    fn test_validate_structure_root_head_zero_allowed() -> Result<(), Box<dyn std::error::Error>> {
        // UD convention: ROOT head=0 is now allowed (no warning)
        let tier = GraTier::new_gra(
            crate::Location::Unlocated,
            NonEmptyVec::new(
                test_relation(1, 2, "NSUBJ")?,
                [test_relation(2, 0, "ROOT")?, test_relation(3, 2, "OBJ")?],
            ),
        );
        let errors = ErrorCollector::new();
        validate_all(&tier, &errors);
        let errs = errors.into_vec();
        assert_eq!(errs.len(), 0); // No errors - head=0 is valid
        Ok(())
    }

    /// A self-headed non-ROOT relation is a cycle, not a second ROOT.
    /// Guards: A self-headed NMOD reports a cycle without acquiring ROOT meaning.
    /// Kind: policy
    /// Not a type: `GraLowering` consumes every relation outcome and `GraStructure` borrows one
    ///   immutable tier through whole-tier admission. The relation label and numeric self-reference
    ///   have distinct semantic roles.
    /// State: [gra-tier-state]
    /// Concurrency: [gra-tier-isolation]
    #[test]
    fn test_validate_structure_self_headed_non_root_reports_cycle_not_multiple_roots()
    -> Result<(), Box<dyn std::error::Error>> {
        let tier = GraTier::new_gra(
            crate::Location::Unlocated,
            NonEmptyVec::new(
                test_relation(1, 0, "ROOT")?,
                [
                    test_relation(2, 1, "DEP")?,
                    test_relation(3, 3, "NMOD")?,
                    test_relation(4, 1, "PUNCT")?,
                ],
            ),
        );
        let errors = ErrorCollector::new();
        validate_all(&tier, &errors);
        let errs = errors.into_vec();

        assert!(
            errs.iter()
                .any(|e| e.code == ErrorCode::GraCircularDependency),
            "self-headed non-ROOT relations must be treated as circular dependencies"
        );
        assert!(
            !errs.iter().any(|e| e.code == ErrorCode::GraMultipleRoots),
            "self-headed non-ROOT relations must not be counted as extra ROOTs"
        );
        Ok(())
    }

    /// A rootless 2-cycle should report the cycle itself, not cascade into an
    /// additional "no ROOT" diagnostic.
    /// Guards: A rootless dependency cycle suppresses the consequent missing-root finding.
    /// Kind: policy
    /// Not a type: `GraLowering` consumes every relation outcome and `GraStructure` borrows one
    ///   immutable tier through whole-tier admission. Diagnostic precedence depends on the analyzed
    ///   graph rather than enum completeness.
    /// State: [gra-tier-state]
    /// Concurrency: [gra-tier-isolation]
    #[test]
    fn test_validate_structure_rootless_two_cycle_reports_cycle_not_no_root()
    -> Result<(), Box<dyn std::error::Error>> {
        let tier = GraTier::new_gra(
            crate::Location::Unlocated,
            NonEmptyVec::new(
                test_relation(1, 2, "DEP")?,
                [
                    test_relation(2, 1, "PARATAXIS")?,
                    test_relation(3, 1, "PUNCT")?,
                ],
            ),
        );
        let errors = ErrorCollector::new();
        validate_all(&tier, &errors);
        let errs = errors.into_vec();

        assert!(
            errs.iter()
                .any(|e| e.code == ErrorCode::GraCircularDependency),
            "rootless 2-cycles must report E724"
        );
        assert!(
            !errs.iter().any(|e| e.code == ErrorCode::GraNoRoot),
            "rootless 2-cycles must not additionally report E722 when the lack \
             of a root is just a consequence of the cycle"
        );
        Ok(())
    }
}
