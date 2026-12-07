//! Tier alignment module
//!
//! This module provides 1-1 alignment between tiers:
//! - Main tier → %mor tier items ([`MorAlignment`])
//! - Main tier → %pho tier items ([`PhoAlignment`]) and main tier → %mod
//!   tier items ([`ModAlignment`]): two instances of one generic result,
//!   [`PhonologyAlignment`], each with its own target index space
//! - Main tier → %sin tier tokens ([`SinAlignment`])
//! - %mor tier chunks → %gra tier relations ([`GraAlignment`])
//!
//! and the bindings of the Phon companion tiers to their source tiers
//! (`phon.rs`: `%modsyl` to `%mod`, `%phosyl` to `%pho`, `%phoaln` to both),
//! which are not main-tier alignments and use their own index spaces.
//!
//! # Alignment Rules
//!
//! ## Main → %mor Alignment
//! - Each alignable unit in main tier corresponds to exactly one %mor item
//! - Alignable content: words, tag markers, groups (recursively), replacements
//! - Excluded: retraces, repeats, scoped annotations themselves
//!
//! ## Main → %pho Alignment
//! - Each alignable unit in main tier corresponds to exactly one token
//! - Alignable content: words, tag markers, groups (recursively), replacements
//! - Count mismatches reported as E714 (too few) / E715 (too many)
//! - With equal counts, each main-tier pause must meet a pause token at the
//!   same position, and a pause token a main-tier pause: E775 otherwise
//!   (never added to a count mismatch)
//!
//! ## Main → %mod Alignment
//! - Same structural rules as %pho, but %mod = target/model pronunciation
//! - The result is [`ModAlignment`], whose targets are [`ModItemIndex`]:
//!   a `%mod` position cannot be read against the `%pho` tier. The codes
//!   and wording come from the tier's source tag ([`PhonSource`]):
//!   E733 (too few) / E734 (too many), and E775 for a misplaced pause
//!
//! ## Main ↔ %wor (timing sidecar, not an alignment)
//! - `%wor` is **not** a structural alignment tier. It is a timing sidecar:
//!   bullets attached to the subset of main-tier words that passed the
//!   Wor-domain filter at `align` time.
//! - Expressed as [`WorTimingSidecar`] (see `wor.rs`), not a `TierAlignmentResult`.
//! - [`WorTimingBinding`] places required words and explicitly supplied
//!   `xxx` under the named membership policy, withholding timing slots.
//! - [`WorTimingCorrespondence`] then compares `%wor` display tokens with the
//!   canonical tokens derived from the main tier. Only `Corroborated` exposes
//!   timing. `%wor` text can refuse reuse but never becomes lexical authority.
//! - No positional indexing is defined when filtered counts differ; this
//!   is the normal state of any transcript edited without re-running `align`.
//! - Count drift and unplaced `xxx` are structural sidecar outcomes.
//!   `%wor` placement is independent of CHAT validity.
//! - `%wor` is a timing sidecar, not a positional alignment like `%pho`: a
//!   drifted `%wor` tier is a data state of an edited transcript, not an
//!   error in it.
//!
//! ## Main → %sin Alignment
//! - Each alignable unit in main tier corresponds to exactly one gesture/sign token
//! - Alignable content: same as %pho alignment
//!
//! ## %mor → %gra Alignment
//! - Each %mor chunk corresponds to exactly one %gra relation
//! - Chunks != Items: clitics create additional chunks!
//! - Example: `pro|it~v|be&PRES` creates 2 chunks (pre-clitic + main)
//!
//! # Example
//!
//! Given typed main and MOR tiers, inspect the alignment result. Parsing belongs
//! to `talkbank-parser`, not this model crate; callers must also respect the
//! utterance's parse-health before relying on cross-tier alignment.
//!
//! ```
//! use talkbank_model::{MainTier, MorTier};
//! use talkbank_model::alignment::align_main_to_mor;
//! # fn inspect(main: &MainTier, mor: &MorTier) {
//!
//! let alignment = align_main_to_mor(main, mor);
//! for error in alignment.errors() {
//!     eprintln!("{error:?}");
//! }
//! # }
//! ```
//!
//! # Implementation Notes
//!
//! - Alignment counts alignable content recursively
//! - `%wor` slot membership is its own policy ([`WorSlotMembershipPolicy`]);
//!   it is not the `%pho` rule
//! - A new aligned tier needs its result in `AlignmentSet`, its unit
//!   inventory in `AlignmentUnits` and tests of both
//!
//! # Parse-Health Gating Rules
//!
//! - Alignment must consult utterance parse-health before reporting mismatch errors
//! - If a dependent tier domain is parse-tainted, suppress mismatch diagnostics for that domain pair
//! - Main-tier taint blocks main-dependent alignments but not unrelated dependent-dependent checks
//!   (e.g., %mor <-> %gra)
//! - Add targeted tests whenever alignment gating semantics change
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Word_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier>

