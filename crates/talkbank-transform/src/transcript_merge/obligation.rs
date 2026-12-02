//! Timing requirements a merge input was admitted with as obligations,
//! carried into the draft and discharged there.
//!
//! A merge input read through
//! [`DeferredTimingDocument`](talkbank_model::validation::DeferredTimingDocument)
//! may defer two kinds of requirement that the merged output, not the input,
//! has to meet ([`talkbank_model::ChatFile::validate_construction_deferring_timing`]):
//!
//! - a `@Media` declaration with no timing evidence becomes a
//!   [`MediaObligation`], discharged by [`MergeDraft::settle_media`] from the
//!   draft's own timing evidence. Its kind is the input's
//!   [`DeferredMedia`]: a linked declaration (E544's condition) needs the
//!   draft to be timed; an `unlinked` one (valid on its own) has its linkage
//!   pending, since timing the other input brings would make it E552, so a
//!   timed draft links it and an untimed draft keeps it unlinked;
//! - a speaker timing finding (E362 document order, E701, E704) becomes a
//!   [`TimingObligation`], placed at its two turns' output positions and
//!   discharged once the draft no longer holds that finding, which is what a
//!   repair edit ([`MergeDraft::repair_terminal_bullet`]) achieves.
//!
//! [`MergeDraft::validate`] refuses a draft with an undischarged obligation
//! ([`super::MergeError::UndischargedObligations`]) and still runs complete
//! validation, so the output is held to E544, E552, E701, E704 and E362
//! exactly as an output merged from valid inputs is.
//!
//! ```mermaid
//! flowchart LR
//!     I[input: ChatFile::validate_construction_deferring_timing] --> A[MergeDraft: obligations placed at output positions]
//!     A -->|repair_terminal_bullet| T[timing finding no longer held]
//!     A -->|settle_media| M[MediaSettlement receipt]
//!     T --> V[validate: no undischarged obligation, then complete validation]
//!     M --> V
//!     V --> R[Merged: settlement and obligations in the receipt]
//! ```

use std::collections::{HashMap, HashSet};

use talkbank_model::model::{NonEmptyVec, TranscriptTimingEvidence, WrittenTiming};
use talkbank_model::validation::{
    DeferredMedia, DeferredTiming, SpeakerTimingFinding, TimingRuleKind,
};

use crate::media_timing::{
    MediaLinkError, MediaLinkage, link_sole_declaration, sole_declaration_linkage,
};

use super::{
    ChatFile, DonorIdx, FindingTurn, MergeDraft, MergeInput, MergeOrigin, OutputIdx,
    OutputUtterance, ReferenceIdx, UtteranceIdx,
};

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

/// One merge input's speaker timing finding, admitted as an obligation
/// instead of refusing the input, with where its turns are in the draft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimingObligation {
    input: MergeInput,
    finding: SpeakerTimingFinding,
    placement: ObligationPlacement,
}

impl TimingObligation {
    /// The input whose finding this is.
    #[must_use]
    pub const fn input(&self) -> MergeInput {
        self.input
    }

    /// The finding as the input held it: its turns are positions among
    /// that input's utterances ([`ReferenceIdx`] or [`DonorIdx`] ordinals).
    #[must_use]
    pub const fn finding(&self) -> &SpeakerTimingFinding {
        &self.finding
    }

    /// Where its turns are in the draft.
    #[must_use]
    pub const fn placement(&self) -> ObligationPlacement {
        self.placement
    }

    /// The draft finding identity this obligation is discharged by the
    /// absence of: the same rule between the two turns' output positions.
    fn draft_key(&self) -> Option<DraftKey> {
        match self.placement {
            ObligationPlacement::Draft { previous, current } => Some(DraftKey {
                kind: self.finding.rule().kind(),
                previous,
                current,
            }),
            ObligationPlacement::LeftOut(_) => None,
        }
    }
}

/// Where the two turns of an input's timing finding are in the draft.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObligationPlacement {
    /// Both turns are output utterances, at these positions. The obligation
    /// holds while the draft has a finding of the same rule between them
    /// (the same [`talkbank_model::validation::FindingKey`] in output
    /// positions), the finding a consumer reads from
    /// `draft.file().speaker_timing_findings()` and repairs.
    ///
    /// A same-speaker finding (E701, E704) keeps its turns in the draft: a
    /// speaker's turns all come from one input, in source order. A document
    /// order finding (E362) compares consecutive terminal turns of the input,
    /// and the other input's turns may come between them in the draft, where
    /// any inversion that remains is a finding between other turns:
    /// complete validation reports it.
    Draft {
        /// Output position of the finding's earlier turn.
        previous: OutputIdx,
        /// Output position of the turn that violates the rule.
        current: OutputIdx,
    },
    /// This turn is not in the output (a File 1 speaker not retained, a
    /// donor speaker excluded by retain), so the finding cannot hold in the
    /// draft: assembly discharged it. Complete validation of the output
    /// still judges whatever the output does hold.
    LeftOut(FindingTurn),
}

