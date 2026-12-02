//! Per-output merge receipts: where each output utterance came from, how it
//! differs from its source, and what decided its place.
//!
//! # The shape
//!
//! One [`OutputUtterance`] per output utterance, in output order, is the whole
//! per-output record. It replaces four parallel vectors (origins, gem exterior
//! evidence, draft order reviews keyed by output boundary, and bullet edits
//! keyed by output ordinal) that every consumer had to keep aligned by index.
//! Per-input facts ([`super::ReferenceFate`], [`super::DonorFate`]) stay keyed
//! by input, because they also cover the inputs that produced no output.
//!
//! ```mermaid
//! flowchart LR
//!     O[OutputUtterance] --> G[origin: MergeOrigin]
//!     O --> P[Preservation]
//!     P --> T[DependentTierPreservation]
//!     P --> B[BulletPreservation]
//!     B --> E[BulletEdit with reasons]
//!     E --> RS[BulletEditReason: Repairs finding or Caller reason]
//!     O --> D[OrderDecision list]
//!     D --> X[GemExterior: decided by rule]
//!     D --> Q[Guess: no evidence ordered the pair]
//! ```
//!
//! # Preservation is stated by construction
//!
//! Assembly moves each selected source utterance into the output whole: a
//! File 1 utterance is cloned unchanged, a donor utterance is cloned and only
//! its `strip_tiers` dependent tiers are removed. A draft's only edits are to
//! the end-of-line bullet. So the main tier, its words and every dependent tier
//! not counted as stripped are the source's, and [`Preservation`] records the
//! two ways an output can differ: stripped dependent tiers, and an edited
//! terminal bullet. There is no third path, so there is no third variant.
//!
//! # Decisions and guesses
//!
//! Ordering two sources is mostly decided by evidence: source order, strict
//! timing comparisons, a caller's attested order, or the timed gem exterior
//! policy. Two placements are not decided by evidence and are recorded as a
//! [`OrderGuess`]: two utterances with the same recorded start (serialized
//! reference first), and a frontier whose timing bounds overlap under the
//! explicitly enabled flagged draft order (also serialized reference first).
//! Both always place the reference utterance first, so a guess lives on the
//! later output, the donor utterance, and names the reference utterance it
//! was placed after.

use super::{DonorIdx, GemExteriorPlacement, MergeOrigin, ReferenceIdx};
use std::num::NonZeroUsize;
use talkbank_model::model::{MediaTiming, NonEmptyVec};
use talkbank_model::validation::SpeakerTimingFinding;

/// A caller's own reason for a bullet edit, for the timing decisions only the
/// caller can make (a recording length the merge never sees, a policy about
/// its own transcripts).
///
/// The merge stores the value with the edit and hands it back in the receipt;
/// it never interprets it.
pub trait CallerEditReason: Clone + std::fmt::Debug + Eq {
    /// A stable name for this reason, for a caller that stores it and queries
    /// it later. It shares a column with [`talkbank_model::validation::TimingRule::stored_name`]
    /// in [`BulletEditReason::stored_name`], so choose names that differ from
    /// those.
    fn stored_name(&self) -> &'static str;
}

/// The caller reason of a merge that takes none: it has no values, so a
/// receipt typed with it can only hold [`BulletEditReason::Repairs`].
///
/// The default for [`super::Merged`] and [`super::MergeDraft`], so the merge
/// entry points that never edit need no annotation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoCallerReason {}

impl CallerEditReason for NoCallerReason {
    fn stored_name(&self) -> &'static str {
        match *self {}
    }
}

/// Why a bullet was edited.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BulletEditReason<R> {
    /// The edit repairs this speaker timing finding of the draft.
    ///
    /// Admitted only when the finding holds in the draft at the moment of the
    /// edit and names the edited utterance as one of its two turns; the draft
    /// refuses to validate while the finding still holds afterwards. A
    /// validated merge carrying this reason is therefore the proof that the
    /// finding held and no longer does.
    Repairs(SpeakerTimingFinding),
    /// The caller's own reason, stored and returned unread.
    Caller(R),
}

impl<R: CallerEditReason> BulletEditReason<R> {
    /// A stable name for this reason: the repaired rule's
    /// [`talkbank_model::validation::TimingRule::stored_name`], or the caller's
    /// own [`CallerEditReason::stored_name`].
    #[must_use]
    pub fn stored_name(&self) -> &'static str {
        match self {
            Self::Repairs(finding) => finding.rule().stored_name(),
            Self::Caller(reason) => reason.stored_name(),
        }
    }
}

