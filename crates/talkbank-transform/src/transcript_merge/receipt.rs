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
//!     O[OutputUtterance] --> R[Retained: RetainedUtterance]
//!     O --> I[Inserted: InsertedUtterance]
//!     R --> RR[reference: ReferenceIdx]
//!     R --> B[terminal bullet: BulletPreservation]
//!     I --> ID[donor: DonorIdx]
//!     I --> T[DependentTierPreservation]
//!     I --> B
//!     I --> D[OrderDecision list]
//!     B --> E[BulletEdit with reasons]
//!     E --> RS[BulletEditReason: Repairs finding or Caller reason]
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
//! not counted as stripped are the source's. The two ways an output can differ
//! are fields of the variant they can happen to: an edited terminal bullet on
//! either, stripped dependent tiers only on an [`InsertedUtterance`]. A
//! retained utterance has no tier record because nothing strips its tiers, and
//! no order decisions because every decision concerns the donor frontier.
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
//! was placed after, both by its File 1 ordinal and by its output position.
//!
//! The output position is not known when the guess is made: the frontier
//! sees two source utterances, and the reference one is emitted only as the
//! guess's own consequence. So the frontier makes a [`PendingGuess`], and the
//! emission of the reference utterance turns it into the recorded
//! [`OrderGuess`], carrying the ordinal and output position that emission
//! produced. A consumer therefore never looks the reference's output up, and
//! never reads it off the holder's position, which is a different output.

use super::{DonorIdx, GemExteriorPlacement, MergeOrigin, OutputIdx, ReferenceIdx};
use std::num::NonZeroUsize;
use talkbank_model::model::{MediaTiming, NonEmptyVec, WrittenTiming};
use talkbank_model::validation::SpeakerTimingFinding;

/// A caller's own reason for a bullet edit, for the timing decisions only the
/// caller can make (a recording length the merge never sees, a policy about
/// its own transcripts).
///
/// The merge stores the value with the edit and hands it back in the receipt;
/// it never interprets it.
pub trait CallerEditReason: Clone + std::fmt::Debug + Eq {
    /// A stable name for this reason, for a caller that stores it and queries
    /// it later. [`BulletEditReason::stored_name`] returns it as
    /// [`StoredReason::Caller`], apart from the repaired rules' names.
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
    /// The edit repairs this speaker timing finding of the draft, as the
    /// caller first observed it.
    ///
    /// Made only by [`super::MergeDraft::repair_terminal_bullet`], which edits
    /// one of the finding's two turns and admits the edit only while the
    /// finding holds (by its key); the draft refuses to validate while it
    /// still holds afterwards. A validated merge carrying this reason is
    /// therefore the proof that the finding held and no longer does.
    Repairs(SpeakerTimingFinding),
    /// The caller's own reason, stored and returned unread.
    Caller(R),
}

impl<R: CallerEditReason> BulletEditReason<R> {
    /// A stable name for this reason, tagged with which vocabulary it is
    /// from, so a repaired rule's name and a caller's name cannot be mistaken
    /// for each other whatever strings they are.
    #[must_use]
    pub fn stored_name(&self) -> StoredReason {
        match self {
            Self::Repairs(finding) => StoredReason::Repairs(finding.rule().kind().stored_name()),
            Self::Caller(reason) => StoredReason::Caller(reason.stored_name()),
        }
    }
}

/// A [`BulletEditReason`]'s stored name, with the vocabulary it is from.
///
/// Two vocabularies, two variants: a caller stores the tag beside the name
/// (or in a column of its own), so its own names never need to avoid the
/// rule names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StoredReason {
    /// A repaired rule's
    /// [`talkbank_model::validation::TimingRuleKind::stored_name`].
    Repairs(&'static str),
    /// The caller's [`CallerEditReason::stored_name`].
    Caller(&'static str),
}

/// What an edited utterance's end-of-line bullet became.
///
/// A closed set rather than an optional timing, so "the bullet is gone" is a
/// variant every consumer's match must name, not a `None` that reads like
/// "nothing was recorded".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalBulletOutcome {
    /// The bullet now carries this timing, different from the assembled one.
    Replaced(WrittenTiming),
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
    pub(super) assembled: WrittenTiming,
    pub(super) outcome: TerminalBulletOutcome,
    pub(super) reasons: NonEmptyVec<BulletEditReason<R>>,
}

