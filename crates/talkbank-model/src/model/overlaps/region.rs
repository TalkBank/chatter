//! The spoken content of one overlap region, in Chatter's own reading.
//!
//! A converter checking its overlap regions against its source compares
//! words, not CHAT text: slicing text between two glyphs re-derives where a
//! word starts, what a replacement contributes and what counts as spoken.
//! The region reader walks the model with the same walk the relation's
//! collection uses ([`walk_utterance`]), which numbers every point (inside a
//! word too) with its [`PointWithin`], so the opening and closing marks it
//! starts and stops at are the ones the relation names, and it counts
//! nothing itself.
//!
//! What a region holds:
//!
//! - from its opening mark to its closing mark, across the speaker's own
//!   utterances when the region continues onto a later line (other
//!   speakers' utterances in between are not part of it);
//! - for an onset-only region, to the end of the opening's utterance;
//! - a word holding either mark (`butt⌈er⌉`) is part of the region;
//! - a replaced word contributes its spoken word, never the replacement;
//!   retraced material is included, as it is spoken.

use super::collect::{Walked, walk_utterance};
use super::{OpeningId, OverlapDocument, OverlapQuery, PointFacts, PointWithin};
use crate::indices::UtteranceIdx;
use crate::model::{Event, OtherSpokenEvent, Word};

/// Where a region's content stops.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegionExtent {
    /// At the mark that closes the region.
    ClosingMark,
    /// At the end of the opening's utterance: the region is onset-only.
    UtteranceEnd,
}

/// One spoken item of a region, as the model holds it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RegionItem<'file> {
    /// A word (the spoken word of a replaced one).
    Word(&'file Word),
    /// A sound event (`&=laughs`).
    Event(&'file Event),
    /// Another speaker's interjected word (`&*SPK:word`).
    OtherSpokenEvent(&'file OtherSpokenEvent),
}

/// The spoken content of one region, in document order.
#[derive(Clone, Debug, PartialEq)]
pub struct RegionContent<'file> {
    extent: RegionExtent,
    items: Vec<RegionItem<'file>>,
}

impl<'file> RegionContent<'file> {
    /// Where the content stops.
    #[must_use]
    pub const fn extent(&self) -> RegionExtent {
        self.extent
    }

    /// The words and events, in document order.
    #[must_use]
    pub fn items(&self) -> &[RegionItem<'file>] {
        &self.items
    }
}

/// Where the walk stands relative to the region.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Before the opening mark.
    Before,
    /// Between the opening mark and the closing mark.
    Inside,
    /// Past the closing mark: nothing further belongs to the region.
    After,
}

/// The two marks a region's walk turns at, as places the walk yields.
struct Turns {
    start: (UtteranceIdx, PointWithin),
    end: Option<(UtteranceIdx, PointWithin)>,
}

impl Turns {
    /// The phase after the point at `place`, from the phase before it.
    fn step(&self, phase: Phase, place: (UtteranceIdx, PointWithin)) -> Phase {
        match phase {
            Phase::Before if place == self.start => Phase::Inside,
            Phase::Inside if Some(place) == self.end => Phase::After,
            Phase::Before | Phase::Inside | Phase::After => phase,
        }
    }
}

impl<'file, D: OverlapDocument + ?Sized> OverlapQuery<'file, D> {
    /// The spoken content of the region `opening` begins, or `None` when
    /// the id names no opening of this file.
    #[must_use]
    pub fn region_content(&self, opening: OpeningId) -> Option<RegionContent<'file>> {
        let begin = self.opening_facts(opening)?;
        let closing = self.region_of(opening)?.closing_facts();
        let extent = match closing {
            Some(_) => RegionExtent::ClosingMark,
            None => RegionExtent::UtteranceEnd,
        };
        let turns = Turns {
            start: begin.place(),
            end: closing.map(PointFacts::place),
        };
        let first = turns.start.0;
        let last = turns.end.map_or(first, |(utterance, _)| utterance);
        let mut items = Vec::new();
        let mut phase = Phase::Before;
        let utterances = self
            .file()
            .utterances()
            .enumerate()
            .skip(first.raw())
            .take(last.raw() - first.raw() + 1);
        for (ordinal, utterance) in utterances {
            // A region is one speaker's; another speaker's line between its
            // marks is not part of it.
            if utterance.main.speaker != *begin.speaker() {
                continue;
            }
            let ordinal = UtteranceIdx::new(ordinal);
            walk_utterance(utterance, &mut |walked| match walked {
                Walked::Point(within, _) => phase = turns.step(phase, (ordinal, within)),
                Walked::Word(word) => {
                    // A word holding either mark belongs to the region.
                    let mut touched = phase == Phase::Inside;
                    for (within, _) in word.points() {
                        phase = turns.step(phase, (ordinal, within));
                        touched |= phase == Phase::Inside;
                    }
                    if touched {
                        items.push(RegionItem::Word(word.word()));
                    }
                }
                Walked::Event(event) => {
                    if phase == Phase::Inside {
                        items.push(RegionItem::Event(event));
                    }
                }
                Walked::OtherSpokenEvent(event) => {
                    if phase == Phase::Inside {
                        items.push(RegionItem::OtherSpokenEvent(event));
                    }
                }
                // Region content is words and sound events; feature and
                // nonvocal markers belong to the point-segment reader.
                Walked::LongFeatureBegin(_)
                | Walked::LongFeatureEnd(_)
                | Walked::NonvocalBegin(_)
                | Walked::NonvocalEnd(_)
                | Walked::NonvocalSimple(_)
                | Walked::Silent => {}
            });
        }
        Some(RegionContent { extent, items })
    }
}
