//! Coordinate spaces and per-input fates for structural merge.

use talkbank_model::{SpeakerCode, UtteranceIdx};

/// An utterance ordinal in FILE 1's `utterances()` sequence.
///
/// A newtype over [`UtteranceIdx`] rather than the bare model type, because
/// this merge handles two files and their ordinals are different spaces. While
/// both were `UtteranceIdx`, `reference_fate` and `donor_fate` had identical
/// signatures, so handing one a `dropped_not_retained()` ordinal and the other
/// an `excluded_by_retain()` one compiled and answered about the wrong file:
/// not `None`, but a confident wrong fate. Only this module mints these, in
/// the two walks that enumerate each file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ReferenceIdx(UtteranceIdx);

impl ReferenceIdx {
    /// Name an utterance of File 1 by ordinal.
    ///
    /// Public because a consumer legitimately asks about an ordinal it
    /// computed. Minting one is a deliberate act naming the file; what the
    /// newtype prevents is the accidental case, where an ordinal obtained from
    /// one side is passed to the other side's accessor and answers confidently
    /// about the wrong file.
    #[must_use]
    pub fn new(index: UtteranceIdx) -> Self {
        Self(index)
    }

    /// The underlying utterance ordinal, for indexing File 1.
    #[must_use]
    pub fn utterance(self) -> UtteranceIdx {
        self.0
    }
}

/// An utterance ordinal in FILE 2's `utterances()` sequence.
///
/// The donor counterpart of [`ReferenceIdx`]; see there for why the two spaces
/// are different types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DonorIdx(UtteranceIdx);

impl DonorIdx {
    /// Name an utterance of File 2 by ordinal.
    ///
    /// Public because a consumer legitimately asks about an ordinal it
    /// computed. Minting one is a deliberate act naming the file; what the
    /// newtype prevents is the accidental case, where an ordinal obtained from
    /// one side is passed to the other side's accessor and answers confidently
    /// about the wrong file.
    #[must_use]
    pub fn new(index: UtteranceIdx) -> Self {
        Self(index)
    }

    /// The underlying utterance ordinal, for indexing File 2.
    #[must_use]
    pub fn utterance(self) -> UtteranceIdx {
        self.0
    }
}

/// An utterance ordinal in the MERGED file's `utterances()` sequence: the
/// position of one output utterance.
///
/// The third position space beside [`ReferenceIdx`] and [`DonorIdx`], and the
/// one a draft edit names. Output positions are also the positions a
/// [`talkbank_model::validation::SpeakerTimingFinding`] of the draft carries,
/// because the draft's utterances are the output utterances in order; that is
/// how [`MergeDraft::repair_terminal_bullet`](super::MergeDraft::repair_terminal_bullet)
/// finds its target from a finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OutputIdx(UtteranceIdx);

impl OutputIdx {
    /// Name an output utterance by ordinal.
    ///
    /// Public for the same reason as [`ReferenceIdx::new`]: a consumer
    /// legitimately names an output it counted. Minting one names the merged
    /// file; the newtype keeps an output ordinal from being passed where an
    /// input ordinal belongs.
    #[must_use]
    pub fn new(index: UtteranceIdx) -> Self {
        Self(index)
    }

    /// The underlying utterance ordinal, for indexing the merged file or
    /// [`Merged::utterances`](super::Merged::utterances).
    #[must_use]
    pub fn utterance(self) -> UtteranceIdx {
        self.0
    }
}

impl std::fmt::Display for OutputIdx {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// Where one output utterance came from.
///
/// The ordinal is over the source file's own `utterances()` sequence, which is
/// the space consumers reason in. Resolving one back to an utterance costs a
/// walk: `ChatFile` exposes `utterances()` as an iterator and has no
/// random-access accessor, so this is not an O(1) index into the input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MergeOrigin {
    /// Utterance `n` of File 1, kept because its speaker is in `retain`.
    Retained(ReferenceIdx),
    /// Utterance `n` of File 2, inserted because its speaker is not retained.
    Inserted(DonorIdx),
}

/// A reference ordinal is a retained origin. Total: it skips no invariant.
impl From<ReferenceIdx> for MergeOrigin {
    fn from(index: ReferenceIdx) -> Self {
        Self::Retained(index)
    }
}

/// A donor ordinal is an inserted origin. Total: it skips no invariant.
impl From<DonorIdx> for MergeOrigin {
    fn from(index: DonorIdx) -> Self {
        Self::Inserted(index)
    }
}

/// What became of one donor (File 2) utterance.
///
/// One entry per donor utterance, in donor order, so this IS the partition
/// rather than one half of it. An earlier version returned only the excluded
/// ordinals and proved completeness with arithmetic (`inserted + excluded ==
/// donor count`), which needed an error variant and was blind to the failure
/// that mattered: shift every ordinal by the donor's header count and the
/// counts still balance. Indexing by donor ordinal makes "unaccounted for"
/// unwritable and answers "what happened to utterance n" in O(1), which is
/// the question a consumer actually asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DonorFate {
    /// Carried into the output, under the matching `Inserted` origin.
    ///
    /// What changed on the way (stripped tiers, an edited bullet) is a fact
    /// about the output utterance, so it lives in that utterance's
    /// [`InsertedUtterance`](super::InsertedUtterance) receipt, not here. It used to be a tier count on this variant,
    /// beside a bullet edit record kept elsewhere; one per-output record now
    /// says both.
    Inserted,
    /// Kept out because its speaker is in `retain`, so File 1's version wins.
    ///
    /// A variant rather than a bare "excluded" flag: a future second reason to
    /// omit a donor utterance is a new variant here, which every consumer's
    /// exhaustive match then has to acknowledge, instead of silently widening
    /// the meaning of one that already exists.
    ExcludedByRetain,
}

/// What became of one reference (File 1) utterance.
///
/// The mirror of [`DonorFate`]. It exists because the donor side was closed
/// first and the asymmetry was a real hole: a File 1 speaker outside the
/// retain set is dropped, and `AmbiguousSpeaker` does not catch it, since that
/// fires only when a code appears in BOTH files. A reference-only `MOT` with
/// `retain = [CHI]` therefore passed every precondition, kept its
/// `@Participants` row in the output, and lost every utterance silently.
// NOT `Copy`: see the `speaker` field below.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ReferenceFate {
    /// Carried into the output, under the matching `Retained` origin.
    Retained,
    /// Dropped because its speaker is not in `retain`. See the type doc.
    DroppedNotRetained {
        /// The speaker whose utterance this was.
        ///
        /// Carried because the merge HAS it at the moment it decides to drop.
        /// Recording only "dropped" makes every consumer resolve the ordinal
        /// back against a `ChatFile` it happens to hold, which is both a scan
        /// per dropped utterance and a hazard no newtype can reach: `Merged`
        /// does not own its inputs, so resolving against the WRONG file
        /// type-checks. Carrying the value deletes the resolution rather than
        /// guarding it.
        ///
        /// `SpeakerCode` is an interned `Arc<str>`, so this is a refcount bump
        /// per dropped utterance and no allocation.
        speaker: SpeakerCode,
    },
}
