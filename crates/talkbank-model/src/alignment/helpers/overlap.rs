//! Overlap marker extraction from CHAT content.
//!
//! Provides [`extract_overlap_info`], an in-order traversal of main-tier
//! content (the shared `walk_content` at the `%wor` domain) that counts
//! alignable words and records the word-relative positions of CA overlap
//! markers (⌈⌉⌊⌋). Handles markers at all three content levels:
//!
//! - `UtteranceContent::OverlapPoint`, space-separated: `⌈ word ⌉`
//! - `BracketedItem::OverlapPoint`, inside groups: `<⌈ word ⌉> [/]`
//! - `WordContent::OverlapPoint`, intra-word: `butt⌈er⌉`
//!
//! This alignment view pairs boundaries and tracks word positions. Lexical
//! index validation instead visits each original point through model validation;
//! a paired region is not a substitute for either source marker.
// Every match in this file (over the shared walker's `ContentItem`, and over
// `WordContent` in `scan_word`) is exhaustive, so the lint costs nothing today
// and makes it stay that way: a new content variant becomes a COMPILE ERROR
// in the walker's own match first and then here, rather than a silent `_ =>`
// that answers wrong. Four such catch-alls have already shipped as defects;
// see `talkbank-parser-tests/src/content_catch_alls.rs`.
#![deny(clippy::wildcard_enum_match_arm)]

use crate::alignment::helpers::{ContentItem, TierDomain, TierWord, walk_content};
use crate::model::{
    MediaTiming, OverlapIndex, OverlapPointKind, UtteranceContent, Word, WordContent,
};

/// A single paired overlap region within an utterance, matched by index.
///
/// A region is a begin-end pair of the same kind (top or bottom) with the
/// same optional index. For example, `⌈2 word word ⌉2` is one region with
/// `index = Some(2)`.
///
/// Unpaired markers (opening without closing, or vice versa) produce regions
/// with `begin_at_word` or `end_at_word` set to `None`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlapRegion {
    /// Whether this is a top (⌈⌉) or bottom (⌊⌋) region.
    pub kind: OverlapRegionKind,
    /// Disambiguation index (None = unindexed, Some = indexed 2..=9).
    pub index: Option<OverlapIndex>,
    /// Word position of the opening marker, if present.
    pub begin_at_word: Option<usize>,
    /// Word position of the closing marker, if present.
    pub end_at_word: Option<usize>,
}

/// Whether an overlap region is top (first speaker) or bottom (second speaker).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapRegionKind {
    /// ⌈...⌉; this speaker started talking first.
    Top,
    /// ⌊...⌋; this speaker started talking during the top speaker's turn.
    Bottom,
}

impl OverlapRegion {
    /// Whether both begin and end markers are present (well-paired).
    #[must_use]
    pub const fn is_well_paired(&self) -> bool {
        match (self.begin_at_word, self.end_at_word) {
            (Some(b), Some(e)) => b <= e,
            _ => false,
        }
    }

    /// Whether the opening marker is present (possibly without closing).
    #[must_use]
    pub const fn has_begin(&self) -> bool {
        self.begin_at_word.is_some()
    }
}

/// Overlap marker analysis for one utterance.
///
/// Contains all paired overlap regions found by in-order traversal,
/// matched by index. Each ⌈ is matched with the next ⌉ of the same index
/// (or unindexed with unindexed), and similarly for ⌊/⌋.
#[derive(Debug, Clone, Default)]
pub struct OverlapMarkerInfo {
    /// Total alignable words (Wor domain) in the utterance.
    pub total_words: usize,
    /// All overlap regions found, in document order by opening marker.
    pub regions: Vec<OverlapRegion>,
}

impl OverlapMarkerInfo {
    /// Whether this utterance contains any CA overlap markers.
    #[must_use]
    pub const fn has_any_markers(&self) -> bool {
        !self.regions.is_empty()
    }

    /// Whether this utterance has any ⌊ (bottom overlap begin), indicating it
    /// overlaps with a preceding speaker's ⌈-marked region.
    #[must_use]
    pub fn has_bottom_overlap(&self) -> bool {
        self.regions
            .iter()
            .any(|r| r.kind == OverlapRegionKind::Bottom && r.has_begin())
    }

    /// Whether this utterance has any ⌈ (top overlap begin).
    #[must_use]
    pub fn has_top_overlap(&self) -> bool {
        self.regions
            .iter()
            .any(|r| r.kind == OverlapRegionKind::Top && r.has_begin())
    }

    /// Proportional onset of the *first* ⌈ marker within the utterance (0.0-1.0).
    ///
    /// Returns `None` if no ⌈ marker is present or the utterance has no words.
    /// A value of 0.6 means the earliest overlap begins 60% through the utterance.
    ///
    /// Works with unpaired ⌈ (onset-only marking is a legitimate CA practice).
    #[must_use]
    pub fn top_onset_fraction(&self) -> Option<f64> {
        let first_top = self
            .regions
            .iter()
            .find(|r| r.kind == OverlapRegionKind::Top && r.has_begin())?;
        let word_pos = first_top.begin_at_word?;
        if self.total_words == 0 {
            return None;
        }
        Some(word_pos as f64 / self.total_words as f64)
    }

