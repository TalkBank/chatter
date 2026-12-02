//! Collect CA overlap points in document order as utterances are observed.
//!
//! The walk is the shared content walker with no tier domain, so retraced
//! material is included: a point is a fact about the transcript, not about
//! one dependent tier's alignment. Inside a word, points are taken in the
//! word's own content order (`butt⌈er⌉` gives `⌈` then `⌉`). A replaced word
//! contributes its spoken word, never the editorial replacement.

// Every match here is exhaustive over the walker's items and the point kinds,
// so a new content variant is a compile error rather than a silently skipped
// point.
#![deny(clippy::wildcard_enum_match_arm)]

use std::collections::HashMap;

use super::{
    BottomEnd, BottomId, BottomOpening, DocumentOrder, FileOverlaps, PointFacts, PointWithin,
    ProposalMark, TopEnd, TopId, TopOpening,
};
use crate::Location;
use crate::alignment::helpers::{ContentItem, walk_content};
use crate::indices::UtteranceIdx;
use crate::model::{
    BulletState, ChatFile, Event, OtherSpokenEvent, OverlapIndex, OverlapPoint, OverlapPointKind,
    SpeakerCode, Utterance, Word, WordContent, WrittenTiming,
};

/// One overlap point as the closing phase reads it, in document order. The
/// openings live in the arenas and are referred to by id.
#[derive(Debug)]
pub(super) enum PointEvent {
    /// A `⌈`.
    TopBegin(TopId),
    /// A `⌊`.
    BottomBegin(BottomId),
    /// A `⌉`.
    TopEnd(TopEnd),
    /// A `⌋`.
    BottomEnd(BottomEnd),
}

/// Opens and closes collected from successive utterances of one transcript.
#[derive(Debug, Default)]
pub(super) struct PointsCollected {
    /// Top openings, in document order; a [`TopId`] is a position here.
    pub(super) tops: Vec<TopOpening>,
    /// Bottom openings, in document order; a [`BottomId`] is a position here.
    pub(super) bottoms: Vec<BottomOpening>,
    /// Every point, in document order.
    pub(super) events: Vec<PointEvent>,
}

/// What every point of one utterance shares.
struct UtteranceContext<'a> {
    utterance: UtteranceIdx,
    speaker: &'a SpeakerCode,
    location: Location,
    timing: Option<WrittenTiming>,
}

/// The marks proposals number, by their place in document order: each
/// point's proposed index and which proposal's mark it is. The pairing
/// query's way to collect a file as if the indices were written.
pub(super) type ProposedMarks = HashMap<DocumentOrder, ProposedPoint>;

/// A relation collected as if proposed marks were written, held with those
/// marks. [`ProposedRelation::collect`] is its only constructor, so the
/// relation is always the one collected from the marks beside it, and a
/// finding's point can be looked up among the marks that produced it.
#[derive(Debug)]
pub(super) struct ProposedRelation {
    overlaps: FileOverlaps,
    marks: ProposedMarks,
}

impl ProposedRelation {
    /// Collect and pair `file` with `marks` written in, keeping the marks.
    pub(super) fn collect(file: &ChatFile, marks: ProposedMarks) -> Self {
        Self {
            overlaps: FileOverlaps::with_marks(file, &marks),
            marks,
        }
    }

    /// The relation the file would have.
    pub(super) const fn overlaps(&self) -> &FileOverlaps {
        &self.overlaps
    }

    /// Give the relation back, dropping the marks.
    pub(super) fn into_overlaps(self) -> FileOverlaps {
        self.overlaps
    }

    /// The proposal mark at `point`, or `None` when no proposal numbered it.
    pub(super) fn mark_at(&self, point: DocumentOrder) -> Option<ProposalMark> {
        self.marks.get(&point).map(|proposed| proposed.mark)
    }
}

/// One point a proposal numbers: the index written on it, and which mark of
/// which proposal it is. The pairing writes the index; the mark stays with
/// the answer, so a finding on this point names its proposal.
#[derive(Clone, Copy, Debug)]
pub(super) struct ProposedPoint {
    /// The index the point carries in the answer.
    pub(super) index: OverlapIndex,
    /// The proposal's mark this point is.
    pub(super) mark: ProposalMark,
}

/// One step of the walk every overlap reader shares: the collection here
/// and the region reader ([`super::region`]). The walk numbers each point
/// within its utterance as it yields it, so a point's [`PointWithin`] means
/// the same to both and neither counts.
pub(super) enum Walked<'u> {
    /// A point standing as a content item of its own.
    Point(PointWithin, &'u OverlapPoint),
    /// A spoken word with its points, if any, numbered. A replaced word
    /// yields its spoken word, never the editorial replacement.
    Word(NumberedWord<'u>),
    /// A sound event (`&=laughs`).
    Event(&'u Event),
    /// Another speaker's interjected word (`&*SPK:word`).
    OtherSpokenEvent(&'u OtherSpokenEvent),
    /// Content that carries no point and is neither a word nor an event.
    Silent,
}

/// A word as the walk yields it: the word and the number its first point,
/// if any, has within the utterance. Made only by [`walk_utterance`].
pub(super) struct NumberedWord<'u> {
    word: &'u Word,
    first: PointWithin,
}

impl<'u> NumberedWord<'u> {
    /// The word.
    pub(super) const fn word(&self) -> &'u Word {
        self.word
    }

    /// The points inside the word, in its content order, each with its
    /// number within the utterance.
    pub(super) fn points(&self) -> impl Iterator<Item = (PointWithin, &'u OverlapPoint)> {
        let first = self.first.0;
        word_points(self.word)
            .enumerate()
            .map(move |(offset, point)| (PointWithin(first + offset), point))
    }
}

/// The next number a point of the utterance being walked gets.
struct Numbering(usize);

impl Numbering {
    /// Number one point standing on its own.
    const fn point(&mut self) -> PointWithin {
        let within = PointWithin(self.0);
        self.0 += 1;
        within
    }

    /// Number a word's points, which follow one another from `first`.
    fn word<'u>(&mut self, word: &'u Word) -> Walked<'u> {
        let first = PointWithin(self.0);
        self.0 += word_points(word).count();
        Walked::Word(NumberedWord { word, first })
    }
}

