//! Turn admission and ordered searches over the admitted timeline.

use talkbank_model::model::{MediaTiming, SpeakerCode};

use crate::speaker_token::{SpeakerToken, SpeakerTokenError};

/// A half-open media time span in milliseconds (`[start_ms, end_ms)`).
///
/// Shared by diarization turns and utterance bullets so overlap is a
/// single typed operation rather than ad hoc integer juggling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSpanMs {
    start_ms: u64,
    end_ms: u64,
}

/// Constructing a [`TimeSpanMs`] with `end_ms < start_ms` is a caller bug
/// in the diarization input, not a recoverable runtime state.
#[derive(Debug, thiserror::Error)]
#[error("time span end_ms ({end_ms}) precedes start_ms ({start_ms})")]
pub struct InvertedSpan {
    start_ms: u64,
    end_ms: u64,
}

impl TimeSpanMs {
    /// Build a span, rejecting an inverted `[start, end)`.
    pub fn new(start_ms: u64, end_ms: u64) -> Result<Self, InvertedSpan> {
        if end_ms < start_ms {
            return Err(InvertedSpan { start_ms, end_ms });
        }
        Ok(Self { start_ms, end_ms })
    }

    /// Where the span starts, in media milliseconds.
    ///
    /// Read-only access preserves the ordering admitted by [`Self::new`].
    #[must_use]
    pub fn start_ms(&self) -> u64 {
        self.start_ms
    }

    /// Where the span ends, in media milliseconds. See [`Self::start_ms`].
    #[must_use]
    pub fn end_ms(&self) -> u64 {
        self.end_ms
    }

    /// The span's length, possibly zero. [`Self::new`] refused an inverted
    /// span, so the subtraction cannot underflow.
    #[must_use]
    pub const fn duration_ms(&self) -> u64 {
        self.end_ms - self.start_ms
    }

    /// Milliseconds of overlap between the two spans (0 if disjoint).
    pub fn overlap_ms(&self, other: &Self) -> u64 {
        match self.intersection(other) {
            Some(span) => span.duration_ms().get(),
            None => 0,
        }
    }

    /// Their positive intersection, with emptiness removed from the type: a
    /// [`MediaTiming`], whose positive duration can safely seed a track's
    /// union-held time. An ordinary [`TimeSpanMs`] permits an empty span; an
    /// empty or disjoint intersection is `None`, the absence of shared time.
    fn intersection(&self, other: &Self) -> Option<MediaTiming> {
        MediaTiming::try_new(
            self.start_ms.max(other.start_ms),
            self.end_ms.min(other.end_ms),
        )
        .ok()
    }
}

/// An admitted interval is a span: total, since `start < end` implies the
/// `start <= end` a [`TimeSpanMs`] requires.
impl From<MediaTiming> for TimeSpanMs {
    fn from(timing: MediaTiming) -> Self {
        Self {
            start_ms: timing.start_ms(),
            end_ms: timing.end_ms(),
        }
    }
}

/// One timestamped diarization segment: an anonymous track code and the
/// span it speaks. The track code is the diarizer's own label (e.g.
/// `PAR0`, `PAR1`, `PAR2`); role assignment is a downstream concern.
///
/// Track admission cannot be bypassed by replacing the stored code:
/// ```compile_fail
/// use talkbank_model::SpeakerCode;
/// use talkbank_transform::rediarize::{DiarizationTurn, TimeSpanMs};
/// let mut turn = DiarizationTurn::new(SpeakerCode::new("CHI"), TimeSpanMs::new(0, 1).unwrap()).unwrap();
/// turn.track = SpeakerCode::new("A:B");
/// ```
#[derive(Debug, Clone)]
pub struct DiarizationTurn {
    track: SpeakerToken,
    span: TimeSpanMs,
}

impl DiarizationTurn {
    /// Admit a track to the output speaker-token grammar and model constraints.
    /// The span has already passed its own constructor's admission.
    pub fn new(track: SpeakerCode, span: TimeSpanMs) -> Result<Self, SpeakerTokenError> {
        Ok(Self {
            track: SpeakerToken::admit(track)?,
            span,
        })
    }

    /// The admitted diarizer track label.
    pub fn track(&self) -> &SpeakerCode {
        self.track.as_code()
    }

    /// The admitted half-open time interval.
    pub fn span(&self) -> TimeSpanMs {
        self.span
    }
}

/// Diarization turns admitted to the time-ordered transform boundary.
///
/// The overlap-window algorithm relies on start-time ordering. Keeping an
/// arbitrary `&[DiarizationTurn]` in the public transform API made a wrong
/// answer representable for every library caller that did not happen to pass
/// through [`super::parse_turns_json`]. This type owns the one sorting transition and
/// keeps the ordered storage private.
#[derive(Debug, Clone)]
pub struct DiarizationTimeline {
    turns: Vec<DiarizationTurn>,
    longest_turn_ms: u64,
    source: Option<String>,
}

impl DiarizationTimeline {
    /// Admit turns to the transform timeline, ordering them once by start.
    #[must_use]
    pub fn new(turns: Vec<DiarizationTurn>) -> Self {
        Self::from_turns(turns, None)
    }

    pub(super) fn from_turns(mut turns: Vec<DiarizationTurn>, source: Option<String>) -> Self {
        turns.sort_by_key(|turn| turn.span.start_ms());
        let longest_turn_ms = turns
            .iter()
            .map(|turn| turn.span.duration_ms())
            .max()
            .unwrap_or(0);
        Self {
            turns,
            longest_turn_ms,
            source,
        }
    }

    /// The provenance supplied with this timeline's turns JSON, if present.
    #[must_use]
    pub fn source(&self) -> Option<&str> {
        self.source.as_deref()
    }

    /// The admitted turns in nondecreasing start-time order.
    #[must_use]
    pub fn turns(&self) -> &[DiarizationTurn] {
        &self.turns
    }

    /// Positive intersections in nondecreasing start order. A turn can
    /// reach into the query from before its start, so the lower bound uses
    /// the longest admitted turn. Intersecting with the query keeps the
    /// surviving starts ordered for each track's union accumulator.
    pub(super) fn intersections(
        &self,
        query: MediaTiming,
    ) -> impl Iterator<Item = (&SpeakerCode, MediaTiming)> {
        let first = self.turns.partition_point(|turn| {
            turn.span.start_ms().saturating_add(self.longest_turn_ms) < query.start_ms()
        });
        let span = TimeSpanMs::from(query);
        self.turns[first..]
            .iter()
            .take_while(move |turn| turn.span.start_ms() < query.end_ms())
            .filter_map(move |turn| {
                span.intersection(&turn.span)
                    .map(|overlap| (turn.track(), overlap))
            })
    }
}
