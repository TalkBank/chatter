//! Each overlap index has one live source turn. Reuse retires the older turn.

use std::collections::{HashMap, hash_map::Entry};

use super::super::DocumentOrder;
use super::super::turns::{TurnId, TurnTimeline};
use super::{BottomId, BottomOpening, Decision, PairingEvidence, TopId, TopOpening, TopState};
use super::{Unpaired, UnresolvedTop};
use crate::model::{NonEmptyVec, OverlapIndex, SpeakerCode};

pub(super) struct IndexedMatching<'a, 'file> {
    tops: &'a [TopOpening],
    timeline: &'a TurnTimeline<'file>,
    next_top: usize,
    active: HashMap<OverlapIndex, IndexedTurn<'a>>,
}

struct IndexedTurn<'a> {
    turn: TurnId,
    speaker: &'a SpeakerCode,
    tops: NonEmptyVec<TopId>,
    first_other: Option<BottomId>,
    last_own: Option<BottomSite>,
}

#[derive(Clone, Copy)]
struct BottomSite {
    bottom: BottomId,
    order: DocumentOrder,
}

impl<'a> IndexedTurn<'a> {
    fn new(turn: TurnId, speaker: &'a SpeakerCode, top: TopId) -> Self {
        Self {
            turn,
            speaker,
            tops: NonEmptyVec::new(top, []),
            first_other: None,
            last_own: None,
        }
    }

    fn answer(
        &mut self,
        index: OverlapIndex,
        bottom: BottomSite,
        speaker: &SpeakerCode,
        floor: Option<TopId>,
    ) -> Decision {
        if self.speaker == speaker {
            self.last_own = Some(bottom);
            return Decision::Unpaired(Unpaired::SameSpeaker(*self.tops.last()));
        }
        self.first_other.get_or_insert(bottom.bottom);
        let siblings = self.tops.as_slice();
        let first_available = floor.map_or(0, |floor| {
            siblings.partition_point(|candidate| *candidate <= floor)
        });
        match siblings.get(first_available) {
            Some(&top) => Decision::Settled(top, PairingEvidence::Indexed(index)),
            None => Decision::Unpaired(Unpaired::Repeated(*self.tops.last())),
        }
    }

    /// Record only evidence this turn actually observed before retirement.
    /// An unanswered sibling can cite its turn's other-speaker answer.
    /// The same-speaker witness must follow the particular sibling.
    fn retire(self, tops: &[TopOpening], states: &mut [TopState<'_>]) {
        for top in self.tops {
            states[top.0].unbound = self
                .first_other
                .map(|contested| UnresolvedTop::Ambiguous { contested })
                .or_else(|| {
                    self.last_own
                        .filter(|own| own.order > tops[top.0].facts().order())
                        .map(|own| UnresolvedTop::SameSpeaker { own: own.bottom })
                });
        }
    }
}

impl<'a, 'file> IndexedMatching<'a, 'file> {
    pub(super) fn new(tops: &'a [TopOpening], timeline: &'a TurnTimeline<'file>) -> Self {
        Self {
            tops,
            timeline,
            next_top: 0,
            active: HashMap::new(),
        }
    }

    pub(super) fn decide(
        &mut self,
        id: BottomId,
        bottom: &BottomOpening,
        index: OverlapIndex,
        floor: Option<TopId>,
        states: &mut [TopState<'_>],
    ) -> Decision {
        let facts = bottom.facts();
        // The arena is already in source order. Advance past each earlier
        // top once, regardless of how many utterances separate it from an answer.
        while let Some(top) = self.tops.get(self.next_top)
            && top.facts().order() < facts.order()
        {
            let id = TopId(self.next_top);
            self.next_top += 1;
            let top = top.facts();
            let Some(index) = top.index() else {
                continue;
            };
            let turn = self.timeline.rows()[self.timeline.offset_of(top.utterance())].turn;
            match self.active.entry(index) {
                Entry::Occupied(mut live) if live.get().turn == turn => {
                    live.get_mut().tops.push(id);
                }
                Entry::Occupied(mut live) => {
                    live.insert(IndexedTurn::new(turn, top.speaker(), id))
                        .retire(self.tops, states);
                }
                Entry::Vacant(slot) => {
                    slot.insert(IndexedTurn::new(turn, top.speaker(), id));
                }
            }
        }

        match self.active.get_mut(&index) {
            Some(live) => live.answer(
                index,
                BottomSite {
                    bottom: id,
                    order: facts.order(),
                },
                facts.speaker(),
                floor,
            ),
            None => Decision::Unpaired(Unpaired::NoPartner),
        }
    }

    pub(super) fn finish(self, states: &mut [TopState<'_>]) {
        for live in self.active.into_values() {
            live.retire(self.tops, states);
        }
    }
}
