//! The time a `%wor` tier records for an untranscribed stretch.

use super::projection::ProjectedWorStretch;
use super::{WorRecordedInterval, WorSourceContent};
use crate::model::Word;

/// A main-tier `xxx`, `yyy` or `www` bound to the slot of the same kind
/// written for it on `%wor`.
///
/// This is not a word slot and cannot be used as one: it is a different type
/// from [`CorroboratedWorTimingSlot`](super::CorroboratedWorTimingSlot) and
/// [`CompleteWorTimingSlot`](super::CompleteWorTimingSlot), it has no lexical
/// text, and no word count, slot index, adjacency or hull includes it. Its
/// interval is the time of an untranscribed stretch, measured or estimated,
/// and says nothing about any word.
///
/// A caller cannot make one from a stretch and an interval of its own:
///
/// ```compile_fail,E0451
/// use talkbank_model::alignment::WorUntranscribedStretch;
/// fn forge<'a>(other: &WorUntranscribedStretch<'a>) -> WorUntranscribedStretch<'a> {
///     WorUntranscribedStretch { main: other.main, interval: None }
/// }
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorUntranscribedStretch<'main> {
    main: ProjectedWorStretch<'main>,
    interval: Option<WorRecordedInterval>,
}

impl<'main> WorUntranscribedStretch<'main> {
    pub(super) const fn new(
        main: ProjectedWorStretch<'main>,
        interval: Option<WorRecordedInterval>,
    ) -> Self {
        Self { main, interval }
    }

    /// Which marker this stretch is: `xxx`, `yyy` or `www`.
    #[must_use]
    pub const fn kind(&self) -> crate::model::UntranscribedStatus {
        self.main.kind()
    }

    /// The main-tier `xxx`, `yyy` or `www` this stretch is.
    #[must_use]
    pub const fn main_word(&self) -> &'main Word {
        self.main.word()
    }

    /// Producing root content of the main-tier marker.
    #[must_use]
    pub const fn source_content(&self) -> WorSourceContent<'main> {
        self.main.source_content()
    }

    /// The time written for the stretch; `None` when its slot has no bullet.
    #[must_use]
    pub const fn interval(&self) -> Option<WorRecordedInterval> {
        self.interval
    }
}