mod format;
pub(crate) use format::{Ordinal, join_with_and, location_of, unknown_alignment_warning};
mod gra;
pub mod helpers;
/// Typed index-space newtypes, one per sequence an alignment or a Phon
/// binding points into: main-tier words, `%mor` items and chunks, `%gra`
/// relations, `%pho`, `%mod` and `%sin` items, and the words of the
/// syllabification and `%phoaln` tiers.
///
/// See the module-level docs: these types distinguish positions that all
/// used to be `usize`, where a chunk index read as an item index compiled
/// and answered wrong.
pub mod indices;
mod mor;
mod mor_gra_construction;
mod pho;
mod positional;
mod positional_pairing;
pub use positional_pairing::{NativePairing, PhoPairing, PositionalRow, SinPairing};
mod row_cursor;
pub use positional::MainTierAlignment;
mod phon;
mod sin;
pub mod traits;
mod types;
mod wor;

// Re-export public API
pub use crate::model::dependent_tier::{
    ModSource, PhoSource, PhonItemIndex, PhonSource, PhonologyTierRef,
};
pub(crate) use gra::MorChunkInventory;
pub use gra::{
    GraAlignment, GraAlignmentPair, GraCardinality, GraDependencies, GraDependency,
    GraDependencyError, GraDependencyTarget, GraDependent, GraNeighborhood, GraNeighborhoodHead,
    GraNodeId, GraPairing, GraPairingUnavailable, GraTable, GraTableRow, align_mor_to_gra,
};
pub use helpers::{PositionalDomain, TierDomain, walk_words, walk_words_mut};
pub use indices::{
    GraDigitRejection, GraHeadRef, GraIndex, GraIndexRejection, MainWordIndex, ModItemIndex,
    MorChunkIndex, MorItemIndex, PhoItemIndex, PhoalnWordIndex, SemanticWordIndex1,
    SemanticWordIndexError, SinItemIndex, SylWordIndex,
};
pub(crate) use mor::MainMorphologyPositions;
pub use mor::{
    MorAlignment, MorCardinality, MorItemPosition, MorPairing, MorPairingRow,
    MorPairingUnavailable, align_main_to_mor,
};
pub use mor_gra_construction::{MorGraConstructionError, MorGraTerminatorSlot, try_align_mor_gra};
pub(crate) use pho::MainPhonologyPositions;
pub use pho::{ModAlignment, PhoAlignment, PhonologyAlignment, align_main_to_pho};
pub(crate) use phon::PhoalnExcess;
pub use phon::{
    ModsylOutcome, PhoalnBindings, PhoalnOutcome, PhoalnRow, PhoalnSlot, PhonAlignmentOutcome,
    PhonAlignmentOutcomes, PhonBinding, PhosylOutcome, SlotCountMismatch, SylBindings,
    SylCountMismatch,
};
pub(crate) use sin::MainSignPositions;
pub use sin::{SinAlignment, align_main_to_sin};
pub use traits::{AlignableTier, IndexPair, TierAlignmentResult};
pub use types::AlignmentPair;
pub(crate) use wor::ObservedWorCounts;
pub use wor::{
    CompleteWorTimingSlot, CompleteWorTimingSlots, CompleteWorTimings, CorroboratedWorTimingSlot,
    CorroboratedWorTimings, CountMatchedWorTimings, EmptyWorTimingSequence, MainWorSlotCount,
    MainWorSlotIndex, MainWorStretchCount, MainWorStretchIndex, MissingWorTimings,
    RejectedWorTimingSequence, UncorroboratedWorTimings, WorAdjacentTimingRelation, WorDurationMs,
    WorLexicalMismatch, WorMainSourceSlot, WorMainStretchDisposition, WorMainTierProjection,
    WorMediaOffsetMs, WorRecordedInterval, WorSlotIndex, WorSlotMembershipPolicy, WorSlotTiming,
    WorSourceContent, WorTierSlotCount, WorTimingBinding, WorTimingCorrespondence, WorTimingDrift,
    WorTimingHull, WorTimingSequence, WorTimingSequenceIssue, WorTimingSidecar,
    WorUntranscribedPlacement, WorUntranscribedStretch, assess_wor_timing_sequence,
    bind_wor_timing, corroborate_wor_timing, resolve_wor_timing_sidecar,
};
