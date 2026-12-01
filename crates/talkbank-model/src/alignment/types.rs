//! Common index-pair primitives shared by tier-alignment passes.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Word_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier>

use schemars::JsonSchema;
use talkbank_derive::SpanShift;

/// One positional mapping entry between a source tier and a target tier.
///
/// Most entries are complete `Some -> Some` matches. Placeholder entries with
/// one `None` preserve mismatch shape (extra/missing units) so diagnostics can
/// still report concrete positions for both tiers.
///
/// # Typed variants
///
/// `AlignmentPair` is generic over the source and target index types so a
/// per-tier result type can declare the concrete index space without writing
/// its own pair struct:
///
/// - `AlignmentPair<MainWordIndex, MorItemIndex>`, main↔`%mor`
/// - `AlignmentPair<MainWordIndex, PhoItemIndex>`, main↔`%pho`
/// - `AlignmentPair<MainWordIndex, ModItemIndex>`, main↔`%mod`
/// - `AlignmentPair<MainWordIndex, SinItemIndex>`, main↔`%sin`
///
/// `%gra` is a `%mor`↔`%gra` pairing and uses its own typed pair
/// [`GraAlignmentPair`](super::GraAlignmentPair), not this one. `%wor` is
/// not a structural alignment, see
/// [`WorTimingSidecar`](super::WorTimingSidecar).
///
/// Every relationship states its source and target index domains explicitly.
// The schema definition is named for the two index spaces, so each
// instantiation says which relation its rows belong to.
#[derive(
    Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, JsonSchema, SpanShift,
)]
#[schemars(rename = "{S}To{T}AlignmentPair")]
pub struct AlignmentPair<S, T> {
    /// Index in the source tier (for example the main tier), or `None` for placeholder rows.
    pub source_index: Option<S>,
    /// Index in the target tier (for example `%mor`/`%pho`/`%wor`), or `None` for placeholders.
    pub target_index: Option<T>,
}

impl<S, T> AlignmentPair<S, T> {
    /// Builds one alignment row from optional source/target indices.
    ///
    /// Callers usually pass two `Some` values for normal matches, or one `None`
    /// when recording an insertion/deletion style mismatch.
    pub const fn new(source_index: Option<S>, target_index: Option<T>) -> Self {
        Self {
            source_index,
            target_index,
        }
    }

    /// Returns `true` when this row is a concrete one-to-one match.
    ///
    /// Complete rows are the ones eligible for downstream pairwise joins.
    pub const fn is_complete(&self) -> bool {
        self.source_index.is_some() && self.target_index.is_some()
    }
}

/// The generic `IndexPair` trait uses raw `usize` source/target indices so
/// tier-agnostic algorithms can inspect relationship coordinates. Editor views
/// retain domain-specific payloads and typed indices through admission.
/// The bound `Copy + From<usize> + Into<usize>` is satisfied
/// by `usize` itself and by every domain index newtype in
/// [`super::indices`].
impl<S, T> super::traits::IndexPair for AlignmentPair<S, T>
where
    S: Copy + From<usize> + Into<usize>,
    T: Copy + From<usize> + Into<usize>,
{
    fn source(&self) -> Option<usize> {
        self.source_index.map(Into::into)
    }

    fn target(&self) -> Option<usize> {
        self.target_index.map(Into::into)
    }
}
