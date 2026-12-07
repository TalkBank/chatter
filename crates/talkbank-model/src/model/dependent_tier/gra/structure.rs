//! One immutable tier analysis, consumed by the whole-tier admission boundary.

use super::GraTier;
use super::graph::{CycleEvidence, GraObservation, RootEvidence};
use crate::{ErrorCode, ErrorSink, ParseError};

/// Shared facts borrowed from an unchanged tier. Consumers cannot pair a
/// second tier with these facts or mutate the tier while the analysis is live.
pub(crate) struct GraStructure<'a> {
    tier: &'a GraTier,
    observation: GraObservation,
}

impl<'a> GraStructure<'a> {
    /// Analyze one borrowed tier without certifying its validity or alignment.
    pub(crate) fn analyze(tier: &'a GraTier) -> Self {
        Self {
            tier,
            observation: GraObservation::inspect(tier.relations()),
        }
    }

    /// E723 and E724 survive removal of unrelated relations. The graph retains
    /// every edge for repeated indices, so deletion cannot expose a new cycle
    /// by selecting a different parent.
    pub(crate) fn report_monotone(self, errors: &impl ErrorSink) -> WholeGraCandidate<'a> {
        if let RootEvidence::Multiple(roots) = &self.observation.roots {
            errors.report(
                ParseError::at_location(
                    ErrorCode::GraMultipleRoots,
                    self.tier.location,
                    format!("%gra tier has {} ROOT relations, expected 1", roots.count()),
                )
                .with_suggestion("Re-run morphotag to regenerate valid %gra"),
            );
        }
        match self.observation.cycle {
            CycleEvidence::Present => errors.report(
                ParseError::at_location(
                    ErrorCode::GraCircularDependency,
                    self.tier.location,
                    "%gra tier has circular dependency",
                )
                .with_suggestion("Re-run morphotag to regenerate valid %gra"),
            ),
            CycleEvidence::Absent => {}
        }
        WholeGraCandidate(self)
    }
}

/// Monotone findings have been reported. Whole-tier checks still need admission.
pub(crate) struct WholeGraCandidate<'a>(GraStructure<'a>);

impl<'a> WholeGraCandidate<'a> {
    /// The utterance owns this pairing with its alignment diagnostics.
    /// Disputed alignments cannot support whole-tier findings.
    pub(crate) fn into_whole(
        self,
        mut alignment_diagnostics: impl Iterator<Item = &'a ParseError>,
    ) -> Option<WholeGra<'a>> {
        if alignment_diagnostics.any(|diagnostic| {
            matches!(
                diagnostic.code,
                ErrorCode::MorGraCountMismatch
                    | ErrorCode::GraInvalidWordIndex
                    | ErrorCode::GraInvalidHeadIndex
            )
        }) {
            None
        } else {
            Some(WholeGra { structure: self.0 })
        }
    }
}

/// A nonempty GRA tier whose alignment diagnostics do not dispute its whole
/// interpretation.
///
/// This gates sequential-index and missing-root checks, but
/// does not certify valid CHAT or a valid dependency tree.
///
/// Rejected lowering cannot construct a `GraTier`. `UnparsedGra` recovery never
/// reaches graph validation. The admitted analysis keeps its original borrow.
pub struct WholeGra<'a> {
    structure: GraStructure<'a>,
}

impl WholeGra<'_> {
    /// E721 and E722 consume the same root/cycle evidence already analyzed.
    pub(crate) fn validate_whole_tier(self, errors: &impl ErrorSink) {
        let GraStructure { tier, observation } = self.structure;
        if let Some(index_break) = observation.index_break {
            errors.report(
                ParseError::at_location(
                    ErrorCode::GraNonSequentialIndex,
                    tier.location,
                    format!(
                        "%gra indices not sequential: expected {}, found {}",
                        index_break.expected.as_usize() + 1,
                        index_break.observed
                    ),
                )
                .with_suggestion("Indices must be 1, 2, 3, ..., N"),
            );
        }
        if let (RootEvidence::Missing, CycleEvidence::Absent) =
            (observation.roots, observation.cycle)
        {
            errors.report(
                ParseError::at_location(
                    ErrorCode::GraNoRoot,
                    tier.location,
                    "%gra tier has no ROOT relation",
                )
                .with_suggestion("Re-run morphotag to regenerate valid %gra"),
            );
        }
    }
}
