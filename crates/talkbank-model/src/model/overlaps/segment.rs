//! The spoken content after one overlap opening, up to the next point.
//!
//! A converter matching an opening mark to its source compares what follows
//! the mark up to the next mark of any kind: that is what a source such as a
//! TRN transcript records after a bracket, at character precision, so a word
//! the mark cuts (`probab⌈ly`) contributes only its part on the segment's
//! side. Slicing CHAT text between glyphs re-derives where a word starts,
//! what a shortening restores and what a replacement contributes; this
//! reader walks the model with the walk the relation's collection uses
//! ([`walk_utterance`]), so the points it starts and stops at are numbered
//! exactly as the relation numbers them, and it counts nothing itself.
//!
//! What a segment holds:
//!
//! - from the opening to the next overlap point of any kind, side and index,
//!   in the opening's utterance, or to the utterance end; never past it and
//!   never into another utterance (unlike [`super::RegionContent`], which
//!   runs to the region's close);
//! - whole words, sound events, another speaker's interjected words, and
//!   long-feature and nonvocal markers with their labels;
//! - for a word a point cuts, the part on the segment's side
//!   ([`PartialWord`]), spelled by the rule a whole word's cleaned text uses
//!   (`ly` after `probab⌈`, `py` after `hap⌋⌊`); a part holding all of the
//!   word but its points (`⌈hello⌉`) is the whole word, and a part that
//!   spells nothing (`so⌈` at a word's end, `butt⌈⌉er` between two points)
//!   is skipped;
//! - a replaced word contributes its spoken word, never the replacement.
//!
//! The segment's own end is typed ([`SegmentEnd`]), so an opening directly
//! followed by another point and one at the utterance end both give an empty
//! segment that still says which.

use super::collect::{NumberedWord, Walked, walk_utterance};
use super::{OpeningId, OverlapDocument, OverlapQuery, PointWithin};
use crate::model::{
    Event, LongFeatureBegin, LongFeatureEnd, NonEmptyString, NonvocalBegin, NonvocalEnd,
    NonvocalSimple, OtherSpokenEvent, Word, WordContent,
};

/// Where a segment's content stops.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SegmentEnd {
    /// At the next overlap point in the utterance, of any kind or index.
    NextPoint,
    /// At the end of the opening's utterance: no point follows the opening.
    UtteranceEnd,
}

/// Which part of a word a point cuts the segment holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordPart {
    /// From the word's start to its first point: the segment's next point is
    /// inside the word (`probab` in `probab⌈ly` when the segment reaches it).
    Head,
    /// From the opening to the next point, both inside the word.
    Middle,
    /// From the opening, inside the word, to the word's end (`py` in
    /// `hap⌋⌊py` after the `⌊`).
    Tail,
}

/// The part of a word on the segment's side of a point inside it.
///
/// Made only by [`OverlapQuery::segment_after`], from the word's own lexical
/// parts, so its text is spelled as [`Word::cleaned_text`] spells a whole
/// word (shortened sounds restored, markers left out) and is never empty.
#[derive(Clone, Debug, PartialEq)]
pub struct PartialWord<'file> {
    word: &'file Word,
    part: WordPart,
    text: NonEmptyString,
}

impl<'file> PartialWord<'file> {
    /// The whole word the point cuts.
    #[must_use]
    pub const fn word(&self) -> &'file Word {
        self.word
    }

    /// Which part of the word the segment holds.
    #[must_use]
    pub const fn part(&self) -> WordPart {
        self.part
    }

    /// The part's cleaned spelling.
    #[must_use]
    pub fn text(&self) -> &str {
        self.text.as_str()
    }
}

