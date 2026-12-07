//! Complete positive `%wor` timing: the third transition after binding and
//! corroboration, for consumers that need every slot timed plus adjacency
//! geometry and a timing hull (utterance splitting). Validation does not
//! run it.

use super::{
    CompleteWorTimingSlots, CorroboratedWorTimingSlot, CorroboratedWorTimings, MainWorSlotCount,
    MainWorStretchCount, PlacedWorStretches, WorDurationMs, WorMainStretchDisposition,
    WorMediaOffsetMs, WorRecordedInterval, WorSlotIndex, WorSlotMembershipPolicy, WorSlotTiming,
    WorSourceContent, WorUntranscribedStretch,
};
use crate::model::{MediaTiming, NonEmptyVec, WorTier, Word};

/// Result of checking whether a count-matched `%wor` sequence can supply complete
/// positive word timing and a location hull.
///
/// This transition checks only facts represented in CHAT. It does not claim
/// that the boundaries are acoustically accurate.
#[derive(Debug, PartialEq)]
#[must_use = "timing sequence state must be handled before a `%wor` hull is used"]
pub enum WorTimingSequence<'main> {
    /// The binding was valid but contained no policy-selected word slots.
    Empty(EmptyWorTimingSequence),
    /// At least one slot was untimed or non-positive, so no complete timing
    /// sequence is exposed.
    Rejected(RejectedWorTimingSequence),
    /// Every slot was timed with a positive interval. Adjacency geometry is
    /// retained separately rather than treated as acoustic correctness.
    Complete(CompleteWorTimings<'main>),
}

/// Evidence that a corroborated `%wor` sequence contains no slots and has no hull.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EmptyWorTimingSequence {
    policy: WorSlotMembershipPolicy,
}

impl EmptyWorTimingSequence {
    /// Membership policy used by the empty binding.
    #[must_use]
    pub const fn membership_policy(&self) -> WorSlotMembershipPolicy {
        self.policy
    }

    /// Number of slots in the empty binding.
    #[must_use]
    pub const fn slot_count(&self) -> MainWorSlotCount {
        MainWorSlotCount(0)
    }
}

/// Evidence that a corroborated `%wor` sequence cannot supply a complete timing hull.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RejectedWorTimingSequence {
    policy: WorSlotMembershipPolicy,
    slot_count: MainWorSlotCount,
    issues: NonEmptyVec<WorTimingSequenceIssue>,
}

impl RejectedWorTimingSequence {
    /// Membership policy used by the rejected binding.
    #[must_use]
    pub const fn membership_policy(&self) -> WorSlotMembershipPolicy {
        self.policy
    }

    /// Number of main-tier slots examined.
    #[must_use]
    pub const fn slot_count(&self) -> MainWorSlotCount {
        self.slot_count
    }

    /// Exhaustive issues found while assessing the sequence.
    #[must_use]
    pub fn issues(&self) -> &[WorTimingSequenceIssue] {
        self.issues.as_slice()
    }

    /// Move the ordered, nonempty issues into a consumer's refusal.
    #[must_use]
    pub fn into_issues(self) -> NonEmptyVec<WorTimingSequenceIssue> {
        self.issues
    }
}

/// CHAT-representable reason a corroborated `%wor` sequence has no complete hull.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorTimingSequenceIssue {
    /// The positional slot existed but carried no bullet.
    Unaligned {
        /// Main-tier slot without timing.
        slot: WorSlotIndex,
    },
    /// A bullet did not have positive duration.
    NonPositiveInterval {
        /// Main-tier slot carrying the interval.
        slot: WorSlotIndex,
        /// Recorded start offset.
        start: WorMediaOffsetMs,
        /// Recorded end offset.
        end: WorMediaOffsetMs,
    },
}

/// Relationship between two adjacent complete positive word intervals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorAdjacentTimingRelation {
    /// The current interval begins after the preceding interval ends.
    Gap {
        /// Preceding main-tier slot.
        previous_slot: WorSlotIndex,
        /// Current main-tier slot.
        current_slot: WorSlotIndex,
        /// Distance between the preceding end and current start.
        duration: WorDurationMs,
    },
    /// The current interval begins exactly when the preceding interval ends.
    Touching {
        /// Preceding main-tier slot.
        previous_slot: WorSlotIndex,
        /// Current main-tier slot.
        current_slot: WorSlotIndex,
    },
    /// Starts are nondecreasing, but the intervals overlap.
    Overlap {
        /// Preceding main-tier slot.
        previous_slot: WorSlotIndex,
        /// Current main-tier slot.
        current_slot: WorSlotIndex,
        /// Amount by which the current start precedes the previous end.
        duration: WorDurationMs,
    },
    /// The current start itself moves backwards in media time.
    BackwardStart {
        /// Preceding main-tier slot.
        previous_slot: WorSlotIndex,
        /// Current main-tier slot.
        current_slot: WorSlotIndex,
        /// Amount by which the current start precedes the previous start.
        regression: WorDurationMs,
    },
}

