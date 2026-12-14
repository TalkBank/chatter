//! Place a `%wor` tier on its main tier: compare the word counts, and place
//! each written `xxx`, `yyy` or `www` on the main tier's marker of its kind.
//!
//! Words need no placement of their own. Once the two tiers have the same
//! number of words, the n-th `%wor` word times the n-th main-tier word, so a
//! caller pairs them by position after [`WorPlacement::finish`] has said the
//! counts agree. What remains to place is the optional markers, and those
//! are placed by *gap*: a marker written after k `%wor` words can only time
//! a main-tier marker of the same kind standing after k main-tier words.
//!
//! The walk therefore never pairs a word, and cannot fail for a count. The
//! main tier's word count exists only once the walk has seen every item, so
//! the count is compared in `finish`, and a count difference takes
//! precedence over a marker that failed to place: a timed fragment or a
//! missing filler shifts every later slot and makes the first marker that
//! collides a symptom.

use std::cmp::Ordering;

use super::projection::{ProjectedWorStretch, WorMainTierProjectionItem};
use super::{
    CountMatchedWorStretch, MainWorSlotCount, MainWorStretchCount, WorSlotMembershipPolicy,
    WorTierSlotCount, WorTimingDrift, WorTimingMisfit, WorUntranscribedPlacement,
};
use crate::model::dependent_tier::WorItem;
use crate::model::{Bullet, UntranscribedStatus, WorTier};

/// Whether the current gap's run of main-tier markers has taken a written
/// marker yet. A run binds all or none of its written markers: once one was
/// supplied, a later marker of the same run with none written is ambiguous.
enum StretchRun {
    NoSuppliedSlot,
    Supplied,
}

/// A written marker and its gap: the number of `%wor` words written before it.
struct RecordedMarker<'source> {
    gap: usize,
    kind: UntranscribedStatus,
    bullet: Option<&'source Bullet>,
}

/// One pass over a `%wor` tier's items: its written markers in tier order,
/// one held ahead, and the words between them counted, not kept. Reading it
/// to the end in `finish` completes the word count, so the tier is read once.
struct GappedMarkers<'source> {
    items: std::slice::Iter<'source, WorItem>,
    words: usize,
    next: Option<RecordedMarker<'source>>,
}

impl<'source> GappedMarkers<'source> {
    fn new(wor: &'source WorTier) -> Self {
        let mut markers = Self {
            items: wor.items.iter(),
            words: 0,
            next: None,
        };
        markers.advance();
        markers
    }

    /// Hold the next written marker, counting the words before it.
    fn advance(&mut self) {
        self.next = None;
        for item in self.items.by_ref() {
            match item {
                WorItem::Word(_) => self.words += 1,
                WorItem::Untranscribed(stretch) => {
                    self.next = Some(RecordedMarker {
                        gap: self.words,
                        kind: stretch.kind(),
                        bullet: stretch.bullet(),
                    });
                    return;
                }
                WorItem::Separator { .. } => {}
            }
        }
    }

    /// The held marker, taken when `admit` accepts it.
    fn take_if(
        &mut self,
        admit: impl FnOnce(&RecordedMarker<'source>) -> bool,
    ) -> Option<RecordedMarker<'source>> {
        let marker = self.next.take_if(|marker| admit(marker))?;
        self.advance();
        Some(marker)
    }

    /// The tier's word count, read to its end.
    fn word_count(mut self) -> WorTierSlotCount {
        while self.next.is_some() {
            self.advance();
        }
        WorTierSlotCount(self.words)
    }
}

pub(super) struct PlacementCounts {
    pub(super) words: MainWorSlotCount,
    pub(super) stretches: MainWorStretchCount,
}

/// Placement of one `%wor` tier, fed every main-tier item in order through
/// [`Self::observe`]. Both the allocation-free count report and the pair
/// collector consume this same placement.
pub(super) struct WorPlacement<'source> {
    recorded: GappedMarkers<'source>,
    /// Main-tier words observed so far: the current gap.
    main_words: usize,
    main_stretches: MainWorStretchCount,
    /// The current run, or why a marker could not be placed. Words are
    /// still counted after a refusal, for the count comparison.
    state: Result<StretchRun, WorUntranscribedPlacement>,
}