    /// Estimate the overlap onset time in milliseconds within the
    /// utterance's admitted interval.
    ///
    /// Linearly interpolates: `start + fraction * duration`. The interval is
    /// a [`MediaTiming`], so its duration is positive by construction: a
    /// caller holding a bullet as written admits it first
    /// ([`crate::model::WrittenTiming::try_admit`]) rather than this function
    /// clamping a backward one to zero length.
    #[must_use]
    pub fn estimate_onset_ms(&self, utterance: MediaTiming) -> Option<u64> {
        let fraction = self.top_onset_fraction()?;
        let duration = utterance.duration_ms().get();
        Some(utterance.start_ms() + (fraction * duration as f64) as u64)
    }

    /// Top regions only.
    pub fn top_regions(&self) -> impl Iterator<Item = &OverlapRegion> {
        self.regions
            .iter()
            .filter(|r| r.kind == OverlapRegionKind::Top)
    }

    /// Bottom regions only.
    pub fn bottom_regions(&self) -> impl Iterator<Item = &OverlapRegion> {
        self.regions
            .iter()
            .filter(|r| r.kind == OverlapRegionKind::Bottom)
    }
}

/// Extract overlap marker positions from utterance content.
///
/// Walks the content in document order, counting alignable words (Wor domain)
/// and collecting overlap markers with their word positions. Then matches
/// begin/end markers by (kind, index) to form paired regions.
///
/// Handles markers at all three content levels: `UtteranceContent`,
/// `BracketedItem`, and `WordContent`.
#[must_use]
pub fn extract_overlap_info(content: &[UtteranceContent]) -> OverlapMarkerInfo {
    let mut markers: Vec<MarkerOccurrence> = Vec::new();
    let mut word_count: usize = 0;

    // The shared walker at the `%wor` domain: the same descent and the same
    // leaf set as `WorMainTierProjection`, so `total_words` IS the
    // projection's slot count. Until 2026-09-08 this file walked with two
    // private traversals of its own, and the bracketed one scanned a
    // replaced word's replacement too, counting `<doggie [: dog]>` twice
    // where the projection counts it once.
    walk_content(content, Some(TierDomain::Wor), &mut |item| match item {
        ContentItem::OverlapPoint(m) => record_marker(&mut markers, m.kind, m.index, word_count),
        ContentItem::Word(word) => scan_word(word, &mut word_count, &mut markers),
        // `%wor` times the original spoken word; the replacement is editorial.
        ContentItem::ReplacedWord(replaced) => {
            scan_word(&replaced.word, &mut word_count, &mut markers);
        }
        ContentItem::Separator(_)
        | ContentItem::Event(_)
        | ContentItem::Pause(_)
        | ContentItem::Action(_)
        | ContentItem::OtherSpokenEvent(_)
        | ContentItem::OrphanAnnotation(_)
        | ContentItem::Unreadable(_)
        | ContentItem::Freecode(_)
        | ContentItem::InternalBullet(_)
        | ContentItem::LongFeatureBegin(_)
        | ContentItem::LongFeatureEnd(_)
        | ContentItem::UnderlineBegin(_)
        | ContentItem::UnderlineEnd(_)
        | ContentItem::NonvocalBegin(_)
        | ContentItem::NonvocalEnd(_)
        | ContentItem::NonvocalSimple(_) => {}
    });

    let regions = pair_markers(markers);

    OverlapMarkerInfo {
        total_words: word_count,
        regions,
    }
}

/// A boundary's semantic identity and observed position.
#[derive(Debug, Clone, Copy)]
struct MarkerBoundary {
    kind: OverlapRegionKind,
    index: Option<OverlapIndex>,
    word_position: usize,
}

/// Only an available closing boundary can transition to `ConsumedEnd`.
/// Opening markers never share the closing-marker consumption state.
#[derive(Debug, Clone, Copy)]
enum MarkerOccurrence {
    Begin(MarkerBoundary),
    End(MarkerBoundary),
    ConsumedEnd,
}

/// Record an overlap marker occurrence.
fn record_marker(
    markers: &mut Vec<MarkerOccurrence>,
    kind: OverlapPointKind,
    index: Option<OverlapIndex>,
    word_position: usize,
) {
    let boundary = |kind| MarkerBoundary {
        kind,
        index,
        word_position,
    };
    markers.push(match kind {
        OverlapPointKind::TopOverlapBegin => {
            MarkerOccurrence::Begin(boundary(OverlapRegionKind::Top))
        }
        OverlapPointKind::BottomOverlapBegin => {
            MarkerOccurrence::Begin(boundary(OverlapRegionKind::Bottom))
        }
        OverlapPointKind::TopOverlapEnd => MarkerOccurrence::End(boundary(OverlapRegionKind::Top)),
        OverlapPointKind::BottomOverlapEnd => {
            MarkerOccurrence::End(boundary(OverlapRegionKind::Bottom))
        }
    });
}

