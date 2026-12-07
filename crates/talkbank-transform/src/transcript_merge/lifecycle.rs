//! Assembly admission and the consuming transition from draft to validated merge.

mod bullet_edit;
mod media;
mod obligation;
mod result;

pub use bullet_edit::{BulletEditError, FindingTurn, TerminalEdit};
pub use media::{MediaObligation, MediaSettleError, MediaSettlement, MediaSettlementOutcome};
pub use obligation::{ObligationPlacement, TimingObligation, UndischargedObligation};
pub use result::{Merged, Reported};

use media::DraftMedia;
use talkbank_model::model::{NonEmptyVec, Utterance};
use talkbank_model::validation::{
    DeferredTimingChatRef, FindingKey, SpeakerTimingFinding, ValidationFailure,
};
use talkbank_model::{ChatFile, UtteranceIdx};

use super::{
    Assembled, BulletEdit, BulletEditReason, CallerEditReason, DonorFate, DraftOrderReview,
    MergeError, MergeOrigin, NoCallerReason, OutputIdx, OutputUtterance, ReferenceFate,
};

/// The per-output and per-input records of one merge, shared unchanged by
/// the draft and the validated result, so validation moves them whole.
#[derive(Debug, Clone)]
struct Receipt<R> {
    /// One record per output utterance, in output order.
    utterances: Vec<OutputUtterance<R>>,
    reference_fates: Vec<ReferenceFate>,
    donor_fates: Vec<DonorFate>,
    /// Section placements made by the flagged draft order.
    draft_order_reviews: Vec<DraftOrderReview>,
    /// Each input speaker timing finding admitted as an obligation, placed
    /// in the output (see [`TimingObligation`]).
    timing_obligations: Vec<TimingObligation>,
}

impl<R> Receipt<R> {
    fn origins(&self) -> impl Iterator<Item = MergeOrigin> + '_ {
        self.utterances.iter().map(OutputUtterance::origin)
    }

    fn bullet_edits(&self) -> impl Iterator<Item = (OutputIdx, &BulletEdit<R>)> {
        self.utterances
            .iter()
            .enumerate()
            .filter_map(|(output, utterance)| {
                Some((
                    OutputIdx::new(UtteranceIdx::new(output)),
                    utterance.bullet_edit()?,
                ))
            })
    }

    /// The first finding in file order from the validation refusal
    /// that an edit claimed to repair, as [`MergeError::UnrepairedTimingFinding`]
    /// naming that edit; `None` when no claimed repair still holds.
    ///
    /// A claim and a held finding match by [`FindingKey`]: the same rule
    /// between the same two turns, whatever the turns' timings or the overlap
    /// now are. The diagnostic order can group different turns by rule.
    fn unrepaired(&self, failure: &ValidationFailure) -> Option<MergeError> {
        let mut findings = failure.speaker_timing_findings().peekable();
        findings.peek()?;
        let claims: std::collections::HashMap<FindingKey, OutputIdx> = self
            .bullet_edits()
            .flat_map(|(output, edit)| {
                edit.reasons()
                    .iter()
                    .filter_map(move |reason| match reason {
                        BulletEditReason::Repairs(finding) => Some((finding.key(), output)),
                        BulletEditReason::Caller(_) => None,
                    })
            })
            .collect();
        if claims.is_empty() {
            return None;
        }
        let (output, finding) = findings
            .filter_map(|finding| Some((*claims.get(&finding.key())?, finding)))
            .min_by(|(_, left), (_, right)| left.cmp_file_order(right))?;
        Some(MergeError::UnrepairedTimingFinding {
            output,
            finding: Box::new(finding.clone()),
        })
    }
}

/// A merged transcript assembled in output order, before model validation.
///
/// # Typestate
///
/// Assembly produces a `MergeDraft`, and [`MergeDraft::validate`] is the only
/// route to a [`Merged`], so every reportable merge result has passed full
/// model validation. A draft admits edits to two things only. The first is
/// the `@Media` linkage status, which [`MergeDraft::settle_media`] settles
/// from the draft's own timing evidence (see [`MediaSettlement`]). The
/// second is an output utterance's end-of-line bullet, by two routes:
///
/// - [`MergeDraft::repair_terminal_bullet`] repairs a speaker timing finding
///   of the draft. It takes the finding and which of its two turns to edit,
///   so the edited output is derived from the finding and cannot be one the
///   finding does not name.
/// - [`MergeDraft::set_terminal_bullet`] and
///   [`MergeDraft::withdraw_terminal_bullet`] edit for the caller's own reason
///   (see [`CallerEditReason`]).
///
/// It offers no way to add, remove or reorder utterances or headers, so the
/// one-receipt-per-output-utterance invariant documented on [`Merged`] holds
/// for an edited draft by construction.
///
/// # Obligations
///
/// An input admitted with deferred timing
/// ([`talkbank_model::ChatFile::validate_construction_deferring_timing`])
/// brings its obligations into the draft: an untimed `@Media`, linked or
/// `unlinked` with its linkage pending
/// ([`MergeDraft::pending_media_obligations`], discharged by
/// [`MergeDraft::settle_media`]) and its speaker timing findings placed at
/// output positions ([`MergeDraft::timing_obligations`], discharged once the
/// draft no longer holds them, which is what
/// [`MergeDraft::repair_terminal_bullet`] does). [`MergeDraft::validate`]
/// refuses while one is undischarged, then holds the output to complete
/// validation like any other merge. See the `obligation` module.
///
/// This lets a caller repair timing that would fail validation, such as a start
/// that runs backwards once two sources are interleaved, or withdraw timing
/// that cannot be repaired, before validating.
/// Every edit is recorded in the edited utterance's receipt
/// ([`OutputUtterance::bullet_edit`]) and
/// carried into [`Merged`], so a validated merge always says which timings are
/// not the ones it assembled, and why.
#[derive(Debug, Clone)]
pub struct MergeDraft<R = NoCallerReason> {
    file: ChatFile,
    receipt: Receipt<R>,
    media: DraftMedia,
}

