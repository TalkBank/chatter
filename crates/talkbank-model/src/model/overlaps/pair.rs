//! Pair openings and close regions, consuming [`TurnsGrouped`].
//!
//! Bottoms are decided in document order, each against the state the earlier
//! bottoms left: which speakers already answered each top, and which top each
//! speaker last answered with each index. Tops are classified afterwards,
//! from what was bound to them.

use std::collections::HashMap;

mod indexed;

use super::closings;
use super::collect::PointsCollected;
use super::turns::{BottomMarks, TurnId, TurnTimeline, TurnsGrouped};
use super::{
    AtLeastTwo, Bottom, BottomId, BottomOpening, BottomStatus, FileOverlaps, OVERLAP_HORIZON,
    OVERLAP_REACH, OverlapSet, PairingEvidence, PreferenceRule, ProposedAnswer, SettledAnswer,
    StrictRule, Top, TopId, TopOpening, TopStatus, UnresolvedBottom, UnresolvedTop,
};
use crate::model::{NonEmptyVec, OverlapIndex, SpeakerCode};

/// Build the relation from grouped utterances: the third and last phase.
pub(super) fn pair(grouped: TurnsGrouped<'_>) -> FileOverlaps {
    let (points, timeline) = grouped.into_parts();
    let PointsCollected {
        tops,
        bottoms,
        events,
    } = points;
    let (regions, stray_ends) = closings::close(events, &tops, &bottoms);

    let mut matching = Matching::new(&tops, &timeline);
    let mut indexed = indexed::IndexedMatching::new(&tops, &timeline);
    let mut bottom_statuses: Vec<BottomStatus> = Vec::with_capacity(bottoms.len());
    for (position, bottom) in bottoms.iter().enumerate() {
        let id = BottomId(position);
        let decision = match bottom.facts().index() {
            Some(index) => {
                let floor = matching.last_answered(bottom.facts().speaker(), Some(index));
                indexed.decide(id, bottom, index, floor, &mut matching.states)
            }
            None => matching.decide_unindexed(id, bottom),
        };
        let status = match decision {
            Decision::Settled(top, evidence) => {
                matching.bind(
                    top,
                    bottom,
                    Binding::Settled(SettledAnswer {
                        bottom: id,
                        evidence,
                    }),
                );
                BottomStatus::Settled { top, evidence }
            }
            Decision::Proposed(top, preference) => {
                matching.bind(
                    top,
                    bottom,
                    Binding::Proposed(ProposedAnswer {
                        bottom: id,
                        preference,
                    }),
                );
                BottomStatus::Proposed { top, preference }
            }
            Decision::Ambiguous(candidates) => {
                // Proceed with the nearest candidate, tentatively, so later
                // bottoms see the state INDENT's sequential matcher would.
                matching.bind(*candidates.first(), bottom, Binding::Tentative(id));
                BottomStatus::Unresolved(UnresolvedBottom::Ambiguous { candidates })
            }
            Decision::Unpaired(unpaired) => BottomStatus::Unresolved(unpaired.into()),
        };
        bottom_statuses.push(status);
    }

    indexed.finish(&mut matching.states);
    let top_statuses: Vec<TopStatus> = (0..tops.len())
        .map(|position| matching.status_of(TopId(position), &bottoms))
        .collect();

    FileOverlaps {
        tops: tops
            .into_iter()
            .zip(top_statuses)
            .map(|(opening, status)| Top { opening, status })
            .collect(),
        bottoms: bottoms
            .into_iter()
            .zip(bottom_statuses)
            .map(|(opening, status)| Bottom { opening, status })
            .collect(),
        regions,
        stray_ends,
    }
}

/// One binding of a bottom to a top, as the top records it.
#[derive(Clone, Copy)]
enum Binding {
    Settled(SettledAnswer),
    Proposed(ProposedAnswer),
    /// An ambiguous bottom proceeding with its nearest candidate.
    Tentative(BottomId),
}

/// Everything the matching knows about one top: one record per top, so no
/// two collections indexed by top can drift apart.
#[derive(Default)]
struct TopState<'a> {
    /// The speakers whose unnumbered bottoms are bound to it.
    answered_by: Vec<&'a SpeakerCode>,
    settled: Vec<SettledAnswer>,
    proposed: Vec<ProposedAnswer>,
    /// The first ambiguous bottom that proceeded with this top.
    tentative: Option<BottomId>,
    /// Evidence explaining an unbound top, recorded during bottom matching.
    unbound: Option<UnresolvedTop>,
}

/// The outcome of one bottom's look-back.
enum Decision {
    Settled(TopId, PairingEvidence),
    Proposed(TopId, PreferenceRule),
    /// The candidates, nearest first; the matching proceeds with the first.
    Ambiguous(AtLeastTwo<TopId>),
    Unpaired(Unpaired),
}