/// Walk one utterance's main-tier content in document order, numbering its
/// points within the utterance: the one place the numbering is kept.
pub(super) fn walk_utterance<'u>(utterance: &'u Utterance, f: &mut impl FnMut(Walked<'u>)) {
    let mut numbering = Numbering(0);
    walk_content(&utterance.main.content.content, None, &mut |item| {
        let walked = match item {
            ContentItem::OverlapPoint(point) => Walked::Point(numbering.point(), point),
            ContentItem::Word(spoken) => numbering.word(spoken),
            ContentItem::ReplacedWord(replaced) => numbering.word(&replaced.word),
            ContentItem::Event(event) => Walked::Event(event),
            ContentItem::OtherSpokenEvent(event) => Walked::OtherSpokenEvent(event),
            ContentItem::Separator(_)
            | ContentItem::Pause(_)
            | ContentItem::Action(_)
            | ContentItem::Freecode(_)
            | ContentItem::OrphanAnnotation(_)
            | ContentItem::Unreadable(_)
            | ContentItem::InternalBullet(_)
            | ContentItem::LongFeatureBegin(_)
            | ContentItem::LongFeatureEnd(_)
            | ContentItem::UnderlineBegin(_)
            | ContentItem::UnderlineEnd(_)
            | ContentItem::NonvocalBegin(_)
            | ContentItem::NonvocalEnd(_)
            | ContentItem::NonvocalSimple(_) => Walked::Silent,
        };
        f(walked);
    });
}

/// The points inside one word, in its content order.
fn word_points(word: &Word) -> impl Iterator<Item = &OverlapPoint> {
    word.content().iter().filter_map(|content| {
        if let WordContent::OverlapPoint(point) = content {
            Some(point)
        } else {
            None
        }
    })
}

impl PointsCollected {
    /// Observe the points belonging to this utterance, giving an unindexed
    /// point the index `proposed` holds for its place, as if it were written.
    pub(super) fn record_utterance(
        &mut self,
        ordinal: UtteranceIdx,
        utterance: &Utterance,
        proposed: &ProposedMarks,
    ) {
        let main = &utterance.main;
        let context = UtteranceContext {
            utterance: ordinal,
            speaker: &main.speaker,
            location: main.location,
            // A final bullet times the whole tier. An internal bullet only
            // times part of it and cannot supply whole-utterance evidence.
            timing: main
                .content
                .bullet
                .as_ref()
                .and_then(BulletState::as_parsed)
                .map(|bullet| bullet.timing),
        };
        walk_utterance(utterance, &mut |walked| match walked {
            Walked::Point(within, point) => self.record(&context, within, point, proposed),
            Walked::Word(word) => {
                for (within, point) in word.points() {
                    self.record(&context, within, point, proposed);
                }
            }
            Walked::Event(_) | Walked::OtherSpokenEvent(_) | Walked::Silent => {}
        });
    }

    /// Admit one point into its arena (openings) and the event sequence.
    fn record(
        &mut self,
        context: &UtteranceContext<'_>,
        within: PointWithin,
        point: &OverlapPoint,
        proposed: &ProposedMarks,
    ) {
        let order = DocumentOrder(self.events.len());
        let facts = PointFacts {
            order,
            utterance: context.utterance,
            within,
            speaker: context.speaker.clone(),
            // A proposal only ever numbers an unindexed point (proposal
            // admission refuses an indexed one), so a written index wins.
            index: point
                .index
                .or_else(|| proposed.get(&order).map(|point| point.index)),
            location: point.location,
            utterance_location: context.location,
            utterance_timing: context.timing,
        };
        let event = match point.kind {
            OverlapPointKind::TopOverlapBegin => {
                let id = TopId(self.tops.len());
                self.tops.push(TopOpening(facts));
                PointEvent::TopBegin(id)
            }
            OverlapPointKind::BottomOverlapBegin => {
                let id = BottomId(self.bottoms.len());
                self.bottoms.push(BottomOpening(facts));
                PointEvent::BottomBegin(id)
            }
            OverlapPointKind::TopOverlapEnd => PointEvent::TopEnd(TopEnd(facts)),
            OverlapPointKind::BottomOverlapEnd => PointEvent::BottomEnd(BottomEnd(facts)),
        };
        self.events.push(event);
    }
}