impl<R> MergeDraft<R> {
    /// The receipt of every output utterance, in output order, with the
    /// edits made so far. Index `n` describes output utterance `n`.
    #[must_use]
    pub fn utterances(&self) -> &[OutputUtterance<R>] {
        &self.receipt.utterances
    }

    /// Section placements the flagged draft order made, available even when
    /// the draft cannot validate. These records are not inserted into the
    /// transcript as comments.
    pub fn draft_order_reviews(&self) -> &[DraftOrderReview] {
        &self.receipt.draft_order_reviews
    }

    /// Each output utterance with where it came from, in output order.
    pub fn utterances_with_origin(&self) -> impl Iterator<Item = (&Utterance, MergeOrigin)> {
        self.file.utterances().zip(self.receipt.origins())
    }

    /// Where each output utterance came from, in output order.
    pub fn origins(&self) -> impl Iterator<Item = MergeOrigin> + '_ {
        self.receipt.origins()
    }

    /// The assembled transcript, not yet validated, borrowed.
    #[must_use]
    pub fn file(&self) -> &ChatFile {
        &self.file
    }

    /// The bullet edits made so far, with their output positions, in output
    /// order.
    pub fn bullet_edits(&self) -> impl Iterator<Item = (OutputIdx, &BulletEdit<R>)> {
        self.receipt.bullet_edits()
    }

    /// The inputs' speaker timing findings admitted as obligations, with
    /// their output positions. A placed one is discharged once the draft no
    /// longer holds its finding; repair it with
    /// [`MergeDraft::repair_terminal_bullet`], citing the draft's own finding
    /// (`file().speaker_timing_findings()`) at those positions.
    #[must_use]
    pub fn timing_obligations(&self) -> &[TimingObligation] {
        &self.receipt.timing_obligations
    }

    /// The inputs' media obligations [`MergeDraft::settle_media`] has not
    /// discharged yet.
    #[must_use]
    pub fn pending_media_obligations(&self) -> &[MediaObligation] {
        self.media.pending()
    }

    /// The latest successful settlement of the draft's `@Media`. Settle
    /// again after a timing edit to refresh its evidence.
    #[must_use]
    pub const fn media_settlement(&self) -> Option<&MediaSettlement> {
        self.media.settlement()
    }

    /// The draft of an assembly, with the obligations `reference` and
    /// `donor` were admitted with placed in its output.
    pub(super) fn admit(
        assembled: Assembled<R>,
        reference: DeferredTimingChatRef<'_>,
        donor: DeferredTimingChatRef<'_>,
    ) -> Self {
        let Assembled {
            file,
            utterances,
            reference_fates,
            donor_fates,
            draft_order_reviews,
        } = assembled;
        let obligations = obligation::AdmittedObligations::admit(
            reference.deferred_timing(),
            donor.deferred_timing(),
            &utterances,
        );
        Self {
            file,
            receipt: Receipt {
                utterances,
                reference_fates,
                donor_fates,
                draft_order_reviews,
                timing_obligations: obligations.timing,
            },
            media: DraftMedia::new(obligations.media),
        }
    }
}

impl<R: CallerEditReason> MergeDraft<R> {
    /// Validate the draft with the full model policy, producing the reportable
    /// merge result.
    ///
    /// A draft with an undischarged input obligation (a media declaration not
    /// settled, an input timing finding the draft still holds) is refused
    /// first, with [`MergeError::UndischargedObligations`] naming each one.
    /// Otherwise the draft is held to complete validation, the same as a
    /// merge of valid inputs, so E544, E552, E701, E704 and E362 apply to the
    /// output whatever the inputs deferred.
    ///
    /// When validation refuses and a [`BulletEditReason::Repairs`] claim still
    /// holds (a finding with the same key), the refusal is
    /// [`MergeError::UnrepairedTimingFinding`], naming the edit: every speaker
    /// timing rule is an invalidity, so this names which repair failed rather
    /// than refusing anything validation accepts. A draft that validates is
    /// not walked for claims.
    pub fn validate(self) -> Result<Merged<R>, MergeError> {
        let Self {
            file,
            receipt,
            media,
        } = self;
        let settlement = match media.admit() {
            Ok(settlement) => settlement,
            Err(pending) => {
                let mut obligations = pending.map(UndischargedObligation::Media);
                for held in obligation::undischarged_timing(&receipt.timing_obligations, || {
                    file.speaker_timing_findings().map(|finding| finding.key())
                }) {
                    obligations.push(held);
                }
                return Err(MergeError::UndischargedObligations { obligations });
            }
        };
        match file.validate_construction(
            talkbank_model::RuleSelection::new(),
            &talkbank_model::NullErrorSink,
            talkbank_model::model::TranscriptName::Anonymous,
        ) {
            Ok(file) => Ok(Merged::admit(file, receipt, settlement)),
            Err(failure) => {
                let mut remaining =
                    obligation::undischarged_timing(&receipt.timing_obligations, || {
                        failure
                            .speaker_timing_findings()
                            .map(SpeakerTimingFinding::key)
                    });
                if let Some(first) = remaining.next() {
                    let obligations = NonEmptyVec::new(first, remaining);
                    return Err(MergeError::UndischargedObligations { obligations });
                }
                Err(receipt
                    .unrepaired(&failure)
                    .unwrap_or_else(|| MergeError::InvalidOutput(Box::new(failure))))
            }
        }
    }
}