/// Complete positive word timings in main-tier order.
///
/// Only this state exposes a timing hull. Gap, touch, overlap, and backwards
/// start geometry remain explicit. This proves coverage and positive duration,
/// not acoustic boundary quality or model confidence.
#[derive(Debug, PartialEq)]
pub struct CompleteWorTimings<'main> {
    policy: WorSlotMembershipPolicy,
    tier: &'main WorTier,
    slots: CompleteWorTimingSlots<'main>,
    stretches: PlacedWorStretches<WorUntranscribedStretch<'main>>,
    adjacencies: Vec<WorAdjacentTimingRelation>,
    hull: WorTimingHull,
}

impl<'main> CompleteWorTimings<'main> {
    /// The exact sidecar that supplied these intervals, including separators.
    #[must_use]
    pub const fn tier(&self) -> &'main WorTier {
        self.tier
    }

    /// Membership policy used by the complete binding.
    #[must_use]
    pub const fn membership_policy(&self) -> WorSlotMembershipPolicy {
        self.policy
    }

    /// Nonempty complete timed slots in main-tier order.
    #[must_use]
    pub const fn slots(&self) -> &CompleteWorTimingSlots<'main> {
        &self.slots
    }

    /// The untranscribed stretches whose slot the tier writes, with the
    /// time recorded for each. They are outside the word slots, the
    /// adjacencies and the hull, which describe words only.
    #[must_use]
    pub fn untranscribed_stretches(&self) -> &[WorUntranscribedStretch<'main>] {
        self.stretches.written()
    }

    /// Number of canonical main-tier stretch markers, including omissions.
    #[must_use]
    pub const fn main_stretch_count(&self) -> MainWorStretchCount {
        self.stretches.count()
    }

    /// Every main-tier stretch in order for this projection and membership
    /// policy. The stored positions distinguish an omitted marker from a
    /// written slot with or without a bullet.
    pub fn main_stretch_dispositions(
        &self,
    ) -> impl ExactSizeIterator<Item = WorMainStretchDisposition<'_, 'main>> + '_ {
        self.stretches.dispositions()
    }

    /// Geometry between every pair of adjacent slots.
    #[must_use]
    pub fn adjacencies(&self) -> &[WorAdjacentTimingRelation] {
        &self.adjacencies
    }

    /// Minimum recorded onset through maximum recorded offset.
    #[must_use]
    pub const fn hull(&self) -> WorTimingHull {
        self.hull
    }
}

/// One main-tier word whose `%wor` timing passed completeness assessment.
#[derive(Debug, PartialEq)]
pub struct CompleteWorTimingSlot<'main> {
    main_slot: super::projection::ProjectedWorWord<'main>,
    /// The slot's interval, admitted by assessment: positive by its type,
    /// so neither [`Self::duration`] nor a hull over slots re-checks it.
    interval: MediaTiming,
}

impl<'main> CompleteWorTimingSlot<'main> {
    /// Typed main-tier word that owns lexical identity.
    #[must_use]
    pub const fn main_word(&self) -> &'main Word {
        self.main_slot.word()
    }

    /// Producing root content retained through every timing-admission phase.
    #[must_use]
    pub const fn source_content(&self) -> WorSourceContent<'main> {
        self.main_slot.source_content()
    }

    /// Cleaned lexical text from the main-tier word.
    #[must_use]
    pub fn main_text(&self) -> &str {
        self.main_word().cleaned_text()
    }

    /// Positive `%wor` timing observation, as its offsets.
    #[must_use]
    pub const fn timing(&self) -> WorRecordedInterval {
        WorRecordedInterval::of_admitted(self.interval)
    }

    /// The slot's admitted interval: what a consumer folds into a hull
    /// ([`MediaTiming::hull`]) or writes as a bullet
    /// ([`crate::model::Bullet::from_timing`]).
    #[must_use]
    pub const fn interval(&self) -> MediaTiming {
        self.interval
    }

    /// Positive duration of this complete interval, read from the admitted
    /// interval rather than computed by subtraction.
    #[must_use]
    pub const fn duration(&self) -> WorDurationMs {
        WorDurationMs(self.interval.duration_ms().get())
    }
}

/// Derived min/max temporal hull of complete positive `%wor` timing.
///
/// Construction is private so callers cannot label arbitrary offsets as a
/// hull that passed sequence assessment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorTimingHull {
    start: WorMediaOffsetMs,
    end: WorMediaOffsetMs,
}

