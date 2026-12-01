//! Closing marks: which end closes which region, per speaker.
//!
//! Regions are tracked per speaker across all of that speaker's utterances,
//! since an overlap region may continue onto the speaker's next line. An end
//! closes the speaker's open region with the same side and index. A
//! second opening of the same side and index before any end leaves the
//! earlier one onset-only. Whatever is still open at the end of the file is
//! onset-only, which is legal.
//!
//! Each speaker keeps separate top and bottom indexes, so an end can only ever close a
//! region of its own side: a `⌉` closing a `⌊` region has no representation.

use std::collections::HashMap;

use super::collect::PointEvent;
use super::{
    BottomId, BottomOpening, ClosedRegion, Closing, DocumentOrder, EndFault, OpeningId, Region,
    RequiredCloseIndex, StrayEnd, TopId, TopOpening,
};
use crate::model::{OverlapIndex, SpeakerCode};

/// Live openings of one speaker and side. A bare opening owns its own
/// slot. A numbered opening is addressed by its exact source index.
struct OpenRegions<Id> {
    bare: Option<Id>,
    numbered: HashMap<OverlapIndex, Id>,
}

impl<Id> Default for OpenRegions<Id> {
    fn default() -> Self {
        Self {
            bare: None,
            numbered: HashMap::new(),
        }
    }
}

impl<Id: Copy> OpenRegions<Id> {
    fn reopen(&mut self, index: Option<OverlapIndex>, id: Id) -> Option<Id> {
        match index {
            Some(index) => self.numbered.insert(index, id),
            None => self.bare.replace(id),
        }
    }

    fn take(&mut self, index: Option<OverlapIndex>) -> Option<Id> {
        match index {
            Some(index) => self.numbered.remove(&index),
            None => self.bare.take(),
        }
    }

    fn get(&self, index: Option<OverlapIndex>) -> Option<Id> {
        match index {
            Some(index) => self.numbered.get(&index).copied(),
            None => self.bare,
        }
    }

    fn required_index(&self, opening: impl FnOnce(Id) -> OpeningId) -> Option<RequiredCloseIndex> {
        let mut candidates = self.numbered.iter();
        let (&index, &id) = candidates.next()?;
        Some(if candidates.next().is_none() {
            RequiredCloseIndex::Unique {
                open: opening(id),
                index,
            }
        } else {
            RequiredCloseIndex::Ambiguous
        })
    }

    fn into_openings(self) -> impl Iterator<Item = Id> {
        self.bare.into_iter().chain(self.numbered.into_values())
    }
}

/// One speaker's open regions, indexed separately for the two sides.
#[derive(Default)]
struct SpeakerOpen {
    tops: OpenRegions<TopId>,
    bottoms: OpenRegions<BottomId>,
}

/// Close every region of the file. Regions come back in document order of
/// their openings; stray ends in document order.
pub(super) fn close(
    events: Vec<PointEvent>,
    tops: &[TopOpening],
    bottoms: &[BottomOpening],
) -> (Vec<Region>, Vec<StrayEnd>) {
    let mut open: HashMap<&SpeakerCode, SpeakerOpen> = HashMap::new();
    let mut regions: Vec<Region> = Vec::new();
    let mut stray_ends: Vec<StrayEnd> = Vec::new();
    for event in events {
        match event {
            PointEvent::TopBegin(id) => {
                let facts = tops[id.0].facts();
                let side = &mut open.entry(&facts.speaker).or_default().tops;
                if let Some(earlier) = side.reopen(facts.index, id) {
                    regions.push(Region::OnsetOnly(OpeningId::Top(earlier)));
                }
            }
            PointEvent::BottomBegin(id) => {
                let facts = bottoms[id.0].facts();
                let side = &mut open.entry(&facts.speaker).or_default().bottoms;
                if let Some(earlier) = side.reopen(facts.index, id) {
                    regions.push(Region::OnsetOnly(OpeningId::Bottom(earlier)));
                }
            }
            PointEvent::TopEnd(end) => {
                let facts = end.facts();
                let result =
                    open.get_mut(&facts.speaker)
                        .map_or(Err(EndFault::NoOpenRegion), |state| {
                            select_end(
                                &mut state.tops,
                                &state.bottoms,
                                facts.index,
                                OpeningId::Top,
                                OpeningId::Bottom,
                            )
                        });
                match result {
                    Ok(begin) => regions.push(Region::Closed(ClosedRegion::Top { begin, end })),
                    Err(fault) => stray_ends.push(StrayEnd {
                        end: Closing::Top(end),
                        fault,
                    }),
                }
            }
            PointEvent::BottomEnd(end) => {
                let facts = end.facts();
                let result =
                    open.get_mut(&facts.speaker)
                        .map_or(Err(EndFault::NoOpenRegion), |state| {
                            select_end(
                                &mut state.bottoms,
                                &state.tops,
                                facts.index,
                                OpeningId::Bottom,
                                OpeningId::Top,
                            )
                        });
                match result {
                    Ok(begin) => regions.push(Region::Closed(ClosedRegion::Bottom { begin, end })),
                    Err(fault) => stray_ends.push(StrayEnd {
                        end: Closing::Bottom(end),
                        fault,
                    }),
                }
            }
        }
    }
    for still_open in open.into_values() {
        regions.extend(
            still_open
                .tops
                .into_openings()
                .map(|id| Region::OnsetOnly(OpeningId::Top(id))),
        );
        regions.extend(
            still_open
                .bottoms
                .into_openings()
                .map(|id| Region::OnsetOnly(OpeningId::Bottom(id))),
        );
    }
    regions.sort_by_key(|region| opening_order(region, tops, bottoms));
    (regions, stray_ends)
}

/// Consume an exact match, or retain the live openings and explain the refusal.
fn select_end<Own: Copy + Ord, Other: Copy>(
    own: &mut OpenRegions<Own>,
    other: &OpenRegions<Other>,
    index: Option<OverlapIndex>,
    own_id: impl Fn(Own) -> OpeningId,
    other_id: impl Fn(Other) -> OpeningId,
) -> Result<Own, EndFault> {
    if let Some(open) = own.take(index) {
        return Ok(open);
    }
    if index.is_none()
        && let Some(required) = own.required_index(&own_id)
    {
        return Err(EndFault::MissingIndex(required));
    }
    if let Some(open) = other.get(index) {
        return Err(EndFault::WrongSide {
            open: other_id(open),
        });
    }
    // Arena ids are assigned in document order within their side. Only a
    // rejected end needs to inspect other numbers for its diagnostic.
    match own.numbered.values().copied().chain(own.bare).max() {
        Some(open) => Err(EndFault::WrongIndex { open: own_id(open) }),
        None => Err(EndFault::NoOpenRegion),
    }
}

/// Document position of a region's opening, for ordering regions.
const fn opening_order(
    region: &Region,
    tops: &[TopOpening],
    bottoms: &[BottomOpening],
) -> DocumentOrder {
    let opening = match region {
        Region::Closed(ClosedRegion::Top { begin, .. }) => OpeningId::Top(*begin),
        Region::Closed(ClosedRegion::Bottom { begin, .. }) => OpeningId::Bottom(*begin),
        Region::OnsetOnly(opening) => *opening,
    };
    match opening {
        OpeningId::Top(TopId(position)) => tops[position].facts().order,
        OpeningId::Bottom(BottomId(position)) => bottoms[position].facts().order,
    }
}
