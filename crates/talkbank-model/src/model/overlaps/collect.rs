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

use super::{
    BottomEnd, BottomId, BottomOpening, DocumentOrder, PointFacts, TopEnd, TopId, TopOpening,
};
use crate::Location;
use crate::alignment::helpers::{ContentItem, walk_content};
use crate::indices::UtteranceIdx;
use crate::model::{
    BulletState, MediaTiming, OverlapPoint, OverlapPointKind, SpeakerCode, Utterance, Word,
    WordContent,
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
        };
        walk_content(&main.content.content, None, &mut |item| match item {
            ContentItem::OverlapPoint(point) => self.record(&context, point),
            ContentItem::Word(word) => self.record_word(&context, word),
            ContentItem::ReplacedWord(replaced) => self.record_word(&context, &replaced.word),
            ContentItem::Separator(_)
            | ContentItem::Event(_)
            | ContentItem::Pause(_)
            | ContentItem::Action(_)
            | ContentItem::OtherSpokenEvent(_)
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
            | ContentItem::NonvocalSimple(_) => {}
        });
    }

    /// The points inside one word, in its content order.
    fn record_word(&mut self, context: &UtteranceContext<'_>, word: &Word) {
        for content in word.content() {
            if let WordContent::OverlapPoint(point) = content {
                self.record(context, point);
            }
        }
    }

    /// Admit one point into its arena (openings) and the event sequence.
    fn record(&mut self, context: &UtteranceContext<'_>, point: &OverlapPoint) {
        let facts = PointFacts {
            order: DocumentOrder(self.events.len()),
            utterance: context.utterance,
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
}