impl<R> BulletEdit<R> {
    /// The timing the merge assembled, which is the source's, before any edit.
    #[must_use]
    pub fn assembled(&self) -> WrittenTiming {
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

/// What became of an inserted (donor) utterance's dependent tiers in the
/// output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DependentTierPreservation {
    /// Every dependent tier of the source, unchanged.
    Verbatim,
    /// The source's dependent tiers less this many removed by `strip_tiers`.
    /// Which kinds is the caller's: the subset of the `strip_tiers` it passed
    /// that the source carried.
    Stripped {
        /// How many tiers were removed; never zero, which is `Verbatim`.
        count: NonZeroUsize,
    },
}

impl DependentTierPreservation {
    /// The record for a source that lost `count` dependent tiers: `Verbatim`
    /// for none, `Stripped` otherwise. The one mapping from a count, so the
    /// zero case cannot be decided twice.
    #[must_use]
    pub fn removed(count: usize) -> Self {
        match NonZeroUsize::new(count) {
            None => Self::Verbatim,
            Some(count) => Self::Stripped { count },
        }
    }
}

/// What became of the source's end-of-line bullet in the output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BulletPreservation<R = NoCallerReason> {
    /// The source's bullet (or its absence), unchanged.
    Source,
    /// Edited on the draft, as this record says.
    Edited(BulletEdit<R>),
}

/// A timed utterance bounding a run of untimed ones in its own source: the
/// utterance and the interval its end-of-line bullet was admitted as.
///
/// One value carries both ends of the interval, so the merge's source walk
/// keeps the previous timed utterance as one `Option<TimedAnchor>` rather
/// than a start and an end held in two options that must be set together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimedAnchor<I> {
    pub(super) utterance: I,
    pub(super) timing: MediaTiming,
}

impl<I: Copy> TimedAnchor<I> {
    /// The timed utterance, by position in its own source.
    #[must_use]
    pub fn utterance(&self) -> I {
        self.utterance
    }

    /// Its admitted end-of-line interval.
    #[must_use]
    pub fn timing(&self) -> MediaTiming {
        self.timing
    }

    /// Its recorded start, in milliseconds: `self.timing().start_ms()`.
    #[must_use]
    pub fn start_ms(&self) -> u64 {
        self.timing.start_ms()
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
    /// The utterance carries its own end-of-line bullet, with this timing,
    /// admitted as a positive interval when the source was read.
    Timed(MediaTiming),
    /// The utterance has no bullet; only its run's anchors bound it.
    Untimed(UntimedRun<I>),
}

impl<I> SourcePosition<I> {
    /// The recorded start, for a timed utterance.
    pub(super) fn start(&self) -> Option<u64> {
        match self {
            Self::Timed(timing) => Some(timing.start_ms()),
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

/// A guess made at an ordering frontier, before the reference utterance it
/// serializes first has been emitted.
///
/// The frontier knows both source utterances but not yet where the reference
/// one lands in the output; that is known only when assembly emits it, which
/// the guess itself causes (a guess always advances the reference). So this is
/// the state before that emission, and [`PendingGuess::placed`] is the one
/// route to the recorded [`OrderGuess`].
pub(super) struct PendingGuess {
    /// The reference frontier utterance, which the guess places first.
    pub(super) reference: ReferenceIdx,
    /// The donor frontier utterance, which the guess places after it.
    pub(super) donor: DonorIdx,
    /// What the guess rests on.
    pub(super) basis: GuessBasis,
}

impl PendingGuess {
    /// The guess as recorded, once assembly has emitted the reference
    /// utterance as the retained output `reference_output`.
    ///
    /// Both positions are the emission's own, the source ordinal and the
    /// output ordinal of the one retained output it made, so the recorded
    /// guess names the output that really is that reference utterance.
    pub(super) fn placed(self, reference: ReferenceIdx, reference_output: OutputIdx) -> OrderGuess {
        OrderGuess {
            reference,
            reference_output,
            basis: self.basis,
        }
    }

    /// The refusal for this pair when no guess is recorded for it: under the
    /// strict draft order policy, which serializes nothing by convention, or
    /// should assembly ever fail to emit the reference utterance it names.
    pub(super) fn refused(&self) -> super::MergeError {
        super::MergeError::AmbiguousUtteranceOrder {
            reference: self.reference,
            donor: self.donor,
        }
    }
}

/// A placement no evidence decided: the reference utterance was serialized
/// before the donor utterance by convention.
///
/// Held only by the [`InsertedUtterance`] it places, whose
/// [`InsertedUtterance::donor`] is the donor utterance the guess is about.
/// The guess sits on that inserted (later) output; the reference utterance
/// it was ordered against is a different, earlier output, named by
/// [`OrderGuess::reference_output`]. The two need not be adjacent: one donor
/// utterance can carry guesses against several consecutive reference
/// utterances, and headers or other reference utterances may lie between.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderGuess {
    reference: ReferenceIdx,
    reference_output: OutputIdx,
    basis: GuessBasis,
}

impl OrderGuess {
    /// The reference utterance placed first, by its ordinal in File 1.
    #[must_use]
    pub fn reference(&self) -> ReferenceIdx {
        self.reference
    }

    /// Where that reference utterance stands in the output: the position of
    /// the retained output utterance this guess ordered the donor utterance
    /// against. The output there is always
    /// [`OutputUtterance::Retained`] with [`RetainedUtterance::reference`]
    /// equal to [`OrderGuess::reference`]: the merge records both from the
    /// one emission that made that output.
    ///
    /// This is not the position of the output holding the guess, which is
    /// the later, inserted, donor utterance.
    #[must_use]
    pub fn reference_output(&self) -> OutputIdx {
        self.reference_output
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

/// The receipt of one output utterance, by where it came from: its origin, how
/// it differs from its source, and the decisions about its place that
/// evidence alone does not show.
///
/// Split by origin so a record the merge cannot make has no value: a retained
/// reference utterance carries neither a dependent tier record (nothing strips
/// its tiers) nor order decisions (every decision concerns the donor
/// frontier).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputUtterance<R = NoCallerReason> {
    /// A File 1 utterance, kept because its speaker is retained.
    Retained(RetainedUtterance<R>),
    /// A donor utterance, inserted because its speaker is not retained.
    Inserted(InsertedUtterance<R>),
}

/// The receipt of a retained File 1 utterance: cloned whole, so only its
/// end-of-line bullet can differ from the source, by a draft edit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetainedUtterance<R = NoCallerReason> {
    pub(super) reference: ReferenceIdx,
    pub(super) terminal_bullet: BulletPreservation<R>,
}

impl<R> RetainedUtterance<R> {
    /// The File 1 utterance this is.
    #[must_use]
    pub fn reference(&self) -> ReferenceIdx {
        self.reference
    }

    /// What became of the source's end-of-line bullet.
    #[must_use]
    pub fn terminal_bullet(&self) -> &BulletPreservation<R> {
        &self.terminal_bullet
    }
}

/// The receipt of an inserted donor utterance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InsertedUtterance<R = NoCallerReason> {
    pub(super) donor: DonorIdx,
    pub(super) dependent_tiers: DependentTierPreservation,
    pub(super) terminal_bullet: BulletPreservation<R>,
    pub(super) order: Vec<OrderDecision>,
}

impl<R> InsertedUtterance<R> {
    /// The donor utterance this is.
    #[must_use]
    pub fn donor(&self) -> DonorIdx {
        self.donor
    }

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