/// A finding identity in the draft's output positions: what
/// [`talkbank_model::validation::FindingKey`] is in a draft, and what an
/// obligation's placement can also be compared as, which a `FindingKey`
/// cannot be built from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct DraftKey {
    kind: TimingRuleKind,
    previous: OutputIdx,
    current: OutputIdx,
}

impl DraftKey {
    /// The identity of `finding`, a finding of the draft.
    fn of(finding: &SpeakerTimingFinding) -> Self {
        let key = finding.key();
        Self {
            kind: key.kind(),
            previous: OutputIdx(key.previous()),
            current: OutputIdx(key.current()),
        }
    }
}

/// An obligation a draft still has when it is validated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UndischargedObligation {
    /// The input's untimed `@Media` declaration (linked, or `unlinked` with
    /// its linkage pending) was never settled: [`MergeDraft::settle_media`]
    /// was not called, or refused.
    Media(MediaObligation),
    /// The draft still holds the input's finding at its output positions.
    SpeakerTiming(TimingObligation),
}

impl std::fmt::Display for UndischargedObligation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Media(obligation) => write!(
                f,
                "the {:?} input's {} is not settled",
                obligation.input,
                match obligation.declaration {
                    DeferredMedia::UntimedLinked(_) => "untimed linked @Media declaration",
                    DeferredMedia::LinkagePending(_) =>
                        "unlinked @Media declaration, whose linkage is pending,",
                }
            ),
            Self::SpeakerTiming(obligation) => write!(
                f,
                "the {:?} input's {} finding still holds in the draft at {:?}",
                obligation.input,
                obligation.finding.rule().kind().stored_name(),
                obligation.placement
            ),
        }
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

/// The obligations of both inputs, as assembly found them: media pending in
/// the draft, timing placed at output positions.
pub(super) struct AdmittedObligations {
    pub(super) media: Vec<MediaObligation>,
    pub(super) timing: Vec<TimingObligation>,
}

impl AdmittedObligations {
    /// Translate each input's deferred timing into the draft, whose output
    /// utterances are `utterances`, in output order.
    pub(super) fn admit<R>(
        reference: &DeferredTiming,
        donor: &DeferredTiming,
        utterances: &[OutputUtterance<R>],
    ) -> Self {
        let inputs = [
            (MergeInput::Reference, reference),
            (MergeInput::Donor, donor),
        ];
        let media = inputs
            .iter()
            .filter_map(|(input, deferred)| {
                Some(MediaObligation {
                    input: *input,
                    declaration: deferred.media()?.clone(),
                })
            })
            .collect();
        // The output position of every input utterance, built only when there
        // is a finding to place.
        if inputs
            .iter()
            .all(|(_, deferred)| deferred.speaker_timing().is_empty())
        {
            return Self {
                media,
                timing: Vec::new(),
            };
        }
        let outputs: HashMap<MergeOrigin, OutputIdx> = utterances
            .iter()
            .enumerate()
            .map(|(output, utterance)| (utterance.origin(), OutputIdx(UtteranceIdx::new(output))))
            .collect();
        let timing = inputs
            .iter()
            .flat_map(|(input, deferred)| {
                deferred
                    .speaker_timing()
                    .iter()
                    .map(move |finding| (*input, finding))
            })
            .map(|(input, finding)| TimingObligation {
                input,
                finding: finding.clone(),
                placement: place(input, finding, &outputs),
            })
            .collect();
        Self { media, timing }
    }
}

/// Where `finding`, a finding of `input`, lands among the output utterances.
fn place(
    input: MergeInput,
    finding: &SpeakerTimingFinding,
    outputs: &HashMap<MergeOrigin, OutputIdx>,
) -> ObligationPlacement {
    let output = |index: UtteranceIdx| {
        let origin = match input {
            MergeInput::Reference => MergeOrigin::Retained(ReferenceIdx(index)),
            MergeInput::Donor => MergeOrigin::Inserted(DonorIdx(index)),
        };
        outputs.get(&origin).copied()
    };
    match (
        output(finding.previous().idx()),
        output(finding.current().idx()),
    ) {
        (Some(previous), Some(current)) => ObligationPlacement::Draft { previous, current },
        (None, _) => ObligationPlacement::LeftOut(FindingTurn::Previous),
        (Some(_), None) => ObligationPlacement::LeftOut(FindingTurn::Current),
    }
}