/// One item of a point segment, as the model holds it.
#[derive(Clone, Debug, PartialEq)]
pub enum SegmentItem<'file> {
    /// A whole word (the spoken word of a replaced one).
    Word(&'file Word),
    /// The part of a word a point cuts.
    PartialWord(PartialWord<'file>),
    /// A sound event (`&=laughs`).
    Event(&'file Event),
    /// Another speaker's interjected word (`&*SPK:word`).
    OtherSpokenEvent(&'file OtherSpokenEvent),
    /// A long feature's begin marker (`&{l=LABEL`).
    LongFeatureBegin(&'file LongFeatureBegin),
    /// A long feature's end marker (`&}l=LABEL`).
    LongFeatureEnd(&'file LongFeatureEnd),
    /// A nonvocal scope's begin marker (`&{n=LABEL`).
    NonvocalBegin(&'file NonvocalBegin),
    /// A nonvocal scope's end marker (`&}n=LABEL`).
    NonvocalEnd(&'file NonvocalEnd),
    /// A nonvocal event in one marker (`&{n=LABEL}`).
    NonvocalSimple(&'file NonvocalSimple),
}

/// The content after one opening, up to the next point or the utterance end.
#[derive(Clone, Debug, PartialEq)]
pub struct PointSegment<'file> {
    end: SegmentEnd,
    items: Vec<SegmentItem<'file>>,
}

impl<'file> PointSegment<'file> {
    /// Where the content stops.
    #[must_use]
    pub const fn end(&self) -> SegmentEnd {
        self.end
    }

    /// The items, in document order; empty when the opening is directly
    /// followed by another point or by the utterance end.
    #[must_use]
    pub fn items(&self) -> &[SegmentItem<'file>] {
        &self.items
    }
}

/// Where the walk stands relative to the segment.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Before the opening.
    Before,
    /// After the opening, before any further point.
    Inside,
    /// At or past the next point: nothing further belongs to the segment.
    Done,
}

impl Phase {
    /// The phase after the point numbered `within`, from the phase before it.
    fn step(self, within: PointWithin, start: PointWithin) -> Self {
        match self {
            Self::Before if within == start => Self::Inside,
            Self::Inside => Self::Done,
            Self::Before | Self::Done => self,
        }
    }
}

/// The segment being built, and the phase the walk is in.
struct Reader<'file> {
    start: PointWithin,
    phase: Phase,
    items: Vec<SegmentItem<'file>>,
}

impl<'file> Reader<'file> {
    /// Keep `item` when the walk is inside the segment.
    fn keep(&mut self, item: SegmentItem<'file>) {
        if self.phase == Phase::Inside {
            self.items.push(item);
        }
    }

    /// Read one word: whole when it has no point and the walk is inside;
    /// otherwise cut at its points, keeping each part that falls inside.
    fn word(&mut self, numbered: &NumberedWord<'file>) {
        let word = numbered.word();
        let mut points = numbered.point_items().peekable();
        if points.peek().is_none() {
            self.keep(SegmentItem::Word(word));
            return;
        }
        // The part before the current cut starts at `from` and is of kind
        // `part`: the word's head first, a middle after each point.
        let mut from = 0;
        let mut part = WordPart::Head;
        for (item, within) in points {
            self.word_part(word, from..item, part);
            self.phase = self.phase.step(within, self.start);
            from = item + 1;
            part = WordPart::Middle;
        }
        self.word_part(word, from..word.content().len(), WordPart::Tail);
    }

    /// Keep the part of `word` spanning `items` (positions among its content
    /// items) when the walk is inside and the part spells anything.
    fn word_part(&mut self, word: &'file Word, items: std::ops::Range<usize>, part: WordPart) {
        if self.phase != Phase::Inside {
            return;
        }
        // A part holding everything but points (`⌈hello⌉`, or `⌈hello` at a
        // segment's start) is not a cut: the segment holds the whole word.
        let whole = word.content().iter().enumerate().all(|(index, content)| {
            items.contains(&index) || matches!(content, WordContent::OverlapPoint(_))
        });
        if whole {
            self.items.push(SegmentItem::Word(word));
            return;
        }
        // The word's own lexical walk, so repetition and shortening context
        // carry across the cut exactly as they do for the whole word.
        let text: String = word
            .lexical_parts()
            .filter(|lexical| items.contains(&lexical.item_index()))
            .filter_map(|lexical| lexical.contribution().cleaned_spelling())
            .collect();
        if let Ok(text) = NonEmptyString::new(text) {
            self.items
                .push(SegmentItem::PartialWord(PartialWord { word, part, text }));
        }
    }
}

impl<'file, D: OverlapDocument + ?Sized> OverlapQuery<'file, D> {
    /// The content after the opening `opening` up to the next overlap point
    /// in its utterance, or to the utterance end; `None` when the id names
    /// no opening of this file.
    ///
    /// The relation was collected from this file by the walk this reads, so
    /// for an id the relation issued the opening's utterance and point are
    /// always found; the two `None` arms below for a missing utterance or a
    /// point the walk never passes are unreachable for such an id. Tying
    /// `OpeningId` to the relation that issued it, so neither arm exists, is
    /// owed (it is equally owed by [`Self::region_content`]).
    #[must_use]
    pub fn segment_after(&self, opening: OpeningId) -> Option<PointSegment<'file>> {
        let (utterance_idx, start) = self.opening_facts(opening)?.place();
        let utterance = self.file().utterances().nth(utterance_idx.raw())?;
        let mut reader = Reader {
            start,
            phase: Phase::Before,
            items: Vec::new(),
        };
        walk_utterance(utterance, &mut |walked| match walked {
            Walked::Point(within, _) => reader.phase = reader.phase.step(within, start),
            Walked::Word(word) => reader.word(&word),
            Walked::Event(event) => reader.keep(SegmentItem::Event(event)),
            Walked::OtherSpokenEvent(event) => reader.keep(SegmentItem::OtherSpokenEvent(event)),
            Walked::LongFeatureBegin(marker) => reader.keep(SegmentItem::LongFeatureBegin(marker)),
            Walked::LongFeatureEnd(marker) => reader.keep(SegmentItem::LongFeatureEnd(marker)),
            Walked::NonvocalBegin(marker) => reader.keep(SegmentItem::NonvocalBegin(marker)),
            Walked::NonvocalEnd(marker) => reader.keep(SegmentItem::NonvocalEnd(marker)),
            Walked::NonvocalSimple(marker) => reader.keep(SegmentItem::NonvocalSimple(marker)),
            Walked::Silent => {}
        });
        let end = match reader.phase {
            Phase::Done => SegmentEnd::NextPoint,
            Phase::Inside => SegmentEnd::UtteranceEnd,
            // The opening's own point is in its utterance, so the walk always
            // passes it; reaching the end before it would mean the relation
            // and the walk disagree, which no file can make.
            Phase::Before => return None,
        };
        Some(PointSegment {
            end,
            items: reader.items,
        })
    }
}
