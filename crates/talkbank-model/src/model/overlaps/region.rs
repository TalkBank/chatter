//! The spoken content of one overlap region, in Chatter's own reading.
//!
//! A converter checking its overlap regions against its source compares
//! words, not CHAT text: slicing text between two glyphs re-derives where a
//! word starts, what a replacement contributes and what counts as spoken.
//! The region reader walks the model with the same walk the relation's
//! collection uses ([`walk_utterance`]), counting points the same way, so the
//! opening and closing marks it starts and stops at are the ones the
//! relation names.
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

use super::collect::{Walked, walk_utterance, word_points};
use super::{ClosedRegion, OpeningId, OverlapQuery, PointFacts, Region};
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

/// A mark the walk must find: its utterance and its place among that
/// utterance's points.
#[derive(Clone, Copy)]
struct Mark {
    utterance: usize,
    within: usize,
}

impl Mark {
    const fn of(facts: &PointFacts) -> Self {
        Self {
            utterance: facts.utterance.raw(),
            within: facts.within.0,
        }
    }
}

impl<'file> OverlapQuery<'file> {
    /// The spoken content of the region `opening` begins, or `None` when
    /// the id names no opening of this file.
    #[must_use]
    pub fn region_content(&self, opening: OpeningId) -> Option<RegionContent<'file>> {
        let begin = self.opening_facts(opening)?;
        let (end, extent) = match self.region_of(opening)? {
            Region::Closed(ClosedRegion::Top { end, .. }) => {
                (Some(Mark::of(end.facts())), RegionExtent::ClosingMark)
            }
            Region::Closed(ClosedRegion::Bottom { end, .. }) => {
                (Some(Mark::of(end.facts())), RegionExtent::ClosingMark)
            }
            Region::OnsetOnly(_) => (None, RegionExtent::UtteranceEnd),
        };
        let start = Mark::of(begin);
        let last = end.map_or(start.utterance, |end| end.utterance);
        let mut items = Vec::new();
        let mut active = false;
        let utterances = self
            .file()
            .utterances()
            .enumerate()
            .skip(start.utterance)
            .take(last - start.utterance + 1);
        for (ordinal, utterance) in utterances {
            // A region is one speaker's; another speaker's line between its
            // marks is not part of it.
            if utterance.main.speaker != *begin.speaker() {
                continue;
            }
            let mut within = 0;
            // Step past one point: open at the opening mark, close at the end.
            let mut step = |active: &mut bool| {
                let here = Mark {
                    utterance: ordinal,
                    within,
                };
                within += 1;
                if here.utterance == start.utterance && here.within == start.within {
                    *active = true;
                }
                if end
                    .is_some_and(|end| here.utterance == end.utterance && here.within == end.within)
                {
                    *active = false;
                }
            };
            walk_utterance(utterance, &mut |walked| match walked {
                Walked::Point(_) => step(&mut active),
                Walked::Word(word) => {
                    let mut touched = active;
                    for _ in word_points(word) {
                        step(&mut active);
                        touched |= active;
                    }
                    if touched {
                        items.push(RegionItem::Word(word));
                    }
                }
                Walked::Event(event) => {
                    if active {
                        items.push(RegionItem::Event(event));
                    }
                }
                Walked::OtherSpokenEvent(event) => {
                    if active {
                        items.push(RegionItem::OtherSpokenEvent(event));
                    }
                }
                Walked::Silent => {}
            });
        }
        Some(RegionContent { extent, items })
    }
}
