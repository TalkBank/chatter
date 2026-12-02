//! Observe one file's overlap points and the turns that can participate.
//!
//! A turn is a maximal run of one speaker's consecutive utterances. Pairing
//! uses the whole turn, so a bottom may answer a top several utterances earlier.

use std::collections::HashMap;
use std::ops::Range;

use super::DocumentOrder;
use super::collect::{PointEvent, PointsCollected};
use crate::indices::UtteranceIdx;
use crate::model::{ChatFile, NonEmptyVec, OverlapIndex, SpeakerCode};

/// Ordinal of a speaker turn within the retained timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct TurnId(usize);

/// A bottom can look back through an earlier turn of its own speaker when the
/// earlier utterance carries a bottom mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BottomMarks {
    Carried,
    Absent,
}

#[derive(Debug)]
pub(super) struct GroupedUtterance<'file> {
    pub(super) speaker: &'file SpeakerCode,
    pub(super) turn: TurnId,
    pub(super) bottom_marks: BottomMarks,
    /// This utterance's openings within the collected tops.
    pub(super) tops: Range<usize>,
}

/// Rows start at the first overlap point. Earlier utterances cannot supply
/// a top or interrupt a search for one, so no row is needed for them.
#[derive(Debug)]
pub(super) struct TurnTimeline<'file> {
    first: UtteranceIdx,
    rows: NonEmptyVec<GroupedUtterance<'file>>,
}

impl<'file> TurnTimeline<'file> {
    /// Translate the absolute utterance of a collected point.
    pub(super) fn offset_of(&self, ordinal: UtteranceIdx) -> usize {
        ordinal.raw() - self.first.raw()
    }

    pub(super) fn rows(&self) -> &[GroupedUtterance<'file>] {
        self.rows.as_slice()
    }
}

/// Points and their turn timeline come from the same source traversal.
#[derive(Debug)]
pub(super) struct TurnsGrouped<'file> {
    points: PointsCollected,
    timeline: TurnTimeline<'file>,
}

impl<'file> TurnsGrouped<'file> {
    /// No point, no timeline allocation. Once started, retain each following
    /// utterance because a same-speaker turn without bottom marks can bound
    /// how far a later answer reaches back.
    pub(super) fn collect(file: &'file ChatFile) -> Option<Self> {
        let mut points = PointsCollected::default();
        let mut timeline: Option<TurnTimeline<'_>> = None;
        for (ordinal, utterance) in file.utterances().enumerate() {
            let ordinal = UtteranceIdx::new(ordinal);
            let first_event = points.events.len();
            let first_top = points.tops.len();
            points.record_utterance(ordinal, utterance);
            let events = &points.events[first_event..];
            if timeline.is_none() && events.is_empty() {
                continue;
            }

            let speaker = &utterance.main.speaker;
            let bottom_marks = if events
                .iter()
                .any(|event| matches!(event, PointEvent::BottomBegin(_) | PointEvent::BottomEnd(_)))
            {
                BottomMarks::Carried
            } else {
                BottomMarks::Absent
            };
            let turn = match timeline.as_ref().map(|timeline| timeline.rows.last()) {
                Some(previous) if previous.speaker == speaker => previous.turn,
                Some(previous) => TurnId(previous.turn.0 + 1),
                None => TurnId(0),
            };
            let row = GroupedUtterance {
                speaker,
                turn,
                bottom_marks,
                tops: first_top..points.tops.len(),
            };
            match &mut timeline {
                Some(timeline) => timeline.rows.push(row),
                None => {
                    timeline = Some(TurnTimeline {
                        first: ordinal,
                        rows: NonEmptyVec::new(row, []),
                    })
                }
            }
        }
        timeline.map(|timeline| Self { points, timeline })
    }

    /// Write proposed indices into the collected points before pairing.
    pub(super) fn reindex(&mut self, indices: &HashMap<DocumentOrder, OverlapIndex>) {
        self.points.reindex(indices);
    }

    pub(super) fn into_parts(self) -> (PointsCollected, TurnTimeline<'file>) {
        (self.points, self.timeline)
    }
}