impl<'source> WorPlacement<'source> {
    /// Start placing `wor` on a main tier.
    pub(super) fn new(wor: &'source WorTier) -> Self {
        Self {
            recorded: GappedMarkers::new(wor),
            main_words: 0,
            main_stretches: MainWorStretchCount(0),
            state: Ok(StretchRun::NoSuppliedSlot),
        }
    }

    /// Observe the main tier's next item; a placed marker goes to `pair`.
    pub(super) fn observe(
        &mut self,
        item: WorMainTierProjectionItem<'source>,
        pair: impl FnMut(CountMatchedWorStretch<'source>),
    ) {
        match item {
            WorMainTierProjectionItem::Slot(_) => self.observe_word(),
            WorMainTierProjectionItem::Stretch(stretch) => self.observe_stretch(stretch, pair),
            WorMainTierProjectionItem::Separator(..) => {}
        }
    }

    /// A main-tier word closes the current gap.
    fn observe_word(&mut self) {
        self.main_words += 1;
        if let Ok(run) = &mut self.state {
            *run = StretchRun::NoSuppliedSlot;
        }
    }

    /// A main-tier marker takes the written marker of its kind standing in
    /// the same gap, if one is written; an omitted slot is no failure.
    fn observe_stretch(
        &mut self,
        main: ProjectedWorStretch<'source>,
        mut pair: impl FnMut(CountMatchedWorStretch<'source>),
    ) {
        let index = self.main_stretches.observe_next();
        let Ok(run) = &mut self.state else {
            return;
        };
        let gap = self.main_words;
        if let Some(marker) = self
            .recorded
            .take_if(|marker| marker.gap == gap && marker.kind == main.kind())
        {
            *run = StretchRun::Supplied;
            pair(CountMatchedWorStretch {
                main,
                index,
                bullet: marker.bullet,
            });
            return;
        }
        match self
            .recorded
            .next
            .as_ref()
            .map(|marker| marker.gap.cmp(&gap))
        {
            // A marker of an earlier gap that no main-tier marker took, or
            // one of this gap whose kind differs (`yyy` written where the
            // main tier has `xxx`): neither has a place.
            Some(Ordering::Less | Ordering::Equal) => {
                self.state = Err(WorUntranscribedPlacement::Unmatched);
            }
            // Nothing written in this gap: omitted, unless an earlier marker
            // of the same run was written.
            Some(Ordering::Greater) | None => match run {
                StretchRun::Supplied => self.state = Err(WorUntranscribedPlacement::Ambiguous),
                StretchRun::NoSuppliedSlot => {}
            },
        }
    }

    /// The counts of a placed tier, or why it cannot be placed: a word count
    /// difference first, then a marker without a place.
    pub(super) fn finish(
        self,
        policy: WorSlotMembershipPolicy,
    ) -> Result<PlacementCounts, WorTimingDrift> {
        let main_count = MainWorSlotCount(self.main_words);
        let refusal = match self.state {
            Err(refusal) => Some(refusal),
            // A marker still held after the main tier's last marker has no place.
            Ok(_) => self
                .recorded
                .next
                .as_ref()
                .map(|_| WorUntranscribedPlacement::Unmatched),
        };
        let wor_words = self.recorded.word_count();
        let drift = |misfit| WorTimingDrift {
            policy,
            main_count,
            misfit,
        };
        if wor_words.get() != main_count.get() {
            return Err(drift(WorTimingMisfit::WordCount(wor_words)));
        }
        match refusal {
            Some(refusal) => Err(drift(WorTimingMisfit::Untranscribed(refusal))),
            None => Ok(PlacementCounts {
                words: main_count,
                stretches: self.main_stretches,
            }),
        }
    }
}
