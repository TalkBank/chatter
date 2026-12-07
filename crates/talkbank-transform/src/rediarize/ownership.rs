//! Union-held track time, ranked attribution and contestation policy.

use std::num::NonZeroU64;

use serde::{Serialize, Serializer};
use talkbank_model::model::{MediaTiming, SpeakerCode};

use super::DiarizationTimeline;

/// How a positive query interval's overlapped time divides between tracks.
///
/// Same-track turns are unioned. Different tracks each retain the time they
/// hold, so overlapping speech counts for each speaker. Keeping every share
/// lets report consumers distinguish 55/45 from 55/23/22.
#[derive(Debug, Clone, Serialize)]
pub struct TrackOwnership {
    shares: RankedShares,
    total_ms: NonZeroU64,
}

/// The ranked distribution carries its mandatory winner separately.
#[derive(Debug, Clone)]
struct RankedShares {
    first: TrackShare,
    following: Vec<TrackShare>,
}

impl RankedShares {
    fn iter(&self) -> impl Iterator<Item = &TrackShare> {
        std::iter::once(&self.first).chain(&self.following)
    }
}

impl Serialize for RankedShares {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.iter())
    }
}

/// The tuple preserves the serialized `[track, milliseconds]` form.
#[derive(Debug, Clone, Serialize)]
struct TrackShare(SpeakerCode, NonZeroU64);

/// Union accumulator over one track's ordered intersections.
struct TrackHold<'a> {
    track: &'a SpeakerCode,
    held_ms: NonZeroU64,
    counted_until_ms: u64,
}

impl<'a> TrackHold<'a> {
    fn first(track: &'a SpeakerCode, span: MediaTiming) -> Self {
        Self {
            track,
            held_ms: span.duration_ms(),
            counted_until_ms: span.end_ms(),
        }
    }

    fn include(&mut self, span: MediaTiming) {
        let new_start = span.start_ms().max(self.counted_until_ms);
        self.held_ms = self
            .held_ms
            .saturating_add(span.end_ms().saturating_sub(new_start));
        self.counted_until_ms = self.counted_until_ms.max(span.end_ms());
    }

    fn into_share(self) -> TrackShare {
        TrackShare(self.track.clone(), self.held_ms)
    }
}

impl TrackOwnership {
    /// Measure an admitted interval. An interval with no overlapping turn
    /// has no distribution.
    #[must_use]
    pub fn of(timing: MediaTiming, timeline: &DiarizationTimeline) -> Option<Self> {
        let mut held: smallvec::SmallVec<[TrackHold<'_>; 4]> = smallvec::SmallVec::new();
        for (track, span) in timeline.intersections(timing) {
            match held.iter_mut().find(|hold| hold.track == track) {
                Some(hold) => hold.include(span),
                None => held.push(TrackHold::first(track, span)),
            }
        }
        // Ties sort by track code, independent of the producer's turn order.
        held.sort_unstable_by(|a, b| {
            b.held_ms
                .cmp(&a.held_ms)
                .then_with(|| a.track.as_str().cmp(b.track.as_str()))
        });
        let mut ranked = held.into_iter().map(TrackHold::into_share);
        let first = ranked.next()?;
        let mut total_ms = first.1;
        let following = ranked
            .inspect(|share| total_ms = total_ms.saturating_add(share.1.get()))
            .collect();
        Some(Self {
            shares: RankedShares { first, following },
            total_ms,
        })
    }

    /// The track holding the most of the interval.
    #[must_use]
    pub fn winner(&self) -> &SpeakerCode {
        &self.shares.first.0
    }

    /// Every overlapping track with its union-held milliseconds, descending.
    pub fn shares(&self) -> impl Iterator<Item = (&SpeakerCode, u64)> {
        self.shares
            .iter()
            .map(|TrackShare(track, ms)| (track, ms.get()))
    }

    /// The tied leading tracks, in track-code order, when there is no unique winner.
    pub(crate) fn tied_winners(&self) -> Option<impl Iterator<Item = &SpeakerCode>> {
        let lead = self.shares.first.1;
        let runner_up = self.shares.following.first()?;
        (runner_up.1 == lead).then(|| {
            self.shares
                .iter()
                .take_while(move |share| share.1 == lead)
                .map(|share| &share.0)
        })
    }

    /// Sum of each track's union-held milliseconds.
    #[must_use]
    pub fn total_ms(&self) -> u64 {
        self.total_ms.get()
    }

    /// The runner-up's share of total per-track union-held time, `0.0` when one
    /// track holds all of it.
    #[must_use]
    pub fn runner_up_share(&self) -> RunnerUpShare {
        // u64 as f64 is lossless below 2^53 ms (more than 285,000 years).
        RunnerUpShare(self.shares.following.first().map_or(0.0, |runner_up| {
            runner_up.1.get() as f64 / self.total_ms.get() as f64
        }))
    }
}

/// The share of total per-track union-held time a runner-up must hold for the
/// utterance to be reported as contested.
///
/// There is deliberately NO DEFAULT: no threshold means no contested
/// reporting. What share makes an utterance genuinely mixed has not been
/// measured against human listening; the rediarize book page carries the
/// reasoning.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContestedThreshold(f64);

/// A share that is not a share.
#[derive(Debug, thiserror::Error)]
#[error("a contested threshold must be a share between 0.0 and 1.0, got {0}")]
pub struct InvalidThreshold(f64);

impl ContestedThreshold {
    /// Build a threshold, refusing anything that is not a share.
    ///
    /// # Errors
    ///
    /// [`InvalidThreshold`] for a value outside `0.0..=1.0`, or for `NaN`,
    /// which no comparison would ever satisfy and which would silently mean
    /// "nothing is ever contested".
    pub fn new(share: f64) -> Result<Self, InvalidThreshold> {
        if !(0.0..=1.0).contains(&share) {
            return Err(InvalidThreshold(share));
        }
        Ok(Self(share))
    }

    /// Whether a runner-up holding this much of the total track-held time
    /// counts as contested.
    ///
    /// The comparison lives HERE rather than at the call site, and there is no
    /// accessor handing the raw `f64` back. Two `f64`s meaning different
    /// things (a threshold somebody supplied, a share something measured) is
    /// the tell for a missing type: nothing stops the comparison being written
    /// backwards, or against `total_ms`, or against a 0-to-100 number. An
    /// earlier `share()` existed for "a caller reporting what it was told",
    /// and the only caller it ever had was the comparison itself.
    #[must_use]
    pub fn contests(self, runner_up: RunnerUpShare) -> bool {
        runner_up.0 >= self.0
    }
}

/// The runner-up track's share of total per-track union-held time.
///
/// A newtype so it cannot be compared against anything but a
/// [`ContestedThreshold`], and so a reader of a signature can tell it from the
/// threshold it is measured against.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct RunnerUpShare(f64);

impl RunnerUpShare {
    /// The share as a number, for reporting.
    #[must_use]
    pub fn as_f64(self) -> f64 {
        self.0
    }
}
