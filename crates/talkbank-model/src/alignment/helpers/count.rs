//! Alignment-domain counting/extraction over main-tier content trees.
//!
//! General operations take a [`PositionalDomain`], which has no `%wor`:
//! the `%wor` count and pairing belong to `WorMainTierProjection`, and until
//! 2026-09-08 two `Wor` arms in this file computed the count a second time.
//!
//! One traversal, multiple sinks: [`count_tier_positions`] counts what
//! [`collect_tier_items`] collects, over the same walk, so the two cannot
//! disagree. Until 2026-09-08 the file carried a counting traversal and an
//! extracting traversal side by side, each with its own arms over the two
//! content enums, held equal by a test.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Phonology_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Sign_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Word_Timing_Tier>
// Every match over the content enums in this file is exhaustive, so the lint
// costs nothing today and makes it stay that way: a new `UtteranceContent` or
// `BracketedItem` variant becomes a COMPILE ERROR here rather than a silent
// `_ =>` that answers wrong. Four such catch-alls have already shipped as
// defects; see `talkbank-parser-tests/src/content_catch_alls.rs`.
#![deny(clippy::wildcard_enum_match_arm)]

use std::{convert::Infallible, ops::ControlFlow};

use super::position_word::SpokenWord;
use crate::model::{UtteranceContent, Word};

use super::domain::PositionalDomain;
use super::measurement::{Mor, Pho, Sin};
use super::positions::{AlignablePosition, PositionDomain};
mod selection;

pub(crate) use selection::MorphologyAndSignPositions;
use selection::{walk_alignable_bracketed, walk_alignable_item};

/// One extracted alignable item shown in mismatch diagnostics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TierPosition {
    /// Display text for this item (e.g., "hello", "&-um", ".")
    pub text: String,
    /// Optional description for complex items (e.g., "[/]" for retracing)
    pub description: Option<String>,
}

// ---------------------------------------------------------------------------
// Typed counts for cross-tier alignment
//
// These newtypes exist so a pipeline can't accidentally confuse "number of
// Mor-alignable words on the main tier" with "number of %mor items on the
// dependent tier". They agree on an Aligned utterance and disagree on a
// MisalignmentBug, both are interesting facts the type system must let us
// state without primitive obsession.
//
// The types are intentionally minimal: they expose only `get()` and basic
// derives. Arithmetic, serialization, and display formatting happen at the
// call site with explicit unwrapping, because any time you're doing math
// on these you are likely crossing a semantic boundary that deserves a
// comment.
// ---------------------------------------------------------------------------

/// Count of CHAT main-tier words alignable to the `%mor` dependent tier.
///
/// Produced by [`Utterance::mor_alignable_word_count`](crate::model::Utterance::mor_alignable_word_count)
/// applying the rules in `TierWord::admit`.
/// This is the **expected** size of the `%mor` tier on this utterance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MorAlignableWordCount(usize);

impl MorAlignableWordCount {
    /// Wrap a raw count.
    #[must_use]
    pub const fn new(value: usize) -> Self {
        Self(value)
    }

    /// Inner count.
    #[must_use]
    pub const fn get(self) -> usize {
        self.0
    }

    /// `true` iff this utterance has no Mor-alignable content, i.e.,
    /// `%mor` should not be produced at all (`NotApplicable`).
    #[must_use]
    pub const fn is_zero(self) -> bool {
        self.0 == 0
    }
}

impl std::fmt::Display for MorAlignableWordCount {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// Count of items on a `%mor` dependent tier.
///
/// Produced by `mor_tier.items.len()` when the tier is present. When
/// paired with a [`MorAlignableWordCount`], the two either agree
/// (Aligned) or disagree (`MisalignmentBug`); the types prevent you from
/// swapping them in the comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MorItemCount(usize);

impl MorItemCount {
    /// Wrap a raw count.
    #[must_use]
    pub const fn new(value: usize) -> Self {
        Self(value)
    }

    /// Inner count.
    #[must_use]
    pub const fn get(self) -> usize {
        self.0
    }

