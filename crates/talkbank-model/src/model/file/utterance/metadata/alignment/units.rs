// Every match over the content enums in this file is exhaustive, so the lint
// costs nothing today and makes it stay that way: a new `UtteranceContent` or
// `BracketedItem` variant becomes a COMPILE ERROR here rather than a silent
// `_ =>` that answers wrong. Four such catch-alls have already shipped as
// defects; see `talkbank-parser-tests/src/content_catch_alls.rs`.
#![deny(clippy::wildcard_enum_match_arm)]

use crate::Utterance;
use crate::alignment::{
    MainMorphologyPositions, MainPhonologyPositions, MainSignPositions, MorChunkInventory,
    ObservedWorCounts, WorTierSlotCount, WorTimingSidecar,
};
use crate::model::{AlignmentUnitSequence, AlignmentUnits, DependentTier, GraTier, SinTier};
use crate::validation::utterance::{ObservedPhonTiers, PhonUnitCounts};

impl AlignmentUnits {
    /// Build alignment unit inventories for every alignable tier in an utterance.
    #[must_use]
    pub fn from_utterance(utterance: &Utterance) -> Self {
        AlignmentSources::capture(utterance).0.into_units()
    }
}

/// Bind the selected tiers and their measured populations to this utterance.
pub(super) struct AlignmentSources<'utterance> {
    phon_units: PhonUnitCounts,
    wor: ObservedWorCounts,
    pub(super) main_mor: MainMorphologyPositions<'utterance>,
    pub(super) main_phonology: MainPhonologyPositions<'utterance>,
    pub(super) main_sin: MainSignPositions<'utterance>,
    pub(super) mor: Option<MorChunkInventory<'utterance>>,
    pub(super) gra: Option<&'utterance GraTier>,
    pub(super) sin: Option<&'utterance SinTier>,
}

impl<'utterance> AlignmentSources<'utterance> {
    pub(super) fn capture(
        utterance: &'utterance Utterance,
    ) -> (Self, ObservedPhonTiers<'utterance>) {
        let mut mor = None;
        let mut gra = None;
        let mut wor = None;
        let mut sin = None;

        // These aligners have always selected the first parsed occurrence.
        // Phon tiers also distinguish a refused first occurrence.
        let phon = ObservedPhonTiers::capture(utterance, |tier| {
            if let DependentTier::Mor(tier) = tier {
                mor.get_or_insert(tier);
            } else if let DependentTier::Gra(tier) = tier {
                gra.get_or_insert(tier);
            } else if let DependentTier::Wor(tier) = tier {
                wor.get_or_insert(tier);
            } else if let DependentTier::Sin(tier) = tier {
                sin.get_or_insert(tier);
            }
        });
        let modeled =
            crate::alignment::helpers::MorphologyAndSignPositions::observe(&utterance.main);
        let sources = Self {
            phon_units: phon.unit_counts(),
            wor: ObservedWorCounts::observe(&utterance.main, wor),
            main_mor: MainMorphologyPositions::from_shared(&modeled),
            main_phonology: MainPhonologyPositions::new(&utterance.main),
            main_sin: MainSignPositions::from_shared(&modeled),
            mor: mor.map(MorChunkInventory::observe),
            gra,
            sin,
        };
        (sources, phon)
    }

    pub(super) fn wor_sidecar(&self) -> Option<WorTimingSidecar> {
        self.wor.sidecar()
    }

    pub(super) fn into_units(self) -> AlignmentUnits {
        let phon = self.phon_units;
        AlignmentUnits {
            main_mor: AlignmentUnitSequence::indexed(self.main_mor.count().get()),
            main_pho: AlignmentUnitSequence::indexed(self.main_phonology.count_for_units()),
            main_sin: AlignmentUnitSequence::indexed(self.main_sin.count()),
            main_wor: AlignmentUnitSequence::indexed(self.wor.main().get()),
            mor: AlignmentUnitSequence::indexed(
                self.mor.map_or(0, |inventory| inventory.tier().items.len()),
            ),
            mor_chunks: AlignmentUnitSequence::indexed(
                self.mor.map_or(0, MorChunkInventory::count),
            ),
            gra: AlignmentUnitSequence::indexed(self.gra.map_or(0, GraTier::relation_count)),
            pho: AlignmentUnitSequence::indexed(phon.actual),
            wor: AlignmentUnitSequence::indexed(self.wor.tier().map_or(0, WorTierSlotCount::get)),
            mod_: AlignmentUnitSequence::indexed(phon.model),
            sin: AlignmentUnitSequence::indexed(self.sin.map_or(0, SinTier::item_count)),
            modsyl: AlignmentUnitSequence::indexed(phon.modsyl),
            phosyl: AlignmentUnitSequence::indexed(phon.phosyl),
            phoaln: AlignmentUnitSequence::indexed(phon.phoaln),
        }
    }
}
