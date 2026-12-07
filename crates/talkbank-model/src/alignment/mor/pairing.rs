//! Borrowed main/MOR display rows from the native positional computation.

use std::{convert::Infallible, ops::ControlFlow};

use super::MorAlignment;
use crate::alignment::MorItemIndex;
use crate::alignment::helpers::{MorPosition, try_visit_mor_positions};
use crate::alignment::positional::Correspondence;
use crate::alignment::positional_pairing::{PositionalRow, RowSink};
use crate::model::{MainTier, Mor, MorTier, Utterance};

/// Why the native main/MOR association is unavailable on this utterance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum MorPairingUnavailable {
    /// There is no parsed morphology tier.
    #[error("missing parsed %mor tier")]
    Mor,
    /// The utterance has no attached main/MOR computation.
    #[error("main/MOR alignment missing")]
    Relationship,
    /// The computation refused to compare the tiers.
    #[error("main/MOR alignment is blocked")]
    Blocked,
}

/// One unchanged utterance's main tier, morphology and native correspondence.
pub struct MorPairing<'a> {
    main: &'a MainTier,
    mor: &'a MorTier,
    alignment: &'a MorAlignment,
}

impl Utterance {
    /// Borrow this utterance's computed main/MOR association for display.
    ///
    /// Count mismatches remain inspectable. The main terminator and MOR
    /// terminator belong to their respective tiers, outside this item join.
    ///
    /// # Errors
    /// The parsed tier or native relationship is unavailable.
    pub fn mor_pairing(&self) -> Result<MorPairing<'_>, MorPairingUnavailable> {
        let mor = self.mor_tier().ok_or(MorPairingUnavailable::Mor)?;
        let alignment = self
            .alignments()
            .and_then(|set| set.mor.as_ref())
            .ok_or(MorPairingUnavailable::Relationship)?;
        match alignment.rows {
            Correspondence::Computed(_) => Ok(MorPairing {
                main: &self.main,
                mor,
                alignment,
            }),
            Correspondence::Blocked => Err(MorPairingUnavailable::Blocked),
            Correspondence::ImportedPositional(_) | Correspondence::Explicit(_) => {
                Err(MorPairingUnavailable::Relationship)
            }
        }
    }
}

/// One borrowed item and its position in the MOR item sequence.
#[derive(Clone, Copy, Debug)]
pub struct MorItemPosition<'a> {
    index: MorItemIndex,
    item: &'a Mor,
}

impl<'a> MorItemPosition<'a> {
    /// The item's index before chunk expansion.
    #[must_use]
    pub const fn index(self) -> MorItemIndex {
        self.index
    }

    /// The actual item, with its original clitics and morphology.
    #[must_use]
    pub const fn item(self) -> &'a Mor {
        self.item
    }
}

/// The occupied sides in a native positional main/MOR row.
#[derive(Clone, Copy)]
pub enum MorPairingRow<'a> {
    /// A main-tier position and the morphology item it occupies.
    Matched {
        /// The selected lexical word or tag from the main tier.
        main: MorPosition<'a>,
        /// The corresponding item on the morphology tier.
        morphology: MorItemPosition<'a>,
    },
    /// A selected main-tier position with no morphology item.
    MainOnly(MorPosition<'a>),
    /// A morphology item beyond the selected main-tier positions.
    MorphologyOnly(MorItemPosition<'a>),
}

impl<'a> MorPairing<'a> {
    /// The exact morphology tier borrowed by this pairing.
    #[must_use]
    pub const fn mor(&self) -> &'a MorTier {
        self.mor
    }

    /// The retained rows, counts and findings from this utterance.
    #[must_use]
    pub const fn alignment(&self) -> &'a MorAlignment {
        self.alignment
    }

    /// Visit the native rows in order, reading the main tier once.
    pub fn visit_rows(&self, visit: &mut impl FnMut(MorPairingRow<'a>)) {
        let ControlFlow::Continue(()) = self.try_visit_rows(&mut |row| {
            visit(row);
            ControlFlow::<Infallible>::Continue(())
        });
    }

    /// Visit the matched prefix and any unmatched suffix, stopping on a break.
    ///
    /// A native computed correspondence pairs the current main position and
    /// current MOR item in order. The items and positions come from the same
    /// borrowed tiers that supplied the retained counts. The walk needs no
    /// inventory of rendered words and never expands clitics into main slots.
    pub fn try_visit_rows<B>(
        &self,
        visit: &mut impl FnMut(MorPairingRow<'a>) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        let items = self
            .mor
            .items()
            .iter()
            .enumerate()
            .map(|(index, item)| MorItemPosition {
                index: MorItemIndex::new(index),
                item,
            });
        let mut rows = RowSink::new(items, |row| {
            visit(match row {
                PositionalRow::Matched(main, morphology) => {
                    MorPairingRow::Matched { main, morphology }
                }
                PositionalRow::MainOnly(main) => MorPairingRow::MainOnly(main),
                PositionalRow::TierOnly(item) => MorPairingRow::MorphologyOnly(item),
            })
        });
        try_visit_mor_positions(&self.main.content.content, &mut |main| rows.emit(main))?;
        rows.finish()
    }
}
