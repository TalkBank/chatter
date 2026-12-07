//! Source-bound inventories of the slots that can receive split assignments.

use std::num::NonZeroUsize;

use talkbank_model::alignment::WorMainTierProjection;
use talkbank_model::alignment::helpers::PositionalDomain;
use talkbank_model::model::UtteranceContent;
use talkbank_model::{ErrorFreeUtterance, WorSourceContent};

use super::WordSpeakerSource;
use crate::extract::count_utterance_content;

/// The last slot of a run is exclusive. A root with no slots has no entry.
pub(super) struct OccupiedRoot {
    pub(super) content_index: usize,
    pub(super) end_slot: usize,
}

/// An ordered slot inventory and the error-free utterance that produced it.
/// Only the domain-specific producers can attach a root to this inventory.
pub(super) struct SplitSourceSlots<'source> {
    source: ErrorFreeUtterance<'source>,
    roots: Vec<OccupiedRoot>,
}

impl<'source> SplitSourceSlots<'source> {
    pub(super) fn for_morphology(source: ErrorFreeUtterance<'source>) -> Self {
        let mut end_slot = 0;
        let roots = morphology_roots(&source.main.content.content)
            .map(|(content_index, count)| {
                end_slot += count.get();
                OccupiedRoot {
                    content_index,
                    end_slot,
                }
            })
            .collect();
        Self { source, roots }
    }

    pub(super) fn for_word_timing(
        source: ErrorFreeUtterance<'source>,
    ) -> (Self, WorMainTierProjection<'source>) {
        let projection = source.utterance().main.wor_projection();
        let slots = Self::from_ordered_positions(
            source,
            projection.source_content().map(WorSourceContent::index),
        );
        (slots, projection)
    }

    pub(super) fn for_speakers(source: &WordSpeakerSource<'source>) -> Self {
        Self::from_ordered_positions(
            source.source(),
            source
                .timing()
                .slots()
                .iter()
                .map(|slot| slot.source_content().index()),
        )
    }

    fn from_ordered_positions(
        source: ErrorFreeUtterance<'source>,
        positions: impl Iterator<Item = usize>,
    ) -> Self {
        let mut roots: Vec<OccupiedRoot> = Vec::new();
        for (slot, content_index) in positions.enumerate() {
            let end_slot = slot + 1;
            if let Some(last) = roots.last_mut()
                && last.content_index == content_index
            {
                last.end_slot = end_slot;
            } else {
                roots.push(OccupiedRoot {
                    content_index,
                    end_slot,
                });
            }
        }
        Self { source, roots }
    }

    pub(super) const fn source(&self) -> ErrorFreeUtterance<'source> {
        self.source
    }

    pub(super) fn roots(&self) -> &[OccupiedRoot] {
        &self.roots
    }

    pub(super) fn slot_count(&self) -> usize {
        self.roots.last().map_or(0, |root| root.end_slot)
    }
}

/// Count each occupied root using the morphology extractor's selection stream.
/// Extraction text is only needed by an output sink.
pub(super) fn morphology_roots(
    content: &[UtteranceContent],
) -> impl Iterator<Item = (usize, NonZeroUsize)> + '_ {
    content.iter().enumerate().filter_map(|(index, item)| {
        let slots = count_utterance_content(std::slice::from_ref(item), PositionalDomain::Mor);
        Some((index, NonZeroUsize::new(slots)?))
    })
}