impl WorTimingHull {
    /// Minimum recorded start among all complete word intervals.
    #[must_use]
    pub const fn start(self) -> WorMediaOffsetMs {
        self.start
    }

    /// Maximum recorded end among all complete word intervals.
    #[must_use]
    pub const fn end(self) -> WorMediaOffsetMs {
        self.end
    }

    /// Positive duration covered by the hull.
    #[must_use]
    pub const fn duration(self) -> WorDurationMs {
        WorDurationMs(self.end.0 - self.start.0)
    }
}

/// Assess a lexically corroborated `%wor` sidecar for complete positive timing.
///
/// A complete result requires every word slot to carry a positive interval.
/// An unintelligible stretch is not a word slot: written or omitted, timed
/// or not, it neither completes nor rejects the sequence.
/// Adjacency geometry is retained as gap, touch, overlap, or backwards-start
/// evidence. Rejected states expose issues but no partial slot pairing or hull.
pub fn assess_wor_timing_sequence(
    corroborated: CorroboratedWorTimings<'_>,
) -> WorTimingSequence<'_> {
    let CorroboratedWorTimings {
        policy,
        tier,
        slots,
        stretches,
    } = corroborated;
    let slot_count = MainWorSlotCount(slots.len());
    let mut assessed = slots.into_iter().enumerate().map(|(raw_index, slot)| {
        let index = WorSlotIndex(raw_index);
        assess_wor_timing_slot(index, slot).map(|complete| (index, complete))
    });
    let Some(first) = assessed.next() else {
        return WorTimingSequence::Empty(EmptyWorTimingSequence { policy });
    };

    let completed = first.and_then(|(first_index, first)| {
        let mut previous = (first_index, first.timing());
        let following = assessed.len();
        let mut hull = WorTimingHull {
            start: first.timing().start,
            end: first.timing().end,
        };
        let mut slots = CompleteWorTimingSlots {
            first,
            following: Vec::with_capacity(following),
        };
        let mut adjacencies = Vec::with_capacity(following);

        for next in assessed.by_ref() {
            let (index, slot) = next?;
            let timing = slot.timing();
            adjacencies.push(wor_adjacency(previous.0, previous.1, index, timing));
            hull.start = hull.start.min(timing.start);
            hull.end = hull.end.max(timing.end);
            previous = (index, timing);
            slots.following.push(slot);
        }

        Ok(CompleteWorTimings {
            policy,
            tier,
            slots,
            stretches,
            adjacencies,
            hull,
        })
    });

    match completed {
        Ok(complete) => WorTimingSequence::Complete(complete),
        Err(first_issue) => {
            let issues = NonEmptyVec::new(first_issue, assessed.filter_map(Result::err));
            WorTimingSequence::Rejected(RejectedWorTimingSequence {
                policy,
                slot_count,
                issues,
            })
        }
    }
}

fn assess_wor_timing_slot(
    index: WorSlotIndex,
    slot: CorroboratedWorTimingSlot<'_>,
) -> Result<CompleteWorTimingSlot<'_>, WorTimingSequenceIssue> {
    let WorSlotTiming::Timed(interval) = slot.timing else {
        return Err(WorTimingSequenceIssue::Unaligned { slot: index });
    };

    // Admission is the positivity check: the slot keeps the admitted
    // interval, so nothing after it compares the offsets again.
    match interval.admit() {
        Ok(interval) => Ok(CompleteWorTimingSlot {
            main_slot: slot.main_slot,
            interval,
        }),
        Err(_) => Err(WorTimingSequenceIssue::NonPositiveInterval {
            slot: index,
            start: interval.start,
            end: interval.end,
        }),
    }
}

fn wor_adjacency(
    previous_slot: WorSlotIndex,
    previous: WorRecordedInterval,
    current_slot: WorSlotIndex,
    current: WorRecordedInterval,
) -> WorAdjacentTimingRelation {
    if current.start < previous.start {
        WorAdjacentTimingRelation::BackwardStart {
            previous_slot,
            current_slot,
            regression: WorDurationMs(previous.start.0 - current.start.0),
        }
    } else if current.start < previous.end {
        WorAdjacentTimingRelation::Overlap {
            previous_slot,
            current_slot,
            duration: WorDurationMs(previous.end.0 - current.start.0),
        }
    } else if current.start == previous.end {
        WorAdjacentTimingRelation::Touching {
            previous_slot,
            current_slot,
        }
    } else {
        WorAdjacentTimingRelation::Gap {
            previous_slot,
            current_slot,
            duration: WorDurationMs(current.start.0 - previous.end.0),
        }
    }
}
