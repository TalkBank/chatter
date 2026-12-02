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
    BottomEnd, BottomId, BottomOpening, DocumentOrder, PointFacts, PointWithin, TopEnd, TopId,
    TopOpening,
};
use crate::Location;
use crate::alignment::helpers::{ContentItem, walk_content};
use crate::indices::UtteranceIdx;
use crate::model::{
    BulletState, Event, MediaTiming, OtherSpokenEvent, OverlapIndex, OverlapPoint,
    OverlapPointKind, SpeakerCode, Utterance, Word, WordContent,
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
    timing: Option<MediaTiming>,
    /// Where this utterance's points start in the event sequence.
    first_event: usize,
}

/// One step of the walk every overlap reader shares: the collection here
/// and the region reader ([`super::region`]). Both count points in the order
/// this walk yields them, so a point's [`DocumentOrder`] and its place
/// within its utterance mean the same to both.
pub(super) enum Walked<'u> {
    /// A point standing as a content item of its own.
    Point(&'u OverlapPoint),
    /// A spoken word; its points, if any, are [`word_points`]. A replaced
    /// word yields its spoken word, never the editorial replacement.
    Word(&'u Word),
    /// A sound event (`&=laughs`).
    Event(&'u Event),
    /// Another speaker's interjected word (`&*SPK:word`).
    OtherSpokenEvent(&'u OtherSpokenEvent),
    /// Content that carries no point and is neither a word nor an event.
    Silent,
}

/// Walk one utterance's main-tier content in document order.
pub(super) fn walk_utterance<'u>(utterance: &'u Utterance, f: &mut impl FnMut(Walked<'u>)) {
    walk_content(&utterance.main.content.content, None, &mut |item| {
        f(match item {
            ContentItem::OverlapPoint(point) => Walked::Point(point),
            ContentItem::Word(word) => Walked::Word(word),
            ContentItem::ReplacedWord(replaced) => Walked::Word(&replaced.word),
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
        });
    });
}

/// The points inside one word, in its content order.
pub(super) fn word_points(word: &Word) -> impl Iterator<Item = &OverlapPoint> {
    word.content().iter().filter_map(|content| {
        if let WordContent::OverlapPoint(point) = content {
            Some(point)
        } else {
            None
        }
    })
}

impl PointsCollected {
    /// Observe the points belonging to this utterance.
    pub(super) fn record_utterance(&mut self, ordinal: UtteranceIdx, utterance: &Utterance) {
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
            first_event: self.events.len(),
        };
        walk_utterance(utterance, &mut |walked| match walked {
            Walked::Point(point) => self.record(&context, point),
            Walked::Word(word) => {
                for point in word_points(word) {
                    self.record(&context, point);
                }
            }
            Walked::Event(_) | Walked::OtherSpokenEvent(_) | Walked::Silent => {}
        });
    }

    /// Admit one point into its arena (openings) and the event sequence.
    fn record(&mut self, context: &UtteranceContext<'_>, point: &OverlapPoint) {
        let facts = PointFacts {
            order: DocumentOrder(self.events.len()),
            utterance: context.utterance,
            within: PointWithin(self.events.len() - context.first_event),
            speaker: context.speaker.clone(),
            index: point.index,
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

    /// Give the points at these document positions the proposed index, as
    /// if it were written there. Openings live in the arenas; ends only in
    /// the event sequence.
    pub(super) fn reindex(&mut self, proposed: &HashMap<DocumentOrder, OverlapIndex>) {
        if proposed.is_empty() {
            return;
        }
        let apply = |facts: &mut PointFacts| {
            if let Some(&index) = proposed.get(&facts.order) {
                facts.index = Some(index);
            }
        };
        self.tops.iter_mut().for_each(|top| apply(&mut top.0));
        self.bottoms
            .iter_mut()
            .for_each(|bottom| apply(&mut bottom.0));
        for event in &mut self.events {
            match event {
                PointEvent::TopEnd(end) => apply(&mut end.0),
                PointEvent::BottomEnd(end) => apply(&mut end.0),
                PointEvent::TopBegin(_) | PointEvent::BottomBegin(_) => {}
            }
        }
    }
}
