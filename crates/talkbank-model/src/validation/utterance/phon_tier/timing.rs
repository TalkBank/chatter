//! Interval validation over grammar-admitted Phon groups.

use crate::model::dependent_tier::PhonRule;
use crate::model::{Utterance, WrittenTiming};
use crate::{ErrorCode, Location, ParseError};

use super::sources::ReconstructionSource;
use super::{Admitted, AdmittedIntervals, Findings, citing_definition, numbered};

/// The record interval of an utterance (definition D6): the bullet at the END
/// of the main line, and no other.
///
/// Rule 3.5 applies only "when the main line ends with a bullet". The general
/// media accessor falls back to the first internal bullet when the terminal
/// slot is empty, which is right for playback and wrong for this rule, so the
/// rule takes this type and the only constructor reads the terminal slot.
#[derive(Clone, Copy)]
pub(super) struct RecordInterval<'a>(&'a WrittenTiming);

impl<'a> RecordInterval<'a> {
    /// `None` when the main line does not end with a usable bullet: an empty
    /// terminal slot, or an occupied slot whose source was rejected. An
    /// internal bullet is never promoted.
    pub(super) fn of(utterance: &'a Utterance) -> Option<Self> {
        utterance
            .main
            .content
            .bullet
            .as_ref()
            .and_then(|bullet| bullet.as_parsed())
            .map(|bullet| Self(&bullet.timing))
    }
}

/// Source-observed endpoints, not a claim that the intervals are valid. Even
/// after a rejected edge, the next comparison must use the actual previous end.
struct ObservedExtent<'a> {
    first: &'a WrittenTiming,
    last: &'a WrittenTiming,
}

enum IntervalTransition<'a> {
    Ordered(ObservedExtent<'a>),
    Overlap {
        continuation: ObservedExtent<'a>,
        previous_end: u64,
    },
}

impl<'a> ObservedExtent<'a> {
    const fn first(timing: &'a WrittenTiming) -> Self {
        Self {
            first: timing,
            last: timing,
        }
    }

    /// The only transition between observations enforces the previous-END
    /// rule, with one millisecond of rounding tolerance and no gap constraint.
    const fn then(self, timing: &'a WrittenTiming) -> IntervalTransition<'a> {
        let previous_end = self.last.end_ms;
        let continuation = Self {
            first: self.first,
            last: timing,
        };
        if previous_end.saturating_sub(timing.start_ms) > 1 {
            IntervalTransition::Overlap {
                continuation,
                previous_end,
            }
        } else {
            IntervalTransition::Ordered(continuation)
        }
    }

    fn validate_bounds(
        self,
        record: RecordInterval<'_>,
        location: Location,
        findings: &mut impl Findings,
    ) {
        let media = record.0;
        if media.start_ms.saturating_sub(self.first.start_ms) > 1
            || self.last.end_ms.saturating_sub(media.end_ms) > 1
        {
            findings.find(|| {
                ParseError::at_location(
                    ErrorCode::PhointMediaBoundsViolation,
                    location,
                    format!(
                        "%phoint interval span {}-{} falls outside record {}-{} by more than 1 ms ({})",
                        self.first.start_ms,
                        self.last.end_ms,
                        media.start_ms,
                        media.end_ms,
                        PhonRule::IntervalBounds.citation()
                    ),
                )
            });
        }
    }
}

impl Admitted for AdmittedIntervals<'_> {
    fn report(self, findings: &mut impl Findings) {
        let location = self.location;
        // Rules 3.6 and 3.2 need the source's words. Rules 3.3 to 3.5 below
        // do not, and run whatever the source's state. When the words are
        // withheld for want of trust, the admission's withheld warning says
        // that these two rules were skipped.
        match &self.source {
            ReconstructionSource::Withheld => {}
            ReconstructionSource::Admitted(source) => {
                if self.groups.len() != source.len() {
                    findings.find(|| {
                        ParseError::at_location(
                            ErrorCode::PhointGroupCountMismatch,
                            location,
                            format!(
                                "%phoint has {} groups but %pho has {} words ({})",
                                self.groups.len(),
                                source.len(),
                                PhonRule::IntervalCount.citation()
                            ),
                        )
                    });
                }
                for (ordinal, (group, word)) in numbered(self.groups.iter().zip(source.words())) {
                    if !group
                        .phones
                        .iter()
                        .map(|phone| phone.phone.as_str())
                        .eq(word.timed_elements())
                    {
                        findings.find(|| {
                            ParseError::at_location(
                                ErrorCode::PhointPhoneReconstructionMismatch,
                                location,
                                format!(
                                    "%phoint group {ordinal} does not match the ordered timed elements of %pho word '{}' ({})",
                                    word.comparison_text(),
                                    citing_definition(PhonRule::IntervalElements, "D4")
                                ),
                            )
                        });
                    }
                }
            }
        }
        let mut extent: Option<ObservedExtent<'_>> = None;
        for phone in self.groups.iter().flat_map(|group| group.phones.iter()) {
            let timing = &phone.bullet.timing;
            if timing.try_admit().is_err() {
                findings.find(|| {
                    ParseError::at_location(
                        ErrorCode::PhointBulletInvalid,
                        location,
                        format!(
                            "%phoint phone '{}' has start {} >= end {} ({})",
                            phone.phone.as_str(),
                            timing.start_ms,
                            timing.end_ms,
                            PhonRule::IntervalDuration.citation()
                        ),
                    )
                });
            }
            extent = Some(match extent {
                None => ObservedExtent::first(timing),
                Some(previous) => match previous.then(timing) {
                    IntervalTransition::Ordered(next) => next,
                    IntervalTransition::Overlap {
                        continuation,
                        previous_end,
                    } => {
                        findings.find(|| {
                            ParseError::at_location(
                                ErrorCode::PhointIntervalNotMonotonic,
                                location,
                                format!(
                                    "%phoint interval start {} is more than 1 ms before previous end {previous_end} ({})",
                                    timing.start_ms,
                                    PhonRule::IntervalOrder.citation()
                                ),
                            )
                        });
                        continuation
                    }
                },
            });
        }
        if let (Some(extent), Some(record)) = (extent, self.record) {
            extent.validate_bounds(record, location, findings);
        }
    }
}
