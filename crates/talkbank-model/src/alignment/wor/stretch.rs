//! The time a `%wor` tier records for an untranscribed stretch.

use super::projection::ProjectedWorStretch;
use super::{WorRecordedInterval, WorSourceContent};
use crate::model::Word;

/// Zero-based position among the canonical main-tier stretch markers,
/// including omitted markers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MainWorStretchIndex(pub(super) usize);

impl MainWorStretchIndex {
    /// The position in the stretch population of the producing projection.
    #[must_use]
    pub const fn get(self) -> usize {
        self.0
    }
}

/// The number of main-tier stretch markers in an admitted placement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MainWorStretchCount(pub(super) usize);

impl MainWorStretchCount {
    /// The total, including markers omitted from the recorded tier.
    #[must_use]
    pub const fn get(self) -> usize {
        self.0
    }

    pub(super) fn observe_next(&mut self) -> MainWorStretchIndex {
        let index = MainWorStretchIndex(self.0);
        self.0 += 1;
        index
    }
}

/// How the recorded tier accounts for one main-tier stretch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WorMainStretchDisposition<'placement, 'main> {
    /// The sidecar omits the marker at this position.
    Omitted(MainWorStretchIndex),
    /// The sidecar writes the marker, with an optional recorded interval.
    Written(&'placement WorUntranscribedStretch<'main>),
}

/// The extent and sparse written bindings admitted together by placement.
#[derive(Debug, PartialEq)]
pub(super) struct PlacedWorStretches<T> {
    total: MainWorStretchCount,
    written: Vec<T>,
}

impl<T> PlacedWorStretches<T> {
    pub(super) const fn new(total: MainWorStretchCount, written: Vec<T>) -> Self {
        Self { total, written }
    }

    pub(super) fn map_written<U>(self, convert: impl FnMut(T) -> U) -> PlacedWorStretches<U> {
        PlacedWorStretches {
            total: self.total,
            written: self.written.into_iter().map(convert).collect(),
        }
    }
}

impl<'main> PlacedWorStretches<WorUntranscribedStretch<'main>> {
    pub(super) const fn count(&self) -> MainWorStretchCount {
        self.total
    }

    pub(super) fn written(&self) -> &[WorUntranscribedStretch<'main>] {
        &self.written
    }

    pub(super) fn dispositions(
        &self,
    ) -> impl ExactSizeIterator<Item = WorMainStretchDisposition<'_, 'main>> + '_ {
        let mut written = self.written.iter().peekable();
        (0..self.total.get()).map(move |position| {
            let index = MainWorStretchIndex(position);
            match written.next_if(|binding| binding.index() == index) {
                Some(binding) => WorMainStretchDisposition::Written(binding),
                None => WorMainStretchDisposition::Omitted(index),
            }
        })
    }
}

/// A main-tier `xxx`, `yyy` or `www` bound to the slot of the same kind
/// written for it on `%wor`.
///
/// This is not a word slot and cannot be used as one: it is a different type
/// from [`CorroboratedWorTimingSlot`](super::CorroboratedWorTimingSlot) and
/// [`CompleteWorTimingSlot`](super::CompleteWorTimingSlot). Word counts, word
/// indices, adjacencies and hulls exclude it. Its
/// interval is the time of an untranscribed stretch, measured or estimated,
/// and says nothing about any word.
///
/// A caller cannot make one from a stretch and an interval of its own:
///
/// ```compile_fail,E0451
/// use talkbank_model::alignment::WorUntranscribedStretch;
/// fn forge<'a>(other: &WorUntranscribedStretch<'a>) -> WorUntranscribedStretch<'a> {
///     WorUntranscribedStretch { main: other.main, index: other.index, interval: None }
/// }
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorUntranscribedStretch<'main> {
    main: ProjectedWorStretch<'main>,
    index: MainWorStretchIndex,
    interval: Option<WorRecordedInterval>,
}

impl<'main> WorUntranscribedStretch<'main> {
    pub(super) const fn new(
        main: ProjectedWorStretch<'main>,
        index: MainWorStretchIndex,
        interval: Option<WorRecordedInterval>,
    ) -> Self {
        Self {
            main,
            index,
            interval,
        }
    }

    /// Position among the main tier's stretch markers, including omissions.
    #[must_use]
    pub const fn index(&self) -> MainWorStretchIndex {
        self.index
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