/// A bottom with no candidate at all, by the strongest reason found.
enum Unpaired {
    NoPartner,
    Repeated(TopId),
    SameSpeaker(TopId),
    OutOfReach(TopId),
}

impl From<Unpaired> for UnresolvedBottom {
    fn from(unpaired: Unpaired) -> Self {
        match unpaired {
            Unpaired::NoPartner => Self::NoPartner,
            Unpaired::Repeated(already) => Self::Repeated { already },
            Unpaired::SameSpeaker(own) => Self::SameSpeaker { own },
            Unpaired::OutOfReach(nearest) => Self::OutOfReach { nearest },
        }
    }
}

/// The matching state the bottoms build up in document order.
struct Matching<'a, 'file> {
    tops: &'a [TopOpening],
    timeline: &'a TurnTimeline<'file>,
    /// Per top, what the bottoms bound to it or contested it.
    states: Vec<TopState<'a>>,
    /// Per speaker and index, the last top that speaker's bottoms were bound
    /// to: a speaker answers tops in document order, so nothing before it is
    /// in reach.
    last_answered: HashMap<&'a SpeakerCode, HashMap<Option<OverlapIndex>, TopId>>,
}

impl<'a, 'file> Matching<'a, 'file> {
    fn new(tops: &'a [TopOpening], timeline: &'a TurnTimeline<'file>) -> Self {
        Self {
            tops,
            timeline,
            states: tops.iter().map(|_| TopState::default()).collect(),
            last_answered: HashMap::new(),
        }
    }

    /// Record that `bottom`'s speaker answers `top`, and how.
    fn bind(&mut self, top: TopId, bottom: &'a BottomOpening, binding: Binding) {
        let facts = bottom.facts();
        let speaker = facts.speaker();
        let state = &mut self.states[top.0];
        if facts.index.is_none() {
            state.answered_by.push(speaker);
        }
        match binding {
            Binding::Settled(answer) => state.settled.push(answer),
            Binding::Proposed(answer) => state.proposed.push(answer),
            Binding::Tentative(ambiguous) => {
                state.tentative.get_or_insert(ambiguous);
            }
        }
        self.last_answered
            .entry(speaker)
            .or_default()
            .insert(facts.index, top);
    }

    /// Whether no speaker has answered `top` yet.
    fn is_open(&self, top: TopId) -> bool {
        self.states[top.0].answered_by.is_empty()
    }

    fn last_answered(&self, speaker: &SpeakerCode, index: Option<OverlapIndex>) -> Option<TopId> {
        self.last_answered
            .get(speaker)
            .and_then(|by_index| by_index.get(&index))
            .copied()
    }

    /// A top's status: its best binding, or the unbound classification.
    fn status_of(&mut self, top: TopId, bottoms: &[BottomOpening]) -> TopStatus {
        let state = &mut self.states[top.0];
        let settled = std::mem::take(&mut state.settled);
        let proposed = std::mem::take(&mut state.proposed);
        let tentative = state.tentative;
        let unbound = state.unbound;
        match NonEmptyVec::try_from(settled) {
            Ok(answers) => TopStatus::Settled(OverlapSet { answers, proposed }),
            Err(_) => match NonEmptyVec::try_from(proposed) {
                Ok(proposed) => TopStatus::Proposed(proposed),
                Err(_) => TopStatus::Unresolved(match tentative {
                    Some(contested) => UnresolvedTop::Ambiguous { contested },
                    None => unbound.unwrap_or_else(|| {
                        if self.tops[top.0].facts().index().is_some() {
                            UnresolvedTop::NoPartner
                        } else {
                            self.classify_unbound_unindexed(top, bottoms)
                        }
                    }),
                }),
            },
        }
    }

