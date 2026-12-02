//! Time representation for media synchronization.
//!
//! Two types, because a bullet as written and an interval a consumer can
//! compute with are different facts:
//!
//! - [`WrittenTiming`]: the two millisecond offsets a bullet holds, in
//!   whatever order the file wrote them. `60_5` and `5_5` parse; validation
//!   reports them. The model keeps them faithfully so the writer can write
//!   what was read.
//! - [`MediaTiming`]: an admitted interval, `start < end`. Its fields are
//!   private and every constructor checks the order, so a holder never
//!   re-checks it and never clamps a duration.
//!
//! The one transition between them is [`WrittenTiming::try_admit`]; the
//! reasons it can fail, [`NonPositiveTiming`], are the only place an empty
//! or backward interval exists.
//!
//! CHAT reference anchors:
//! - [Media linking](https://talkbank.org/0info/manuals/CHAT.html#Media_Linking)
//! - [Word tier](https://talkbank.org/0info/manuals/CHAT.html#Word_Tier)

use std::num::NonZeroU64;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift};

/// The two millisecond offsets of a media bullet as written, in any order.
///
/// A bullet in a file is an observation, not yet an interval: a reversed or
/// zero-length pair is representable here because a file can hold one, and
/// validation must be able to say so. Every pair is a legitimate
/// observation, so the fields are public and construction checks nothing.
/// To compute with the interval, admit it with [`Self::try_admit`].
///
/// There is no `Default`: `0_0` would read as a real bullet.
///
/// References:
/// - <https://talkbank.org/0info/manuals/CHAT.html#Media_Linking>
/// - <https://talkbank.org/0info/manuals/CHAT.html#Working_with_Media>
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    Hash,
    Serialize,
    Deserialize,
    JsonSchema,
    SemanticEq,
    SpanShift,
)]
pub struct WrittenTiming {
    /// Start time in milliseconds, as written.
    pub start_ms: u64,
    /// End time in milliseconds, as written.
    pub end_ms: u64,
}

impl WrittenTiming {
    /// The offsets as written: no order is implied.
    #[must_use]
    pub const fn new(start_ms: u64, end_ms: u64) -> Self {
        Self { start_ms, end_ms }
    }

    /// Admit the written pair as an interval of positive length: the one
    /// transition from an observation to a value a consumer may compute
    /// with.
    ///
    /// # Errors
    /// [`NonPositiveTiming::Empty`] when the offsets are equal,
    /// [`NonPositiveTiming::Backward`] when the end precedes the start.
    pub const fn try_admit(self) -> Result<MediaTiming, NonPositiveTiming> {
        MediaTiming::try_new(self.start_ms, self.end_ms)
    }
}

/// An interval of media time in milliseconds with positive length:
/// `start_ms < end_ms`, always.
///
/// The fields are private and both constructors ([`Self::try_new`],
/// [`WrittenTiming::try_admit`]) check the order,
/// so a holder needs no re-check, [`Self::duration_ms`] needs no clamp, and
/// no `Default` can produce an empty one.
///
/// Intervals are half-open, `[start_ms, end_ms)`, which is what
/// [`Self::overlaps`] reads.
///
/// ```compile_fail,E0451
/// # use std::num::NonZeroU64;
/// let _ = talkbank_model::MediaTiming { start_ms: 5, duration: NonZeroU64::MIN };
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MediaTiming {
    start_ms: u64,
    /// Held as a length rather than an end, so positivity is a property of
    /// the representation (`NonZeroU64`) and not a comparison every reader
    /// trusts. The end is `start_ms + duration`, which construction derived
    /// from a written end and so cannot overflow.
    duration: NonZeroU64,
}

impl MediaTiming {
    /// Admit `start_ms..end_ms` as an interval.
    ///
    /// # Errors
    /// [`NonPositiveTiming::Empty`] when the offsets are equal,
    /// [`NonPositiveTiming::Backward`] when the end precedes the start.
    pub const fn try_new(start_ms: u64, end_ms: u64) -> Result<Self, NonPositiveTiming> {
        match end_ms.checked_sub(start_ms) {
            None => Err(NonPositiveTiming::Backward { start_ms, end_ms }),
            Some(difference) => match NonZeroU64::new(difference) {
                Some(duration) => Ok(Self { start_ms, duration }),
                None => Err(NonPositiveTiming::Empty { at_ms: start_ms }),
            },
        }
    }

    /// Where the interval starts, in media milliseconds.
    #[must_use]
    pub const fn start_ms(self) -> u64 {
        self.start_ms
    }

    /// Where the interval ends (exclusive), in media milliseconds; always
    /// after [`Self::start_ms`].
    #[must_use]
    pub const fn end_ms(self) -> u64 {
        self.start_ms + self.duration.get()
    }