/// Match begin/end markers by (kind-pair, index) to form regions.
///
/// For each ⌈, find the next unmatched ⌉ with the same index (or both
/// unindexed). Same for ⌊/⌋. Unmatched markers produce regions with
/// `None` for the missing endpoint.
fn pair_markers(mut markers: Vec<MarkerOccurrence>) -> Vec<OverlapRegion> {
    let mut regions: Vec<OverlapRegion> = Vec::new();

    // Consume the next closing boundary of the same kind and index. The
    // owned marker stream carries consumption; no parallel bitmap can drift.
    for i in 0..markers.len() {
        let begin = match markers[i] {
            MarkerOccurrence::Begin(begin) => begin,
            MarkerOccurrence::End(_) | MarkerOccurrence::ConsumedEnd => continue,
        };
        let end_at_word = markers[i + 1..]
            .iter_mut()
            .find_map(|candidate| match candidate {
                MarkerOccurrence::End(end)
                    if end.kind == begin.kind && end.index == begin.index =>
                {
                    let position = end.word_position;
                    *candidate = MarkerOccurrence::ConsumedEnd;
                    Some(position)
                }
                MarkerOccurrence::Begin(_)
                | MarkerOccurrence::End(_)
                | MarkerOccurrence::ConsumedEnd => None,
            });

        regions.push(OverlapRegion {
            kind: begin.kind,
            index: begin.index,
            begin_at_word: Some(begin.word_position),
            end_at_word,
        });
    }

    // Unconsumed closing boundaries remain observable orphaned ends. Keep
    // the public order: opening regions first, then orphaned ends in order.
    for marker in markers {
        let end = match marker {
            MarkerOccurrence::End(end) => end,
            MarkerOccurrence::Begin(_) | MarkerOccurrence::ConsumedEnd => continue,
        };
        regions.push(OverlapRegion {
            kind: end.kind,
            index: end.index,
            begin_at_word: None,
            end_at_word: Some(end.word_position),
        });
    }

    regions
}

/// Scan a word's internal content for overlap markers and count the word.
///
/// Intra-word markers like `butt⌈er⌉` have the overlap point embedded in
/// `WordContent::OverlapPoint`. Opening markers (⌈⌊) are recorded before
/// the word is counted; closing markers (⌉⌋) are recorded after.
fn scan_word(word: &Word, word_count: &mut usize, markers: &mut Vec<MarkerOccurrence>) {
    // Opening markers (⌈⌊) record position BEFORE the word.
    for wc in word.content() {
        if let WordContent::OverlapPoint(marker) = wc
            && matches!(
                marker.kind,
                OverlapPointKind::TopOverlapBegin | OverlapPointKind::BottomOverlapBegin
            )
        {
            record_marker(markers, marker.kind, marker.index, *word_count);
        }
    }

    if TierWord::admit(word, TierDomain::Wor).is_some() {
        *word_count += 1;
    }

    // Closing markers (⌉⌋) record position AFTER the word.
    for wc in word.content() {
        if let WordContent::OverlapPoint(marker) = wc
            && matches!(
                marker.kind,
                OverlapPointKind::TopOverlapEnd | OverlapPointKind::BottomOverlapEnd
            )
        {
            record_marker(markers, marker.kind, marker.index, *word_count);
        }
    }
}

#[cfg(test)]
mod tests {
    //! Arithmetic on an `OverlapMarkerInfo` value, built directly.
    //!
    //! Seven tests that used to sit here built content from `OverlapPoint::new`
    //! between hand-made words; they are
    //! `talkbank-parser-tests/tests/integration/overlap_regions_from_source.rs`
    //! now, over parsed main tiers. This one stays: it tests the onset
    //! estimate on an info value, not the extraction, and holds no span.
    use super::*;

    /// Guards: A six-tenths word onset interpolates within the supplied interval.
    /// Kind: policy
    /// Not a type: `OverlapMarkerInfo` is a measured value whose word offsets feed arithmetic. The
    ///   integer interpolation policy maps ten words and the 12660 to 15585 interval to 14415.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_estimate_onset_ms() -> Result<(), Box<dyn std::error::Error>> {
        let info = OverlapMarkerInfo {
            total_words: 10,
            regions: vec![OverlapRegion {
                kind: OverlapRegionKind::Top,
                index: None,
                begin_at_word: Some(6),
                end_at_word: Some(10),
            }],
        };
        let onset = info
            .estimate_onset_ms(MediaTiming::try_new(12660, 15585)?)
            .ok_or("`estimate_onset_ms` was None")?;
        assert_eq!(onset, 14415);
        Ok(())
    }
}