    /// `true` iff the tier is empty (or was absent, in which case we
    /// represent the absence as `None` at the call site, do not
    /// substitute `MorItemCount::new(0)` for a missing tier).
    #[must_use]
    pub const fn is_zero(self) -> bool {
        self.0 == 0
    }
}

impl std::fmt::Display for MorItemCount {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// Extract alignable items with their display text for a given alignment domain.
///
/// The returned sequence matches alignment traversal order and is used to build
/// human-readable mismatch diagnostics (`main` vs dependent-tier views).
#[must_use]
pub fn collect_tier_items(
    content: &[UtteranceContent],
    domain: PositionalDomain,
) -> Vec<TierPosition> {
    match domain {
        PositionalDomain::Mor => collect_for(content, Mor),
        PositionalDomain::Pho => collect_for(content, Pho),
        PositionalDomain::Sin => collect_for(content, Sin),
    }
}

fn collect_for<D: PositionDomain>(content: &[UtteranceContent], domain: D) -> Vec<TierPosition> {
    let mut items = Vec::new();
    for item in content {
        let ControlFlow::Continue(()) = walk_alignable_item(item, domain, &mut |position| {
            items.push(position.into_tier_position());
            ControlFlow::<Infallible>::Continue(())
        });
    }
    items
}

mod mor_positions;
mod phon_positions;
pub use mor_positions::{
    MorLexicalPosition, MorPosition, MorPositionPayload, try_visit_mor_positions,
    visit_mor_positions,
};
pub use phon_positions::{
    PhoPosition, SinPosition, try_visit_pho_positions, try_visit_sin_positions,
    visit_pho_positions, visit_sin_positions,
};

/// Every alignable position of `content` in `domain`, in document order,
/// with its index in the main tier's position sequence. The one place a
/// position is numbered: each indexed visitor below is a sink on it.
fn walk_indexed_positions<'a, D: PositionDomain, B>(
    content: &'a [UtteranceContent],
    domain: D,
    sink: &mut impl FnMut(crate::alignment::MainWordIndex, AlignablePosition<'a, D>) -> ControlFlow<B>,
) -> ControlFlow<B> {
    let mut next_index = 0;
    for item in content {
        walk_alignable_item(item, domain, &mut |position| {
            sink(crate::alignment::MainWordIndex::new(next_index), position)?;
            next_index += 1;
            ControlFlow::Continue(())
        })?;
    }
    ControlFlow::Continue(())
}

/// A spoken word and its owning phonology position. Words inside an atomic
/// phonological group share a position; pauses still consume their own slots.
pub struct PhoWordPosition<'main> {
    index: crate::alignment::MainWordIndex,
    word: SpokenWord<'main, Pho>,
}

impl<'main> PhoWordPosition<'main> {
    /// Index of the owning unit in the complete phonology sequence.
    #[must_use]
    pub const fn index(&self) -> crate::alignment::MainWordIndex {
        self.index
    }
    /// Spoken word; editorial replacement targets are not phonology input.
    #[must_use]
    pub const fn word(&self) -> &'main Word {
        self.word.word()
    }
}

/// Visit spoken words with their phonology positions through the alignment
/// owner's traversal. This establishes membership, not dependent-tier agreement.
pub fn visit_pho_words<'main>(
    content: &'main [UtteranceContent],
    sink: &mut impl FnMut(PhoWordPosition<'main>),
) {
    let ControlFlow::Continue(()) = walk_indexed_positions(content, Pho, &mut |index, position| {
        visit_position_words(position, index, sink);
        ControlFlow::<Infallible>::Continue(())
    });
}

fn visit_position_words<'main>(
    position: AlignablePosition<'main, Pho>,
    index: crate::alignment::MainWordIndex,
    sink: &mut impl FnMut(PhoWordPosition<'main>),
) {
    match position {
        AlignablePosition::Word(word) => sink(PhoWordPosition { index, word }),
        AlignablePosition::Atomic(group) => {
            let ControlFlow::Continue(()) =
                walk_alignable_bracketed(group.content.content.as_slice(), Pho, &mut |child| {
                    visit_position_words(child, index, sink);
                    ControlFlow::<Infallible>::Continue(())
                });
        }
        AlignablePosition::Other(_) => {}
    }
}

/// What one main-tier phonology position holds, as the main-to-IPA
/// correspondence compares it with the item at the same position of `%mod`
/// or `%pho`: a pause, which must meet a pause token there, or anything else
/// (a word or an atomic phonological group), which must not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PhoSlot {
    /// A pause, at the top level or inside a group.
    Pause,
    /// A spoken unit: a word or an atomic group.
    Unit,
}

/// Visit every phonology position of the main tier with its index and what
/// it holds: another sink on the walk that [`count_tier_positions`] counts,
/// so the slots visited are the slots counted.
pub(crate) fn visit_pho_slots(
    content: &[UtteranceContent],
    sink: &mut impl FnMut(crate::alignment::MainWordIndex, PhoSlot),
) {
    let ControlFlow::Continue(()) = walk_indexed_positions(content, Pho, &mut |index, position| {
        let slot = match position {
            AlignablePosition::Other(_) => PhoSlot::Pause,
            AlignablePosition::Word(_) | AlignablePosition::Atomic(_) => PhoSlot::Unit,
        };
        sink(index, slot);
        ControlFlow::<Infallible>::Continue(())
    });
}

/// Count alignable units for a given alignment domain.
///
/// This is the fast path for preflight length checks before building richer
/// positional mismatch details: the walk of [`collect_tier_items`] with a
/// counter for a sink.
#[must_use]
pub fn count_tier_positions(content: &[UtteranceContent], domain: PositionalDomain) -> usize {
    match domain {
        PositionalDomain::Mor => count_for(content, Mor),
        PositionalDomain::Pho => count_for(content, Pho),
        PositionalDomain::Sin => count_for(content, Sin),
    }
}

fn count_for<D: PositionDomain>(content: &[UtteranceContent], domain: D) -> usize {
    let mut count = 0usize;
    for item in content {
        let ControlFlow::Continue(()) = walk_alignable_item(item, domain, &mut |_| {
            count += 1;
            ControlFlow::<Infallible>::Continue(())
        });
    }
    count
}
