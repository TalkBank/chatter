//! Main-tier to `%mor` alignment retains completed counts and immutable rows.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use super::helpers::{MorAlignableWordCount, MorItemCount};
use super::indices::{MainWordIndex, MorItemIndex};
use super::positional::Correspondence;
use super::types::AlignmentPair;
use crate::ParseError;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::SpanShift;

mod compute;
mod pairing;
pub(crate) use compute::MainMorphologyPositions;
pub use compute::align_main_to_mor;
pub use pairing::{MorItemPosition, MorPairing, MorPairingRow, MorPairingUnavailable};

/// Typed pair for the main↔`%mor` alignment.
///
/// Target is a `%mor` **item** position ([`MorItemIndex`]), not a
/// `%mor` **chunk** position, the compiler rejects mixing with
/// [`MorChunkIndex`](crate::alignment::indices::MorChunkIndex), which
/// lives in `%gra` space and is a structurally different sequence
/// (items plus post-clitics plus terminator).
pub type MorAlignmentPair = AlignmentPair<MainWordIndex, MorItemIndex>;

/// Result of aligning main tier words to %mor tier morphological items.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, SpanShift)]
pub struct MorAlignment {
    /// Alignment pairs
    /// ([`MainWordIndex`]↔[`MorItemIndex`](crate::alignment::indices::MorItemIndex)).
    ///
    /// Indices are positions in the alignable content sequence.
    /// `None` in either position indicates a placeholder due to misalignment.
    #[serde(rename = "pairs")]
    #[schemars(with = "Vec<MorAlignmentPair>")]
    rows: Correspondence<MorItemIndex>,

    /// Errors produced while checking `%mor` alignment invariants.
    ///
    /// Includes count mismatches and terminator value mismatches.
    errors: Vec<ParseError>,
}

/// Populated main-word and MOR-item counts from the retained rows.
/// Imported observations establish counts without granting native provenance.
#[derive(Clone, Copy, Debug)]
pub struct MorCardinality {
    main_words: MorAlignableWordCount,
    mor_items: MorItemCount,
}
impl MorCardinality {
    /// Number of populated main-tier positions.
    #[must_use]
    pub const fn main_words(self) -> usize {
        self.main_words.get()
    }
    /// Number of populated MOR-item positions, before chunk expansion.
    #[must_use]
    pub const fn mor_items(self) -> usize {
        self.mor_items.get()
    }
}

impl MorAlignment {
    /// A parse-blocked relationship retains its finding without invented rows.
    pub(crate) fn blocked(error: ParseError) -> Self {
        Self {
            rows: Correspondence::Blocked,
            errors: vec![error],
        }
    }

    /// Stream retained rows in their actual order.
    pub fn pairs(&self) -> impl ExactSizeIterator<Item = MorAlignmentPair> + '_ {
        self.rows.pairs()
    }

    /// Read an ordinal row without constructing a vector or traversing a prefix.
    #[must_use]
    pub fn pair_at(&self, ordinal: usize) -> Option<MorAlignmentPair> {
        self.rows.pair_at(ordinal)
    }

    /// Read completed populated-side counts in constant time.
    #[must_use]
    pub fn cardinality(&self) -> MorCardinality {
        let counts = self.rows.cardinality();
        MorCardinality {
            main_words: MorAlignableWordCount::new(counts.main_positions()),
            mor_items: MorItemCount::new(counts.tier_items()),
        }
    }

    /// Findings owned by the actual producer or decoded wire observation.
    #[must_use]
    pub fn errors(&self) -> &[ParseError] {
        &self.errors
    }
    /// Whether the retained diagnostic batch is empty.
    #[must_use]
    pub const fn is_error_free(&self) -> bool {
        self.errors.is_empty()
    }
}

impl PartialEq for MorAlignment {
    fn eq(&self, other: &Self) -> bool {
        self.pairs().eq(other.pairs()) && self.errors == other.errors
    }
}
impl super::traits::TierAlignmentResult for MorAlignment {
    type Pair = MorAlignmentPair;
    fn pairs(&self) -> impl ExactSizeIterator<Item = Self::Pair> + '_ {
        self.pairs()
    }
    fn errors(&self) -> &[ParseError] {
        self.errors()
    }
}
impl super::MainTierAlignment for MorAlignment {
    type Target = MorItemIndex;
    fn source_for_target(&self, target: MorItemIndex) -> Option<MainWordIndex> {
        self.rows.source_for_target(target)
    }
    fn target_for_source(&self, source: MainWordIndex) -> Option<MorItemIndex> {
        self.rows.target_for_source(source)
    }
}