    /// The decisions about its place, in the order the merge made them.
    #[must_use]
    pub fn order_decisions(&self) -> &[OrderDecision] {
        &self.order
    }
}

impl<R> OutputUtterance<R> {
    /// Where the utterance came from.
    #[must_use]
    pub fn origin(&self) -> MergeOrigin {
        match self {
            Self::Retained(retained) => MergeOrigin::Retained(retained.reference),
            Self::Inserted(inserted) => MergeOrigin::Inserted(inserted.donor),
        }
    }

    /// What became of the source's end-of-line bullet.
    #[must_use]
    pub fn terminal_bullet(&self) -> &BulletPreservation<R> {
        match self {
            Self::Retained(retained) => &retained.terminal_bullet,
            Self::Inserted(inserted) => &inserted.terminal_bullet,
        }
    }

    /// The decisions about its place, in the order the merge made them. A
    /// retained utterance has none: every decision concerns the donor
    /// frontier.
    #[must_use]
    pub fn order_decisions(&self) -> &[OrderDecision] {
        match self {
            Self::Retained(_) => &[],
            Self::Inserted(inserted) => &inserted.order,
        }
    }

    /// Its bullet edit, when it has one.
    #[must_use]
    pub fn bullet_edit(&self) -> Option<&BulletEdit<R>> {
        match self.terminal_bullet() {
            BulletPreservation::Source => None,
            BulletPreservation::Edited(edit) => Some(edit),
        }
    }

    /// Whether the output utterance is its source unchanged.
    #[must_use]
    pub fn is_verbatim(&self) -> bool {
        match self {
            Self::Retained(retained) => {
                matches!(retained.terminal_bullet, BulletPreservation::Source)
            }
            Self::Inserted(inserted) => matches!(
                (&inserted.dependent_tiers, &inserted.terminal_bullet),
                (
                    DependentTierPreservation::Verbatim,
                    BulletPreservation::Source
                )
            ),
        }
    }

    /// The bullet record a draft edit updates.
    pub(super) fn terminal_bullet_mut(&mut self) -> &mut BulletPreservation<R> {
        match self {
            Self::Retained(retained) => &mut retained.terminal_bullet,
            Self::Inserted(inserted) => &mut inserted.terminal_bullet,
        }
    }
}
