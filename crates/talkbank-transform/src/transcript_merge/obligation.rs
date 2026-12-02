//! Timing requirements a merge input was admitted with as obligations,
//! carried into the draft and discharged there.
//!
//! A merge input read through
//! [`DeferredTimingDocument`](talkbank_model::validation::DeferredTimingDocument)
//! may defer two kinds of requirement that the merged output, not the input,
//! has to meet ([`talkbank_model::ChatFile::validate_construction_deferring_timing`]):
//!
//! - an untimed linked `@Media` declaration (E544's condition), when the
//!   other input brings the timing, becomes a [`MediaObligation`], discharged
//!   by [`MergeDraft::settle_media`];
//! - a speaker timing finding (E362 document order, E701, E704) becomes a
//!   [`TimingObligation`], placed at its two turns' output positions and
//!   discharged once the draft no longer holds that finding, which is what a
//!   repair edit ([`MergeDraft::repair_terminal_bullet`]) achieves.
//!
//! [`MergeDraft::validate`] refuses a draft with an undischarged obligation
//! ([`super::MergeError::UndischargedObligations`]) and still runs complete
//! validation, so the output is held to E544, E701, E704 and E362 exactly as
//! an output merged from valid inputs is.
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

use talkbank_model::model::{MediaTiming, NonEmptyVec, TranscriptTimingEvidence};
use talkbank_model::validation::{
    DeferredTiming, MediaTimingObligation, SpeakerTimingFinding, TimingRuleKind,
};

use crate::media_timing::{MediaLinkError, MediaLinkage, link_sole_declaration};

use super::{
    ChatFile, DonorIdx, FindingTurn, MergeDraft, MergeInput, MergeOrigin, OutputIdx,
    OutputUtterance, ReferenceIdx, UtteranceIdx,
};

/// One merge input's linked-media declaration that had no timing evidence
/// (E544's condition), admitted as an obligation instead of refusing the
/// input. Discharged by [`MergeDraft::settle_media`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaObligation {
    input: MergeInput,
    declaration: MediaTimingObligation,
}

impl MediaObligation {
    /// The input whose declaration this is.
    #[must_use]
    pub const fn input(&self) -> MergeInput {
        self.input
    }

    /// The declaration, located in that input.
    #[must_use]
    pub const fn declaration(&self) -> &MediaTimingObligation {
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
    /// The input's untimed linked-media declaration was never settled:
    /// [`MergeDraft::settle_media`] was not called, or found no `@Media`
    /// declaration in the draft.
    Media(MediaObligation),
    /// The draft still holds the input's finding at its output positions.
    SpeakerTiming(TimingObligation),
}

impl std::fmt::Display for UndischargedObligation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Media(obligation) => write!(
                f,
                "the {:?} input's untimed linked @Media declaration is not settled",
                obligation.input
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

/// The receipt of [`MergeDraft::settle_media`]: the draft's `@Media` linkage
/// before, and the timing evidence that decided it. After a settlement the
/// declaration is linked ([`MediaSettlement::after`]): settling succeeds only
/// by linking it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaSettlement {
    before: MediaLinkage,
    evidence: MediaTiming,
    discharged: Vec<MediaObligation>,
}

impl MediaSettlement {
    /// The linkage the draft's `@Media` stated when first settled.
    #[must_use]
    pub const fn before(&self) -> MediaLinkage {
        self.before
    }

    /// The linkage it states now: linked, since a settlement links it.
    #[must_use]
    pub const fn after(&self) -> MediaLinkage {
        MediaLinkage::Linked
    }

    /// The draft's first timing bullet (main tier, else `%wor`), the evidence
    /// E544 reads, as observed by the latest settlement.
    #[must_use]
    pub const fn evidence(&self) -> MediaTiming {
        self.evidence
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
    /// The draft has no timing evidence, so nothing links the declaration:
    /// the inputs' untimed linked `@Media` stays an obligation.
    #[error("the merged draft has no timing evidence to settle @Media with")]
    Untimed,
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
    /// evidence, the evidence E544 reads: a timed draft's one usable
    /// declaration is linked, by the rule
    /// [`crate::media_timing::reconcile_media_timing`] applies (an `unlinked`
    /// status is removed; `missing`, `notrans`, no declaration or more than
    /// one is refused).
    ///
    /// Discharges every pending [`MediaObligation`] and records a
    /// [`MediaSettlement`] (linkage before, and the evidence) in the receipt.
    /// Settle after the bullet edits: the evidence is read when this is
    /// called. Settling again re-reads the evidence and keeps the first
    /// `before`.
    ///
    /// # Errors
    /// [`MediaSettleError::Untimed`] when the draft has no timing evidence,
    /// [`MediaSettleError::Declaration`] when its declaration cannot be
    /// linked. The draft and its obligations are then unchanged.
    pub fn settle_media(&mut self) -> Result<&MediaSettlement, MediaSettleError> {
        let evidence = match self.file.timing_evidence() {
            TranscriptTimingEvidence::Recorded(recorded) => recorded.bullet().timing,
            TranscriptTimingEvidence::Absent => return Err(MediaSettleError::Untimed),
        };
        let before =
            link_sole_declaration(&mut self.file).map_err(MediaSettleError::Declaration)?;
        let discharged = std::mem::take(&mut self.pending_media);
        let settlement = match self.receipt.media_settlement.take() {
            // The first settlement took every pending obligation and nothing
            // adds one, so a later one discharges none: the record keeps the
            // first linkage and obligations.
            Some(earlier) => MediaSettlement {
                evidence,
                ..earlier
            },
            None => MediaSettlement {
                before,
                evidence,
                discharged,
            },
        };
        Ok(self.receipt.media_settlement.insert(settlement))
    }
}