/// What an edited utterance's end-of-line bullet became.
///
/// A closed set rather than an optional timing, so "the bullet is gone" is a
/// variant every consumer's match must name, not a `None` that reads like
/// "nothing was recorded".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalBulletOutcome {
    /// The bullet now carries this timing, different from the assembled one.
    Replaced(MediaTiming),
    /// The bullet was removed; the utterance's line and words stay.
    Withdrawn,
}

impl TerminalBulletOutcome {
    /// A stable name for this outcome, for a caller that stores it.
    #[must_use]
    pub const fn stored_name(self) -> &'static str {
        match self {
            Self::Replaced(_) => "replaced",
            Self::Withdrawn => "withdrawn",
        }
    }
}

/// One end-of-line bullet replaced or withdrawn on a [`super::MergeDraft`]
/// before validation.
///
/// Recorded by the draft's edit methods themselves rather than by the caller,
/// so the record cannot be forgotten or disagree with the file. It lives in the
/// [`OutputUtterance`] it describes, which names the output and its origin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BulletEdit<R = NoCallerReason> {
    pub(super) assembled: MediaTiming,
    pub(super) outcome: TerminalBulletOutcome,
    pub(super) reasons: NonEmptyVec<BulletEditReason<R>>,
}

impl<R> BulletEdit<R> {
    /// The timing the merge assembled, which is the source's, before any edit.
    #[must_use]
    pub fn assembled(&self) -> MediaTiming {
        self.assembled
    }

    /// What the bullet became after the last edit.
    #[must_use]
    pub fn outcome(&self) -> TerminalBulletOutcome {
        self.outcome
    }

    /// The reason given with each edit of this bullet since its assembled
    /// timing, in edit order. Never empty: every edit carries one.
    #[must_use]
    pub fn reasons(&self) -> &NonEmptyVec<BulletEditReason<R>> {
        &self.reasons
    }
}

/// What became of the source's dependent tiers in the output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DependentTierPreservation {
    /// Every dependent tier of the source, unchanged.
    Verbatim,
    /// The source's dependent tiers less this many removed by `strip_tiers`
    /// (donor utterances only). Which kinds is the caller's: the subset of
    /// the `strip_tiers` it passed that the source carried.
    Stripped {
        /// How many tiers were removed; never zero, which is `Verbatim`.
        count: NonZeroUsize,
    },
}

/// What became of the source's end-of-line bullet in the output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BulletPreservation<R = NoCallerReason> {
    /// The source's bullet (or its absence), unchanged.
    Source,
    /// Edited on the draft, as this record says.
    Edited(BulletEdit<R>),
}

/// How an output utterance differs from its source, which is the whole of
/// what the merge can change about it.
///
/// The main tier's speaker, words and terminator are always the source's;
/// see the module documentation for why that holds by construction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preservation<R = NoCallerReason> {
    pub(super) dependent_tiers: DependentTierPreservation,
    pub(super) terminal_bullet: BulletPreservation<R>,
}

impl<R> Preservation<R> {
    /// What became of the source's dependent tiers.
    #[must_use]
    pub fn dependent_tiers(&self) -> DependentTierPreservation {
        self.dependent_tiers
    }

    /// What became of the source's end-of-line bullet.
    #[must_use]
    pub fn terminal_bullet(&self) -> &BulletPreservation<R> {
        &self.terminal_bullet
    }

    /// Whether the output utterance is its source unchanged.
    #[must_use]
    pub fn is_verbatim(&self) -> bool {
        matches!(
            (&self.dependent_tiers, &self.terminal_bullet),
            (
                DependentTierPreservation::Verbatim,
                BulletPreservation::Source
            )
        )
    }
}

/// A timed utterance bounding a run of untimed ones in its own source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimedAnchor<I> {
    pub(super) utterance: I,
    pub(super) start_ms: u64,
}

impl<I: Copy> TimedAnchor<I> {
    /// The timed utterance, by position in its own source.
    #[must_use]
    pub fn utterance(&self) -> I {
        self.utterance
    }

    /// Its recorded start, in milliseconds.
    #[must_use]
    pub fn start_ms(&self) -> u64 {
        self.start_ms
    }
}

/// A run of consecutive untimed selected utterances in one source, with the
/// timed utterances on either side. Headers between them do not end a run;
/// utterances the merge did not select are not counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UntimedRun<I> {
    pub(super) previous: Option<TimedAnchor<I>>,
    pub(super) next: Option<TimedAnchor<I>>,
    pub(super) length: NonZeroUsize,
}

impl<I: Copy> UntimedRun<I> {
    /// The nearest earlier timed utterance of the same source; `None` when the
    /// run opens the source.
    #[must_use]
    pub fn previous(&self) -> Option<TimedAnchor<I>> {
        self.previous
    }