/// The speaker timing findings a draft holds, by identity: one walk of the
/// draft, read by both refusals that name a held finding (an undischarged
/// obligation, an unrepaired claim).
pub(super) struct HeldFindings(HashSet<DraftKey>);

impl HeldFindings {
    /// Walk `file`, a draft.
    pub(super) fn of(file: &ChatFile) -> Self {
        Self(
            file.speaker_timing_findings()
                .map(|finding| DraftKey::of(&finding))
                .collect(),
        )
    }

    /// Whether the draft holds a finding with this identity.
    fn holds(&self, key: &DraftKey) -> bool {
        self.0.contains(key)
    }
}

/// Every obligation a draft has not discharged: each pending media
/// obligation, then each placed timing obligation whose finding the draft
/// still holds.
pub(super) fn undischarged(
    pending_media: &[MediaObligation],
    timing: &[TimingObligation],
    held: &HeldFindings,
) -> Option<NonEmptyVec<UndischargedObligation>> {
    let mut remaining = pending_media
        .iter()
        .cloned()
        .map(UndischargedObligation::Media)
        .chain(
            timing
                .iter()
                .filter(|obligation| obligation.draft_key().is_some_and(|key| held.holds(&key)))
                .cloned()
                .map(UndischargedObligation::SpeakerTiming),
        );
    let first = remaining.next()?;
    Some(NonEmptyVec::new(first, remaining))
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
    /// [`MediaSettlement`] in the receipt. Settle after the bullet edits:
    /// the evidence is read when this is called. Settling again re-reads the
    /// evidence and keeps the first `before`.
    ///
    /// # Errors
    /// [`MediaSettleError::UntimedLinkedInput`] when the draft has no timing
    /// evidence and an input's untimed linked declaration is pending;
    /// [`MediaSettleError::UntimedLinkedDraft`] when it has none and the
    /// draft's declaration is linked; [`MediaSettleError::Declaration`] when its
    /// declaration is not one usable `@Media`. The draft and its obligations
    /// are then unchanged.
    pub fn settle_media(&mut self) -> Result<&MediaSettlement, MediaSettleError> {
        let first_before = self
            .receipt
            .media_settlement
            .as_ref()
            .map(MediaSettlement::before);
        let evidence = match self.file.timing_evidence() {
            TranscriptTimingEvidence::Recorded(recorded) => Some(recorded.bullet().timing),
            TranscriptTimingEvidence::Absent => None,
        };
        let outcome = match evidence {
            Some(evidence) => {
                let before =
                    link_sole_declaration(&mut self.file).map_err(MediaSettleError::Declaration)?;
                MediaSettlementOutcome::Linked {
                    before: first_before.unwrap_or(before),
                    evidence,
                }
            }
            None => {
                // An untimed draft settles a pending linkage (it stays
                // unlinked) but not an input's untimed linked declaration,
                // which only timing in the draft discharges.
                let untimed_linked =
                    self.pending_media
                        .iter()
                        .find_map(|obligation| match obligation.declaration {
                            DeferredMedia::UntimedLinked(_) => Some(obligation.input),
                            DeferredMedia::LinkagePending(_) => None,
                        });
                if let Some(input) = untimed_linked {
                    return Err(MediaSettleError::UntimedLinkedInput { input });
                }
                match sole_declaration_linkage(&self.file).map_err(MediaSettleError::Declaration)? {
                    MediaLinkage::Unlinked => MediaSettlementOutcome::StaysUnlinked,
                    MediaLinkage::Linked => return Err(MediaSettleError::UntimedLinkedDraft),
                }
            }
        };
        let discharged = std::mem::take(&mut self.pending_media);
        let settlement = match self.receipt.media_settlement.take() {
            // The first settlement took every pending obligation and nothing
            // adds one, so a later one discharges none: the record keeps the
            // first obligations, and the outcome keeps the first linkage.
            Some(earlier) => MediaSettlement { outcome, ..earlier },
            None => MediaSettlement {
                outcome,
                discharged,
            },
        };
        Ok(self.receipt.media_settlement.insert(settlement))
    }
}
