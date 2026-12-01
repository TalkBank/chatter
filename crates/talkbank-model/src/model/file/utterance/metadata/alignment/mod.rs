//! Alignment metadata derivation for utterances.

mod compute;
mod diagnostics;
mod phoaln;
mod units;

pub(crate) use diagnostics::{RecoveredTier, recovered_tiers_warning};
pub(crate) use phoaln::{PhoalnSlots, PhoalnWordBinding, SourceSlotCount};
