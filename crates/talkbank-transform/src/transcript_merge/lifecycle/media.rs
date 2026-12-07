//! Merge draft media settlement and the receipt it produces.

use talkbank_model::model::{NonEmptyVec, TranscriptTimingEvidence, WrittenTiming};
use talkbank_model::validation::DeferredMedia;

use crate::media_timing::{
    MediaLinkError, MediaLinkage, link_sole_declaration, sole_declaration_linkage,
};
use crate::transcript_merge::{ChatFile, MergeInput};

use super::MergeDraft;

/// One merge input's `@Media` declaration with no timing evidence, admitted
/// as an obligation the draft settles: a linked one (E544's condition,
/// which would refuse the input) or an `unlinked` one whose linkage is
/// pending. Discharged by [`MergeDraft::settle_media`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaObligation {
    input: MergeInput,
    declaration: DeferredMedia,
}

impl MediaObligation {
    pub(super) const fn new(input: MergeInput, declaration: DeferredMedia) -> Self {
        Self { input, declaration }
    }

    /// The input whose declaration this is.
    #[must_use]
    pub const fn input(&self) -> MergeInput {
        self.input
    }

    /// The declaration's obligation, located in that input.
    #[must_use]
    pub const fn declaration(&self) -> &DeferredMedia {
        &self.declaration
    }
}

/// What [`MergeDraft::settle_media`] did to the draft's `@Media`, decided by
/// the draft's own timing evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaSettlementOutcome {
    /// The draft is timed: its declaration is linked, by this evidence.
    Linked {
        /// The linkage the declaration stated when first settled.
        before: MediaLinkage,
        /// The draft's first timing bullet (main tier, else `%wor`), the
        /// evidence E544 and E552 read, as observed by the latest settlement.
        evidence: WrittenTiming,
    },
    /// The draft is untimed: its `unlinked` declaration stays unlinked, with
    /// no evidence, since there is none.
    StaysUnlinked,
}

/// The receipt of [`MergeDraft::settle_media`]: what it did to the draft's
/// `@Media` ([`MediaSettlementOutcome`]) and the inputs' media obligations
/// it discharged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaSettlement {
    outcome: MediaSettlementOutcome,
    discharged: Vec<MediaObligation>,
}

impl MediaSettlement {
    /// What the settlement did, with the evidence when the draft is timed.
    #[must_use]
    pub const fn outcome(&self) -> MediaSettlementOutcome {
        self.outcome
    }

    /// The linkage the draft's `@Media` stated when first settled.
    #[must_use]
    pub const fn before(&self) -> MediaLinkage {
        match self.outcome {
            MediaSettlementOutcome::Linked { before, .. } => before,
            MediaSettlementOutcome::StaysUnlinked => MediaLinkage::Unlinked,
        }
    }

    /// The linkage it states now.
    #[must_use]
    pub const fn after(&self) -> MediaLinkage {
        match self.outcome {
            MediaSettlementOutcome::Linked { .. } => MediaLinkage::Linked,
            MediaSettlementOutcome::StaysUnlinked => MediaLinkage::Unlinked,
        }
    }

    /// The inputs' media obligations the settlement discharged (empty when
    /// neither input deferred one).
    #[must_use]
    pub fn discharged(&self) -> &[MediaObligation] {
        &self.discharged
    }
}

/// Why [`MergeDraft::settle_media`] could not settle. The draft and its
/// obligations are unchanged.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MediaSettleError {
    /// The draft has no timing evidence, and this input's untimed linked
    /// `@Media` (E544's condition) needs some. The obligation stays pending.
    #[error(
        "the merged draft has no timing evidence, and the {input:?} input's linked @Media needs some"
    )]
    UntimedLinkedInput {
        /// The first input, in reference then donor order, whose untimed
        /// linked declaration is pending.
        input: MergeInput,
    },
    /// The draft has no timing evidence, and its own `@Media` declaration
    /// is linked, which needs some.
    #[error("the merged draft has no timing evidence, and its @Media declaration is linked")]
    UntimedLinkedDraft,
    /// The draft's declaration cannot be linked, by the rule
    /// [`crate::media_timing::reconcile_media_timing`] applies.
    #[error(transparent)]
    Declaration(MediaLinkError),
}

/// One owner for outstanding obligations and the resulting settlement.
#[derive(Debug, Clone)]
pub(super) struct DraftMedia(DraftMediaState);

#[derive(Debug, Clone)]
enum DraftMediaState {
    Unsettled(Option<NonEmptyVec<MediaObligation>>),
    Settled {
        receipt: MediaSettlement,
        timing: SettlementTiming,
    },
}

/// Only a successful draft terminal-bullet edit can stale the
/// observation. The receipt also remains available as historical evidence.
#[derive(Debug, Clone, Copy)]
enum SettlementTiming {
    Current,
    Edited,
}

enum SettlementContext<'a> {
    First(&'a [MediaObligation]),
    Refresh(MediaLinkage),
}

impl DraftMedia {
    pub(super) fn new(pending: Vec<MediaObligation>) -> Self {
        Self(DraftMediaState::Unsettled(
            NonEmptyVec::try_from(pending).ok(),
        ))
    }

