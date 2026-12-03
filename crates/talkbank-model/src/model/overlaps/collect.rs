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
use crate::alignment::helpers::{ContentItem, ContentItemMut, walk_content, walk_content_mut};
use crate::indices::UtteranceIdx;
use crate::model::{
    BulletState, ChatFile, Event, LongFeatureBegin, LongFeatureEnd, NonvocalBegin, NonvocalEnd,
    NonvocalSimple, OtherSpokenEvent, OverlapIndex, OverlapPoint, OverlapPointKind, SpeakerCode,
    Utterance, UtteranceContent, Word, WordContent, WrittenTiming,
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

/// One step of the walk every overlap reader shares: the collection here,
/// the region reader ([`super::region`]) and the point-segment reader
/// ([`super::segment`]). The walk numbers each point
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
    /// A long feature's begin marker (`&{l=LABEL`).
    LongFeatureBegin(&'u LongFeatureBegin),
    /// A long feature's end marker (`&}l=LABEL`).
    LongFeatureEnd(&'u LongFeatureEnd),
    /// A nonvocal scope's begin marker (`&{n=LABEL`).
    NonvocalBegin(&'u NonvocalBegin),
    /// A nonvocal scope's end marker (`&}n=LABEL`).
    NonvocalEnd(&'u NonvocalEnd),
    /// A nonvocal event in one marker (`&{n=LABEL}`).
    NonvocalSimple(&'u NonvocalSimple),
    /// Content that carries no point and is none of the above.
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

    /// The points inside the word with the position each holds among the
    /// word's content items, numbered as [`Self::points`] numbers them: what
    /// a reader cutting the word at a point needs to know where to cut.
    pub(super) fn point_items(&self) -> impl Iterator<Item = (usize, PointWithin)> + 'u {
        let first = self.first.0;
        word_point_items(self.word)
            .enumerate()
            .map(move |(offset, (item, _))| (item, PointWithin(first + offset)))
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

    /// Lend a word's points mutably, numbered as [`Self::word`] numbers
    /// them: from the next number, in the word's content order. A word with
    /// no point is not lent at all, so its derived text is kept.
    fn word_points_mut(
        &mut self,
        word: &mut Word,
        f: &mut impl FnMut(PointWithin, &mut OverlapPoint),
    ) {
        if word_points(word).next().is_none() {
            return;
        }
        for point in word.overlap_points_mut() {
            f(self.point(), point);
        }
    }
}

/// Walk one utterance's main-tier content in document order, lending each
/// overlap point mutably with the number [`walk_utterance`] gives it: the
/// typed index writer's walk ([`super::SoundPairing::apply`]).
///
/// It is that walk's mutable twin, not a second numbering: the leaves come
/// from [`walk_content_mut`], which visits exactly the leaves
/// [`walk_content`] visits in the same order, and the numbers from the same
/// [`Numbering`], one per point standing alone and one per point inside a
/// word, in the word's content order. A replaced word lends its spoken word,
/// never the replacement, as the collection reads it.
pub(super) fn walk_utterance_points_mut(
    content: &mut [UtteranceContent],
    f: &mut impl FnMut(PointWithin, &mut OverlapPoint),
) {
    let mut numbering = Numbering(0);
    walk_content_mut(content, None, &mut |item| match item {
        ContentItemMut::OverlapPoint(point) => f(numbering.point(), point),
        ContentItemMut::Word(word) => numbering.word_points_mut(word, f),
        ContentItemMut::ReplacedWord(replaced) => {
            numbering.word_points_mut(&mut replaced.word, f);
        }
        ContentItemMut::Event(_)
        | ContentItemMut::OtherSpokenEvent(_)
        | ContentItemMut::Separator(_)
        | ContentItemMut::Pause(_)
        | ContentItemMut::Action(_)
        | ContentItemMut::Freecode(_)
        | ContentItemMut::OrphanAnnotation(_)
        | ContentItemMut::Unreadable(_)
        | ContentItemMut::InternalBullet(_)
        | ContentItemMut::LongFeatureBegin(_)
        | ContentItemMut::LongFeatureEnd(_)
        | ContentItemMut::UnderlineBegin(_)
        | ContentItemMut::UnderlineEnd(_)
        | ContentItemMut::NonvocalBegin(_)
        | ContentItemMut::NonvocalEnd(_)
        | ContentItemMut::NonvocalSimple(_) => {}
    });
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
            ContentItem::LongFeatureBegin(marker) => Walked::LongFeatureBegin(marker),
            ContentItem::LongFeatureEnd(marker) => Walked::LongFeatureEnd(marker),
            ContentItem::NonvocalBegin(marker) => Walked::NonvocalBegin(marker),
            ContentItem::NonvocalEnd(marker) => Walked::NonvocalEnd(marker),
            ContentItem::NonvocalSimple(marker) => Walked::NonvocalSimple(marker),
            ContentItem::Separator(_)
            | ContentItem::Pause(_)
            | ContentItem::Action(_)
            | ContentItem::Freecode(_)
            | ContentItem::OrphanAnnotation(_)
            | ContentItem::Unreadable(_)
            | ContentItem::InternalBullet(_)
            | ContentItem::UnderlineBegin(_)
            | ContentItem::UnderlineEnd(_) => Walked::Silent,
        };
        f(walked);
    });
}

/// The points inside one word, in its content order, each with its position
/// among the word's content items: the one statement of a word's points,
/// which every numbering of them ([`word_points`],
/// [`NumberedWord::point_items`]) reads.
fn word_point_items(word: &Word) -> impl Iterator<Item = (usize, &OverlapPoint)> {
    word.content()
        .iter()
        .enumerate()
        .filter_map(|(item, content)| match content {
            WordContent::OverlapPoint(point) => Some((item, point)),
            WordContent::Text(_)
            | WordContent::Phonetic(_)
            | WordContent::Shortening(_)
            | WordContent::CAElement(_)
            | WordContent::CADelimiter(_)
            | WordContent::StressMarker(_)
            | WordContent::Lengthening(_)
            | WordContent::SyllablePause(_)
            | WordContent::UnderlineBegin(_)
            | WordContent::UnderlineEnd(_)
            | WordContent::CompoundMarker(_)
            | WordContent::CliticBoundary(_)
            | WordContent::LinkageMarker(_) => None,
        })
}

/// The points inside one word, in its content order.
fn word_points(word: &Word) -> impl Iterator<Item = &OverlapPoint> {
    word_point_items(word).map(|(_, point)| point)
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
            Walked::Event(_)
            | Walked::OtherSpokenEvent(_)
            | Walked::LongFeatureBegin(_)
            | Walked::LongFeatureEnd(_)
            | Walked::NonvocalBegin(_)
            | Walked::NonvocalEnd(_)
            | Walked::NonvocalSimple(_)
            | Walked::Silent => {}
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
