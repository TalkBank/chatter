//! Alignment trait abstractions.
//!
//! These traits formalize the shared patterns across all tier alignment passes:
//!
//! - [`IndexPair`], positional index pair (source position ↔ target position)
//! - [`TierAlignmentResult`], immutable rows and diagnostics
//! - [`AlignableTier`], what a dependent tier must provide for generic positional alignment
//!
//! Native positional admission retains counts and streams correspondence for
//! `%pho`, `%mod` and `%sin`. MOR adds its terminator policy. `%wor` has a
//! separate timing sidecar.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use super::format::format_positional_mismatch;
use super::helpers::{PositionalDomain, TierPosition};
use super::positional::{Correspondence, SourceCount, TargetCount};
use crate::model::MainTier;
use crate::{ErrorCode, ParseError};

// ---------------------------------------------------------------------------
// IndexPair
// ---------------------------------------------------------------------------

/// A positional index pair mapping one source position to one target position.
///
/// Both [`AlignmentPair`](super::AlignmentPair) (main↔dependent) and
/// [`GraAlignmentPair`](super::GraAlignmentPair) (%mor↔%gra) implement this
/// trait, enabling generic code that operates on any alignment pair type.
pub trait IndexPair: Clone {
    /// Source-side index, or `None` for placeholder rows (extra target items).
    fn source(&self) -> Option<usize>;

    /// Target-side index, or `None` for placeholder rows (extra source items).
    fn target(&self) -> Option<usize>;
}

// ---------------------------------------------------------------------------
// TierAlignmentResult
// ---------------------------------------------------------------------------

/// A tier alignment result as its readers see it: rows plus diagnostics.
///
/// Every structural alignment result implements this:
/// [`MorAlignment`](super::MorAlignment),
/// [`PhonologyAlignment`](super::PhonologyAlignment) (`%pho` and `%mod`),
/// [`SinAlignment`](super::SinAlignment) and
/// [`GraAlignment`](super::GraAlignment). `%wor` is intentionally not a
/// member of this family: it is a timing sidecar, see
/// [`WorTimingSidecar`](super::WorTimingSidecar).
///
/// Producers and wire admission own construction. Consumers retain immutable
/// rows and completed findings.
pub trait TierAlignmentResult {
    /// The index pair type used by this alignment.
    type Pair: IndexPair;

    /// Immutable access to the alignment pairs.
    fn pairs(&self) -> impl ExactSizeIterator<Item = Self::Pair> + '_;

    /// Immutable access to the diagnostic errors.
    fn errors(&self) -> &[ParseError];

    /// Returns `true` when no diagnostics were emitted.
    ///
    /// This inspects diagnostics only. It does not establish that the rows
    /// came from an alignment producer or are complete.
    fn is_error_free(&self) -> bool {
        self.errors().is_empty()
    }
}

/// What a dependent tier must provide for generic 1:1 positional alignment
/// against a main tier.
///
/// Implementors provide the domain, target item count and diagnostic metadata.
/// The native admission kernel carries the resulting correspondence.
pub trait AlignableTier {
    /// Typed target (dependent-tier side) index carried by alignment
    /// pairs, e.g. [`MorItemIndex`](super::indices::MorItemIndex),
    /// [`PhoItemIndex`](super::indices::PhoItemIndex),
    /// [`SinItemIndex`](super::indices::SinItemIndex). Binding the target
    /// per-tier is what lets the compiler reject cross-tier index
    /// confusion (e.g. a `MorItemIndex` reaching a `%pho` consumer).
    type Target: Copy + From<usize> + Into<usize>;

    /// The alignment domain used for counting main-tier items.
    const DOMAIN: PositionalDomain;

    /// Display name for diagnostic messages (e.g., `"%pho tier"`).
    fn tier_name(&self) -> &str;

    /// Number of items on the target (dependent) side.
    fn target_count(&self) -> usize;

    /// Convert target items to diagnostic text for mismatch rendering.
    fn extract_target_items(&self) -> Vec<TierPosition>;

    /// Source location for error labels; an unlocated tier gets none.
    fn location(&self) -> crate::Location;

    /// Error code when the main tier has more alignable items than this tier.
    fn error_code_too_few(&self) -> ErrorCode;

    /// Error code when this tier has more items than the main tier.
    fn error_code_too_many(&self) -> ErrorCode;

    /// Suggestion text for the "too few target items" error.
    fn suggestion_too_few(&self) -> &str;

    /// Suggestion text for the "too many target items" error.
    fn suggestion_too_many(&self) -> &str;
}

/// Cardinality admission retains streamed correspondence and the count finding.
pub(super) enum PositionAdmission<I> {
    Equal(EqualPositionRows<I>),
    Unequal {
        rows: Correspondence<I>,
        error: Box<ParseError>,
    },
}

/// Positions from equal native populations. Wire rows, blocked states and
/// mismatched populations cannot reach the extra phonology checks.
pub(super) struct EqualPositionRows<I>(SourceCount<I>);

impl<I: Copy + From<usize> + Into<usize> + PartialEq> EqualPositionRows<I> {
    pub(super) fn into_rows(self) -> Correspondence<I> {
        Correspondence::computed(self.0, TargetCount::new(self.0.get()))
    }
}

/// Pair `alignable_count` main-tier positions with the tier's items by
/// position, and build the count diagnostic when the two counts differ.
///
/// The count is the caller's, so a caller that reads the main tier's
/// positions for another purpose (the phonology tiers read where the pauses
/// stand) counts them on that same walk instead of walking twice. The
/// diagnostic renders both sides, which takes a second walk of the main
/// tier, on the error path only.
pub(super) fn positional_rows<T: AlignableTier, P: AsRef<[TierPosition]>>(
    main: &MainTier,
    tier: &T,
    source_count: SourceCount<T::Target>,
    source_preview: impl FnOnce() -> P,
) -> PositionAdmission<T::Target>
where
    T::Target: PartialEq,
{
    let alignable_count = source_count.get();
    let target_count = tier.target_count();

    let (code, suggestion) = match alignable_count.cmp(&target_count) {
        std::cmp::Ordering::Equal => {
            return PositionAdmission::Equal(EqualPositionRows(source_count));
        }
        std::cmp::Ordering::Greater => (tier.error_code_too_few(), tier.suggestion_too_few()),
        std::cmp::Ordering::Less => (tier.error_code_too_many(), tier.suggestion_too_many()),
    };

    let main_items = source_preview();
    let target_items = tier.extract_target_items();
    let detailed_message = format_positional_mismatch(
        "Main tier",
        tier.tier_name(),
        main_items.as_ref(),
        &target_items,
    );

    let error = ParseError::at_location(code, main.location, detailed_message)
        .with_label_at(main.location, "Main tier")
        .with_label_at(tier.location(), tier.tier_name())
        .with_suggestion(suggestion);

    PositionAdmission::Unequal {
        rows: Correspondence::computed(source_count, TargetCount::new(target_count)),
        error: Box::new(error),
    }
}