    pub(super) fn pending(&self) -> &[MediaObligation] {
        match &self.0 {
            DraftMediaState::Unsettled(pending) => pending.as_deref().unwrap_or(&[]),
            DraftMediaState::Settled { .. } => &[],
        }
    }

    pub(super) const fn settlement(&self) -> Option<&MediaSettlement> {
        match &self.0 {
            DraftMediaState::Unsettled(_) => None,
            DraftMediaState::Settled { receipt, .. } => Some(receipt),
        }
    }

    /// Authorize full validation only once no pending media obligation remains.
    pub(super) fn admit(self) -> Result<Option<MediaSettlement>, NonEmptyVec<MediaObligation>> {
        match self.0 {
            DraftMediaState::Unsettled(Some(obligations)) => Err(obligations),
            DraftMediaState::Unsettled(None) => Ok(None),
            DraftMediaState::Settled { receipt, .. } => Ok(Some(receipt)),
        }
    }

    pub(super) fn timing_edited(&mut self) {
        if let DraftMediaState::Settled { timing, .. } = &mut self.0 {
            *timing = SettlementTiming::Edited;
        }
    }

    fn settle(&mut self, file: &mut ChatFile) -> Result<MediaSettlementOutcome, MediaSettleError> {
        match &mut self.0 {
            DraftMediaState::Unsettled(pending) => {
                let outcome = settle_linkage(
                    file,
                    SettlementContext::First(pending.as_deref().unwrap_or(&[])),
                )?;
                let receipt = MediaSettlement {
                    outcome,
                    discharged: pending
                        .take()
                        .map(NonEmptyVec::into_vec)
                        .unwrap_or_default(),
                };
                self.0 = DraftMediaState::Settled {
                    receipt,
                    timing: SettlementTiming::Current,
                };
                Ok(outcome)
            }
            DraftMediaState::Settled { receipt, timing } => {
                if let SettlementTiming::Edited = timing {
                    receipt.outcome =
                        settle_linkage(file, SettlementContext::Refresh(receipt.before()))?;
                    *timing = SettlementTiming::Current;
                }
                Ok(receipt.outcome)
            }
        }
    }
}

fn settle_linkage(
    file: &mut ChatFile,
    context: SettlementContext<'_>,
) -> Result<MediaSettlementOutcome, MediaSettleError> {
    match file.timing_evidence() {
        TranscriptTimingEvidence::Recorded(recorded) => {
            let evidence = recorded.bullet().timing;
            let current = link_sole_declaration(file).map_err(MediaSettleError::Declaration)?;
            let before = match context {
                SettlementContext::First(_) => current,
                SettlementContext::Refresh(before) => before,
            };
            Ok(MediaSettlementOutcome::Linked { before, evidence })
        }
        TranscriptTimingEvidence::Absent => {
            if let SettlementContext::First(pending) = context
                && let Some(input) =
                    pending
                        .iter()
                        .find_map(|obligation| match obligation.declaration {
                            DeferredMedia::UntimedLinked(_) => Some(obligation.input),
                            DeferredMedia::LinkagePending(_) => None,
                        })
            {
                return Err(MediaSettleError::UntimedLinkedInput { input });
            }
            match sole_declaration_linkage(file).map_err(MediaSettleError::Declaration)? {
                MediaLinkage::Unlinked => Ok(MediaSettlementOutcome::StaysUnlinked),
                MediaLinkage::Linked => Err(MediaSettleError::UntimedLinkedDraft),
            }
        }
    }
}

impl<R> MergeDraft<R> {
    /// Settle the draft's `@Media` linkage from the draft's own timing
    /// evidence, the evidence E544 and E552 read, by the rule
    /// [`crate::media_timing::reconcile_media_timing`] applies (exactly one
    /// audio or video declaration; `missing`, `notrans`, no declaration or
    /// more than one is refused):
    ///
    /// - a timed draft's declaration is linked (an `unlinked` status is
    ///   removed), recorded as [`MediaSettlementOutcome::Linked`] with the
    ///   evidence;
    /// - an untimed draft's `unlinked` declaration stays unlinked, recorded
    ///   as [`MediaSettlementOutcome::StaysUnlinked`], unless an input's
    ///   untimed linked declaration is pending: that one needs timing.
    ///
    /// Discharges every pending [`MediaObligation`] and records a
    /// [`MediaSettlement`] on the draft. Settle after bullet edits to refresh
    /// its evidence. Repeated calls on an unchanged draft reuse the outcome.
    /// The receipt keeps the first linkage and the obligations it discharged.
    ///
    /// # Errors
    /// [`MediaSettleError::UntimedLinkedInput`] when the draft has no timing
    /// evidence and an input's untimed linked declaration is pending;
    /// [`MediaSettleError::UntimedLinkedDraft`] when it has none and the
    /// draft's declaration is linked; [`MediaSettleError::Declaration`] when its
    /// declaration is not one usable `@Media`. The draft and its obligations
    /// are then unchanged.
    pub fn settle_media(&mut self) -> Result<MediaSettlementOutcome, MediaSettleError> {
        self.media.settle(&mut self.file)
    }
}
