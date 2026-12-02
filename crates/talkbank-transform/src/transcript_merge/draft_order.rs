//! Explicit review-draft convention, never inferred chronological authority.
//!
//! An ordering frontier the evidence cannot settle is an [`Ambiguity`]. The
//! strict policy turns it into a [`MergeError`]; the flagged policy serializes
//! the reference first and records what it did. Between two utterances that
//! record is an [`OrderGuess`] on the later (donor) output utterance; where a
//! section marker is involved it is a [`DraftOrderReview`] in the merge's
//! header log, because a marker is not an output utterance.
use super::receipt::OrderGuess;
use super::*;

/// An unresolved section frontier, preserved for later listening review.
#[derive(Debug, Clone)]
pub enum DraftOrderReason {
    /// A section marker could not be positioned against the other source.
    Section {
        /// Preserved section marker text.
        header: String,
        /// Utterance from the competing source.
        competing: MergeOrigin,
        /// Previous recorded end, if available.
        previous_end: Option<u64>,
        /// Following recorded start, if available.
        next_start: Option<u64>,
    },
    /// Two section markers have no determined cross-source precedence.
    Sections {
        /// Reference section marker text.
        reference: String,
        /// Donor section marker text.
        donor: String,
    },
}

impl DraftOrderReason {
    /// A stable name for this reason, for a caller that stores it.
    #[must_use]
    pub const fn stored_name(&self) -> &'static str {
        match self {
            Self::Section { .. } => "section_against_utterance",
            Self::Sections { .. } => "sections",
        }
    }
}

impl From<DraftOrderReason> for MergeError {
    fn from(reason: DraftOrderReason) -> Self {
        match reason {
            DraftOrderReason::Section {
                header,
                competing,
                previous_end,
                next_start,
            } => Self::AmbiguousSectionPlacement {
                header,
                competing,
                previous_end,
                next_start,
            },
            DraftOrderReason::Sections { reference, donor } => {
                Self::AmbiguousSectionOrder { reference, donor }
            }
        }
    }
}

/// A frontier no evidence ordered.
pub(super) enum Ambiguity {
    /// Two utterances whose timing bounds overlap: the guess the flagged
    /// policy would make, boxed because it carries both sources' positions.
    Utterances(Box<OrderGuess>),
    /// A frontier involving a section marker.
    Section(DraftOrderReason),
}

impl From<DraftOrderReason> for Ambiguity {
    fn from(reason: DraftOrderReason) -> Self {
        Self::Section(reason)
    }
}

/// A boundary counted in output utterances, never CHAT lines or headers.
///
/// Constructed by assembly from its emitted utterances. Zero denotes the
/// boundary before the first utterance; the terminal boundary is also legal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutputUtteranceBoundary(usize);

impl OutputUtteranceBoundary {
    /// Number of output utterances preceding this boundary.
    pub fn utterances_before(self) -> usize {
        self.0
    }
}

/// A recorded section placement convention, for presentation outside the
/// transcript.
#[derive(Debug, Clone)]
pub struct DraftOrderReview {
    /// Output utterance boundary at which the unresolved frontier was encountered.
    pub before_output_utterance: OutputUtteranceBoundary,
    /// Unresolved frontier; no source speech was removed by this choice.
    pub reason: DraftOrderReason,
}

/// What the flagged policy did with an ambiguity; both serialize the
/// reference first.
pub(super) enum FlaggedResolution {
    /// A guess about the donor frontier utterance.
    Guess(OrderGuess),
    /// A section placement for the header log.
    Review(DraftOrderReview),
}

#[derive(Clone, Copy)]
pub(super) enum DraftOrderPolicy {
    Strict,
    FlaggedReferenceFirst,
}

impl DraftOrderPolicy {
    /// Refuse under the strict policy; record under the flagged one.
    pub(super) fn resolve(
        self,
        ambiguity: Ambiguity,
        boundary: usize,
    ) -> Result<FlaggedResolution, MergeError> {
        match (self, ambiguity) {
            (Self::Strict, Ambiguity::Utterances(guess)) => {
                Err(MergeError::AmbiguousUtteranceOrder {
                    reference: guess.reference,
                    donor: guess.donor,
                })
            }
            (Self::Strict, Ambiguity::Section(reason)) => Err(reason.into()),
            (Self::FlaggedReferenceFirst, Ambiguity::Utterances(guess)) => {
                Ok(FlaggedResolution::Guess(*guess))
            }
            (Self::FlaggedReferenceFirst, Ambiguity::Section(reason)) => {
                Ok(FlaggedResolution::Review(DraftOrderReview {
                    before_output_utterance: OutputUtteranceBoundary(boundary),
                    reason,
                }))
            }
        }
    }
}
