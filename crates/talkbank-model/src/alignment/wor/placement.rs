//! Place each recorded timing slot against the required words and optional
//! untranscribed stretches of the producing main tier.

use std::iter::Peekable;

use super::projection::{ProjectedWorStretch, ProjectedWorWord};
use super::{
    CountMatchedWorSlot, CountMatchedWorStretch, MainWorSlotCount, MainWorStretchCount,
    WorSlotMembershipPolicy, WorTierSlotCount, WorTimingDrift, WorUntranscribedPlacement,
};
use crate::model::dependent_tier::wor::WorRecordedSlot;

enum StretchRun {
    NoSuppliedSlot,
    Supplied,
}

enum PlacementFailure {
    Count,
    Untranscribed(WorUntranscribedPlacement),
}

enum PlacementState {
    Matching(StretchRun),
    Refused(PlacementFailure),
}

/// One placed pair. A word pair and a stretch pair are different types, so
/// neither collector can file one as the other.
pub(super) enum PlacedWorSlot<'source> {
    Word(CountMatchedWorSlot<'source>),
    Stretch(CountMatchedWorStretch<'source>),
}

pub(super) struct PlacementCounts {
    pub(super) words: MainWorSlotCount,
    pub(super) stretches: MainWorStretchCount,
}

/// Both the allocation-free report and the pair collector consume this same
/// placement. A run of optional slots can bind all or none of its entries.
/// A nonempty proper subset lacks a unique assignment.
pub(super) struct WorPlacement<'source, Slots: Iterator<Item = WorRecordedSlot<'source>>> {
    recorded: Peekable<Slots>,
    paired_words: usize,
    paired_stretches: usize,
    main_stretches: MainWorStretchCount,
    state: PlacementState,
}

impl<'source, Slots: Iterator<Item = WorRecordedSlot<'source>>> WorPlacement<'source, Slots> {
    pub(super) fn new(recorded: Slots) -> Self {
        Self {
            recorded: recorded.peekable(),
            paired_words: 0,
            paired_stretches: 0,
            main_stretches: MainWorStretchCount(0),
            state: PlacementState::Matching(StretchRun::NoSuppliedSlot),
        }
    }

    /// A required word takes the next recorded word, or placement is refused.
    pub(super) fn observe_word(
        &mut self,
        main: ProjectedWorWord<'source>,
        mut pair: impl FnMut(PlacedWorSlot<'source>),
    ) {
        let PlacementState::Matching(run) = &mut self.state else {
            return;
        };
        *run = StretchRun::NoSuppliedSlot;
        match self.recorded.peek().copied() {
            Some(WorRecordedSlot::Word(recorded)) => {
                self.recorded.next();
                self.paired_words += 1;
                pair(PlacedWorSlot::Word(CountMatchedWorSlot { main, recorded }));
            }
            Some(WorRecordedSlot::Untranscribed(..)) => {
                self.state = PlacementState::Refused(PlacementFailure::Untranscribed(
                    WorUntranscribedPlacement::Unmatched,
                ));
            }
            None => self.state = PlacementState::Refused(PlacementFailure::Count),
        }
    }

    /// An untranscribed stretch takes the next recorded marker of its kind
    /// if one is written here; an omitted slot is no failure.
    pub(super) fn observe_stretch(
        &mut self,
        main: ProjectedWorStretch<'source>,
        mut pair: impl FnMut(PlacedWorSlot<'source>),
    ) {
        let PlacementState::Matching(run) = &mut self.state else {
            return;
        };
        let index = self.main_stretches.observe_next();
        match self.recorded.peek().copied() {
            // A written marker binds only the main-tier marker of its own
            // kind: `yyy` written where the main tier has `xxx` has no
            // placement.
            Some(WorRecordedSlot::Untranscribed(kind, _)) if kind != main.kind() => {
                self.state = PlacementState::Refused(PlacementFailure::Untranscribed(
                    WorUntranscribedPlacement::Unmatched,
                ));
            }
            Some(WorRecordedSlot::Untranscribed(_, bullet)) => {
                self.recorded.next();
                *run = StretchRun::Supplied;
                self.paired_stretches += 1;
                pair(PlacedWorSlot::Stretch(CountMatchedWorStretch {
                    main,
                    index,
                    bullet,
                }));
            }
            Some(WorRecordedSlot::Word(_)) | None => {
                if matches!(run, StretchRun::Supplied) {
                    self.state = PlacementState::Refused(PlacementFailure::Untranscribed(
                        WorUntranscribedPlacement::Ambiguous,
                    ));
                }
            }
        }
    }

    /// Retain the distinct word and stretch populations after unique placement.
    pub(super) fn finish(
        mut self,
        policy: WorSlotMembershipPolicy,
        lexical_count: MainWorSlotCount,
    ) -> Result<PlacementCounts, WorTimingDrift> {
        let failure = match self.state {
            PlacementState::Refused(failure) => failure,
            PlacementState::Matching(_) => match self.recorded.peek() {
                None => {
                    return Ok(PlacementCounts {
                        words: MainWorSlotCount(self.paired_words),
                        stretches: self.main_stretches,
                    });
                }
                Some(WorRecordedSlot::Untranscribed(..)) => {
                    PlacementFailure::Untranscribed(WorUntranscribedPlacement::Unmatched)
                }
                Some(WorRecordedSlot::Word(_)) => PlacementFailure::Count,
            },
        };
        let (mut words, mut stretches) = (self.paired_words, self.paired_stretches);
        for slot in self.recorded {
            match slot {
                WorRecordedSlot::Word(_) => words += 1,
                WorRecordedSlot::Untranscribed(..) => stretches += 1,
            }
        }
        Err(WorTimingDrift {
            policy,
            main_count: lexical_count,
            wor_count: WorTierSlotCount(match failure {
                PlacementFailure::Count => words,
                // The refusal is about a written marker, so it counts them.
                PlacementFailure::Untranscribed(_) => words + stretches,
            }),
            unintelligible: match failure {
                PlacementFailure::Count => None,
                PlacementFailure::Untranscribed(reason) => Some(reason),
            },
        })
    }
}