    /// The nearest later timed utterance of the same source; `None` when the
    /// run closes the source.
    #[must_use]
    pub fn next(&self) -> Option<TimedAnchor<I>> {
        self.next
    }

    /// How many untimed utterances the run holds.
    #[must_use]
    pub fn length(&self) -> NonZeroUsize {
        self.length
    }
}

/// What a source said about one utterance's place on the timeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourcePosition<I> {
    /// The utterance carries its own recorded start.
    Timed {
        /// Recorded start, in milliseconds.
        start_ms: u64,
    },
    /// The utterance has no bullet; only its run's anchors bound it.
    Untimed(UntimedRun<I>),
}

impl<I> SourcePosition<I> {
    /// The recorded start, for a timed utterance.
    pub(super) fn start(&self) -> Option<u64> {
        match self {
            Self::Timed { start_ms } => Some(*start_ms),
            Self::Untimed(_) => None,
        }
    }
}

/// What a guessed placement rested on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuessBasis {
    /// Both utterances record the same start. Either order is consistent with
    /// the recording; the merge serializes the reference first.
    EqualStart {
        /// The shared recorded start, in milliseconds.
        start_ms: u64,
    },
    /// The flagged draft order was enabled and neither source order, timing
    /// bounds nor an attested order separated the two: at least one is
    /// untimed and its run's anchors straddle the other.
    UnresolvedBounds {
        /// The reference utterance's position in its source.
        reference: SourcePosition<ReferenceIdx>,
        /// The donor utterance's position in its source.
        donor: SourcePosition<DonorIdx>,
    },
}

impl GuessBasis {
    /// A stable name for this basis, for a caller that stores it.
    #[must_use]
    pub const fn stored_name(&self) -> &'static str {
        match self {
            Self::EqualStart { .. } => "equal_start",
            Self::UnresolvedBounds { .. } => "unresolved_bounds",
        }
    }
}

/// A placement no evidence decided: the reference utterance was serialized
/// before the donor utterance by convention.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderGuess {
    pub(super) reference: ReferenceIdx,
    pub(super) donor: DonorIdx,
    pub(super) basis: GuessBasis,
}

impl OrderGuess {
    /// The reference utterance placed first.
    #[must_use]
    pub fn reference(&self) -> ReferenceIdx {
        self.reference
    }

    /// The donor utterance placed after it; the output utterance holding this
    /// guess.
    #[must_use]
    pub fn donor(&self) -> DonorIdx {
        self.donor
    }

    /// What the guess rested on.
    #[must_use]
    pub fn basis(&self) -> GuessBasis {
        self.basis
    }
}

/// One decision about where an output utterance sits relative to the other
/// source. Ordinary evidence (source order, strict timing, an attested order)
/// is not recorded here; it is visible in the sources and the output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrderDecision {
    /// Decided by the timed gem exterior policy: this donor utterance lies
    /// strictly outside the reference gem.
    GemExterior(GemExteriorPlacement),
    /// Not decided by evidence; see [`OrderGuess`].
    Guess(OrderGuess),
}

impl OrderDecision {
    /// A stable name for this decision's kind, for a caller that stores it.
    /// The detail has its own: [`super::GemExterior::stored_name`] and
    /// [`GuessBasis::stored_name`].
    #[must_use]
    pub const fn stored_name(&self) -> &'static str {
        match self {
            Self::GemExterior(_) => "gem_exterior",
            Self::Guess(_) => "guess",
        }
    }
}

/// The receipt of one output utterance: its origin, how it differs from its
/// source, and the decisions about its place that evidence alone does not
/// show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputUtterance<R = NoCallerReason> {
    pub(super) origin: MergeOrigin,
    pub(super) preservation: Preservation<R>,
    pub(super) order: Vec<OrderDecision>,
}

impl<R> OutputUtterance<R> {
    /// Where the utterance came from.
    #[must_use]
    pub fn origin(&self) -> MergeOrigin {
        self.origin
    }

    /// How it differs from its source.
    #[must_use]
    pub fn preservation(&self) -> &Preservation<R> {
        &self.preservation
    }

    /// The decisions about its place, in the order the merge made them.
    #[must_use]
    pub fn order_decisions(&self) -> &[OrderDecision] {
        &self.order
    }

    /// Its bullet edit, when it has one.
    #[must_use]
    pub fn bullet_edit(&self) -> Option<&BulletEdit<R>> {
        match &self.preservation.terminal_bullet {
            BulletPreservation::Source => None,
            BulletPreservation::Edited(edit) => Some(edit),
        }
    }
}
