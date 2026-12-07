//! Timing requirements a merge input was admitted with as obligations,
//! carried into the draft and discharged there.
//!
//! A merge input read through
//! [`DeferredTimingDocument`](talkbank_model::validation::DeferredTimingDocument)
//! may defer two kinds of requirement that the merged output, not the input,
//! has to meet ([`talkbank_model::ChatFile::validate_construction_deferring_timing`]):
//!
//! - a `@Media` declaration with no timing evidence becomes a
//!   [`MediaObligation`], discharged by [`super::MergeDraft::settle_media`] from the
//!   draft's own timing evidence. Its kind is the input's
//!   [`DeferredMedia`]: a linked declaration (E544's condition) needs the
//!   draft to be timed; an `unlinked` one (valid on its own) has its linkage
//!   pending, since timing the other input brings would make it E552, so a
//!   timed draft links it and an untimed draft keeps it unlinked;
//! - a speaker timing finding (E362 document order, E701, E704) becomes a
//!   [`TimingObligation`], placed at its two turns' output positions and
//!   discharged once the draft no longer holds that finding, which is what a
//!   repair edit ([`super::MergeDraft::repair_terminal_bullet`]) achieves.
//!
//! [`super::MergeDraft::validate`] refuses a draft with an undischarged obligation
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

use talkbank_model::validation::{
    DeferredMedia, DeferredTiming, FindingKey, SpeakerTimingFinding, TimingRuleKind,
};

use super::{FindingTurn, MediaObligation};
use crate::transcript_merge::{
    DonorIdx, MergeInput, MergeOrigin, OutputIdx, OutputUtterance, ReferenceIdx, UtteranceIdx,
};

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
    /// Express a finding's key in the draft's output coordinate space.
    fn of(key: FindingKey) -> Self {
        Self {
            kind: key.kind(),
            previous: OutputIdx::new(key.previous()),
            current: OutputIdx::new(key.current()),
        }
    }
}

/// An obligation a draft still has when it is validated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UndischargedObligation {
    /// The input's untimed `@Media` declaration (linked, or `unlinked` with
    /// its linkage pending) was never settled: [`super::MergeDraft::settle_media`]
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
                obligation.input(),
                match obligation.declaration() {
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
                Some(MediaObligation::new(*input, deferred.media()?.clone()))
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
            .map(|(output, utterance)| {
                (
                    utterance.origin(),
                    OutputIdx::new(UtteranceIdx::new(output)),
                )
            })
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
            MergeInput::Reference => MergeOrigin::Retained(ReferenceIdx::new(index)),
            MergeInput::Donor => MergeOrigin::Inserted(DonorIdx::new(index)),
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

/// Each placed timing obligation whose finding the draft still holds. Only
/// index the findings if at least one placement needs to be looked up.
pub(super) fn undischarged_timing<Findings: Iterator<Item = FindingKey>>(
    timing: &[TimingObligation],
    observe: impl FnOnce() -> Findings,
) -> impl Iterator<Item = UndischargedObligation> + '_ {
    let mut placed = timing
        .iter()
        .filter_map(|obligation| Some((obligation.draft_key()?, obligation)))
        .peekable();
    let held: HashSet<_> = placed
        .peek()
        .map(|_| observe().map(DraftKey::of).collect())
        .unwrap_or_default();
    placed
        .filter(move |(key, _)| held.contains(key))
        .map(|(_, obligation)| UndischargedObligation::SpeakerTiming(obligation.clone()))
}