    /// Decide one bottom against the current state.
    fn decide_unindexed(&mut self, id: BottomId, bottom: &BottomOpening) -> Decision {
        let facts = bottom.facts();
        let here = self.timeline.offset_of(facts.utterance);
        let rows = self.timeline.rows();
        let speaker = &facts.speaker;
        let floor = self.last_answered(speaker, None);
        let own_turn = rows[here].turn;

        // Candidate tops by source turn, nearest turn first. Each turn's
        // members are pushed while walking backwards, so they are held in
        // reverse document order: the earliest top is `last()`.
        let mut groups: Vec<(TurnId, NonEmptyVec<TopId>)> = Vec::new();
        // The evidence for each unpaired reason, nearest first.
        let mut already: Option<TopId> = None;
        let mut own: Option<TopId> = None;
        let mut beyond: Option<TopId> = None;
        let mut stopped = false;
        let mut unanswered: Vec<TopId> = Vec::new();

        for at in (here.saturating_sub(OVERLAP_HORIZON)..here).rev() {
            let source = &rows[at];
            let other = source.speaker != speaker;
            let in_reach = !stopped && here - at <= OVERLAP_REACH;
            if !in_reach && !groups.is_empty() {
                // Reach only shrinks as the look-back goes on, and the
                // evidence gathered past it matters only when no candidate
                // was found: the rest of the walk can change nothing.
                break;
            }
            unanswered.clear();
            let mut answered_here: Option<TopId> = None;
            for top in source.tops.clone().map(TopId) {
                if self.tops[top.0].facts().index.is_some() {
                    continue;
                }
                if self.states[top.0].answered_by.contains(&speaker) {
                    answered_here.get_or_insert(top);
                } else {
                    unanswered.push(top);
                }
            }
            if other && in_reach {
                already = already.or(answered_here);
            }
            if !in_reach {
                if other && let Some(&top) = unanswered.first() {
                    beyond.get_or_insert(top);
                    break;
                }
                continue;
            }
            if !other {
                own = own.or_else(|| unanswered.first().copied());
                // The bottom's current turn, and earlier own utterances
                // carrying bottom marks, do not stop the search.
                stopped = source.turn != own_turn && source.bottom_marks == BottomMarks::Absent;
                continue;
            }
            for &top in unanswered.iter().rev() {
                if floor.is_some_and(|floor| top <= floor) {
                    // Before the speaker's last answer: out of order.
                    beyond.get_or_insert(top);
                    continue;
                }
                match groups.last_mut() {
                    Some((turn, members)) if *turn == source.turn => members.push(top),
                    Some(_) | None => groups.push((source.turn, NonEmptyVec::new(top, []))),
                }
            }
        }

        let Some((_, nearest)) = groups.first() else {
            return Decision::Unpaired(match (already, own, beyond) {
                (Some(top), _, _) => Unpaired::Repeated(top),
                (None, Some(top), _) => Unpaired::SameSpeaker(top),
                (None, None, Some(top)) => Unpaired::OutOfReach(top),
                (None, None, None) => Unpaired::NoPartner,
            });
        };
        let first_open = |members: &NonEmptyVec<TopId>| {
            members.iter().rev().copied().find(|top| self.is_open(*top))
        };
        if let [(_, members)] = groups.as_slice() {
            let earliest = *members.last();
            return match first_open(members) {
                None => Decision::Settled(
                    earliest,
                    PairingEvidence::Rule(StrictRule::FurtherAnswerInSoleTurn),
                ),
                Some(top) if top == earliest => {
                    Decision::Settled(top, PairingEvidence::Rule(StrictRule::SoleTurnNextOpen))
                }
                Some(top) => Decision::Proposed(top, PreferenceRule::SkipAnsweredTop),
            };
        }
        let mut live = groups.iter().filter_map(|(_, members)| first_open(members));
        let Some(first) = live.next() else {
            return Decision::Proposed(*nearest.last(), PreferenceRule::FurtherAnswerToNearestTurn);
        };
        let Some(second) = live.next() else {
            return Decision::Proposed(first, PreferenceRule::OnlyTurnWithOpenTop);
        };
        let candidates = AtLeastTwo {
            first,
            second,
            rest: live.collect(),
        };
        for (_, members) in &groups {
            for top in members {
                self.states[top.0]
                    .unbound
                    .get_or_insert(UnresolvedTop::Ambiguous { contested: id });
            }
        }
        Decision::Ambiguous(candidates)
    }

    /// Why an unindexed top no bottom was bound to has no answer.
    ///
    /// Looks at unindexed bottoms in later utterances, up to the
    /// horizon: one from another speaker within reach means the top lost it
    /// (ambiguous); otherwise only own bottoms within reach is same-speaker;
    /// otherwise another speaker's bottom beyond reach is out of reach.
    fn classify_unbound_unindexed(&self, top: TopId, bottoms: &[BottomOpening]) -> UnresolvedTop {
        let facts = self.tops[top.0].facts();
        let at = facts.utterance.raw();
        let start = bottoms.partition_point(|bottom| bottom.facts().utterance.raw() <= at);
        let mut own: Option<BottomId> = None;
        let mut beyond: Option<BottomId> = None;
        for (position, bottom) in bottoms.iter().enumerate().skip(start) {
            let later = bottom.facts();
            let gap = later.utterance.raw() - at;
            if gap > OVERLAP_HORIZON {
                break;
            }
            if later.index.is_some() {
                continue;
            }
            let id = BottomId(position);
            match (later.speaker != facts.speaker, gap <= OVERLAP_REACH) {
                (true, true) => return UnresolvedTop::Ambiguous { contested: id },
                (false, true) => {
                    own.get_or_insert(id);
                }
                (true, false) => {
                    beyond.get_or_insert(id);
                }
                (false, false) => {}
            }
        }
        match (own, beyond) {
            (Some(own), _) => UnresolvedTop::SameSpeaker { own },
            (None, Some(nearest)) => UnresolvedTop::OutOfReach { nearest },
            (None, None) => UnresolvedTop::NoPartner,
        }
    }
}
