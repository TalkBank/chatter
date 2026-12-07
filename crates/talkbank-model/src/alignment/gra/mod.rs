//! `%mor`-to-`%gra` alignment orchestration.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Word_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier>
//!
//! This module aligns `%mor` chunk indices against `%gra` relation indices and
//! emits placeholder rows when counts diverge, allowing downstream diagnostics
//! to report precise mismatch positions.

mod rows;
mod types;

pub(crate) use rows::MorChunkInventory;
pub use rows::{GraAlignment, GraCardinality, align_mor_to_gra};
pub use types::GraAlignmentPair;

mod pairing;
pub use pairing::{
    GraDependencies, GraDependency, GraDependencyError, GraDependencyTarget, GraDependent,
    GraNeighborhood, GraNeighborhoodHead, GraNodeId, GraPairing, GraPairingUnavailable, GraTable,
    GraTableRow,
};