    /// The interval's length: never zero, and read, not computed, so no
    /// subtraction can underflow.
    #[must_use]
    pub const fn duration_ms(self) -> NonZeroU64 {
        self.duration
    }

    /// The smallest interval covering both. Total: it starts where the
    /// earlier interval starts and only lengthens that interval, so its
    /// duration stays positive by construction.
    #[must_use]
    pub const fn hull(self, other: Self) -> Self {
        let (first, second) = if self.start_ms <= other.start_ms {
            (self, other)
        } else {
            (other, self)
        };
        // How far the later-starting interval reaches past the first's end;
        // none when the first contains it.
        let beyond = second.end_ms().saturating_sub(first.end_ms());
        Self {
            start_ms: first.start_ms,
            duration: first.duration.saturating_add(beyond),
        }
    }

    /// Whether the two half-open intervals share any media time: each starts
    /// before the other ends. Touching intervals (`0_500`, `500_900`) do not
    /// overlap.
    #[must_use]
    pub const fn overlaps(self, other: Self) -> bool {
        self.start_ms < other.end_ms() && other.start_ms < self.end_ms()
    }

    /// The interval as a bullet writes it. Total: an admitted interval is
    /// always a legitimate written pair.
    #[must_use]
    pub const fn written(self) -> WrittenTiming {
        WrittenTiming {
            start_ms: self.start_ms,
            end_ms: self.end_ms(),
        }
    }
}

/// Why a written pair of offsets is not an interval: the two states a bullet
/// can be written in that an admitted [`MediaTiming`] cannot hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, thiserror::Error)]
pub enum NonPositiveTiming {
    /// Start and end are the same instant (`5_5`).
    #[error("media timing {at_ms}_{at_ms} is empty: its start and end are the same instant")]
    Empty {
        /// The instant both offsets name.
        at_ms: u64,
    },
    /// The end precedes the start (`60_5`).
    #[error("media timing {start_ms}_{end_ms} is backward: its end precedes its start")]
    Backward {
        /// The written start offset.
        start_ms: u64,
        /// The written end offset, before the start.
        end_ms: u64,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards: admission sorts every written pair into exactly one of
    ///   positive, empty or backward, and the admitted accessors return the
    ///   offsets unchanged.
    /// Kind: boundary
    /// Not a type: the comparison of two runtime integers is the validating
    ///   constructor itself; this pins its three outcomes.
    /// State: none
    /// Concurrency: none
    #[test]
    fn admission_classifies_each_written_pair() {
        let admitted = WrittenTiming::new(100, 250).try_admit();
        assert_eq!(
            admitted.map(|timing| (
                timing.start_ms(),
                timing.end_ms(),
                timing.duration_ms().get()
            )),
            Ok((100, 250, 150))
        );
        assert_eq!(
            WrittenTiming::new(5, 5).try_admit(),
            Err(NonPositiveTiming::Empty { at_ms: 5 })
        );
        assert_eq!(
            WrittenTiming::new(60, 5).try_admit(),
            Err(NonPositiveTiming::Backward {
                start_ms: 60,
                end_ms: 5
            })
        );
    }

    /// Guards: the hull covers both intervals from the earlier start to the
    ///   later end, whichever argument starts first and whether or not one
    ///   contains the other.
    /// Kind: policy
    /// Not a type: the type keeps the hull positive; which interval it
    ///   spans is the arithmetic this pins.
    /// State: none
    /// Concurrency: none
    #[test]
    fn hull_spans_earliest_start_to_latest_end() -> Result<(), NonPositiveTiming> {
        let early = MediaTiming::try_new(100, 300)?;
        let late = MediaTiming::try_new(250, 900)?;
        let inside = MediaTiming::try_new(120, 200)?;
        assert_eq!(early.hull(late), MediaTiming::try_new(100, 900)?);
        assert_eq!(late.hull(early), MediaTiming::try_new(100, 900)?);
        assert_eq!(early.hull(inside), early);
        Ok(())
    }

    /// Guards: overlap is half-open, so touching intervals do not overlap
    ///   and containment and partial overlap do, in either argument order.
    /// Kind: policy
    /// Not a type: which boundary convention the predicate applies is a
    ///   semantic choice no type states.
    /// State: none
    /// Concurrency: none
    #[test]
    fn overlap_is_half_open_and_symmetric() -> Result<(), NonPositiveTiming> {
        let first = MediaTiming::try_new(0, 500)?;
        let touching = MediaTiming::try_new(500, 900)?;
        let partial = MediaTiming::try_new(499, 900)?;
        let inside = MediaTiming::try_new(100, 200)?;
        for (left, right, expected) in [
            (first, touching, false),
            (first, partial, true),
            (first, inside, true),
        ] {
            assert_eq!(left.overlaps(right), expected);
            assert_eq!(right.overlaps(left), expected);
        }
        Ok(())
    }
}
