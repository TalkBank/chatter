//! Validated and reported merge results.

use talkbank_model::model::Utterance;
use talkbank_model::{ChatFile, SpeakerCode, UtteranceIdx};

use super::Receipt;
use crate::transcript_merge::{
    BulletEdit, DonorFate, DonorIdx, DraftOrderReview, GemExteriorPlacement, MediaSettlement,
    MergeOrigin, NoCallerReason, OrderDecision, OutputIdx, OutputUtterance, ReferenceFate,
    ReferenceIdx, TimingObligation,
};

/// A merged transcript together with the receipt of every utterance in it.
///
/// # Why the merge returns this rather than a bare `ChatFile`
///
/// [`merge_chat_files`](crate::transcript_merge::merge_chat_files) assigns
/// each selected utterance its source ordinal before admitting it to a
/// forward-only stream. Assembly consumes the whole
/// utterance with that origin. Returning only the file would discard this
/// evidence and force callers to reconstruct identity from speaker and timing,
/// which need not uniquely identify an utterance.
///
/// # The invariant, and where it is enforced
///
/// There is exactly one [`OutputUtterance`] per output utterance, in the same
/// order. That is constructed by ordered assembly: each utterance and its
/// receipt are emitted together, and a draft can neither add, remove nor
/// reorder either. The assembled model must also pass validation before this
/// state is constructed.
///
/// `R` is the caller's own [bullet edit reason](crate::transcript_merge::CallerEditReason).
/// A merge that never edits uses the default, [`NoCallerReason`].
///
/// Prefer [`Merged::utterances_with_origin`] to pairing the receipt with the
/// file by hand: zipping [`Merged::utterances`] against `file().lines()`
/// type-checks and is wrong by the number of header lines.
#[derive(Debug, Clone)]
pub struct Merged<R = NoCallerReason> {
    file: talkbank_model::validation::ValidChatFile,
    receipt: Receipt<R>,
    media_settlement: Option<MediaSettlement>,
}

impl<R> Merged<R> {
    pub(super) fn admit(
        file: talkbank_model::validation::ValidChatFile,
        receipt: Receipt<R>,
        media_settlement: Option<MediaSettlement>,
    ) -> Self {
        Self {
            file,
            receipt,
            media_settlement,
        }
    }

    /// The receipt of every output utterance, in output order: its origin,
    /// how it differs from its source, and the recorded decisions about its
    /// place. Index `n` describes output utterance `n`.
    #[must_use]
    pub fn utterances(&self) -> &[OutputUtterance<R>] {
        &self.receipt.utterances
    }

    /// End-of-line bullets replaced or withdrawn on the draft before
    /// validation, with their output positions, in output order. Empty for
    /// every merge whose draft was not edited. A view of
    /// [`Merged::utterances`].
    pub fn bullet_edits(&self) -> impl Iterator<Item = (OutputIdx, &BulletEdit<R>)> {
        self.receipt.bullet_edits()
    }

    /// Section placements the explicitly enabled flagged draft order made.
    /// Ambiguous utterance pairs are recorded as an
    /// [`OrderGuess`](crate::transcript_merge::OrderGuess) on
    /// the later output utterance (see [`OutputUtterance::order_decisions`]).
    pub fn draft_order_reviews(&self) -> &[DraftOrderReview] {
        &self.receipt.draft_order_reviews
    }

    /// The inputs' speaker timing findings admitted as obligations, with
    /// their output positions, all discharged (validation refuses otherwise).
    /// A repair that discharged one is the [`BulletEdit`] of the output it
    /// names, whose [`BulletEditReason::Repairs`](crate::transcript_merge::BulletEditReason::Repairs)
    /// cites the draft's finding.
    #[must_use]
    pub fn timing_obligations(&self) -> &[TimingObligation] {
        &self.receipt.timing_obligations
    }

    /// The latest successful `@Media` settlement from the draft.
    #[must_use]
    pub const fn media_settlement(&self) -> Option<&MediaSettlement> {
        self.media_settlement.as_ref()
    }

    /// Recorded strict exterior relations under the caller's opt-in gem
    /// policy, in output order. A view of [`Merged::utterances`].
    pub fn gem_exterior_placements(&self) -> impl Iterator<Item = &GemExteriorPlacement> {
        self.receipt
            .utterances
            .iter()
            .flat_map(OutputUtterance::order_decisions)
            .filter_map(|decision| match decision {
                OrderDecision::GemExterior(placement) => Some(placement),
                OrderDecision::Guess(_) => None,
            })
    }

    /// Each output utterance with where it came from, in output order.
    ///
    /// The accessor to reach for: it cannot be mis-paired, because the pairing
    /// is done here rather than by the caller.
    pub fn utterances_with_origin(&self) -> impl Iterator<Item = (&Utterance, MergeOrigin)> {
        self.file
            .document()
            .utterances()
            .zip(self.receipt.origins())
    }

    /// Where each output utterance came from, in output order. A view of
    /// [`Merged::utterances`].
    pub fn origins(&self) -> impl Iterator<Item = MergeOrigin> + '_ {
        self.receipt.origins()
    }

    /// What became of every File 1 utterance, in file order.
    ///
    /// Indexed by File 1's own `utterances()` ordinal, so
    /// `reference_fates()[n]` is the fate of File 1 utterance `n` and lines up
    /// with the ordinal in a [`MergeOrigin::Retained`].
    #[must_use]
    pub fn reference_fates(&self) -> &[ReferenceFate] {
        &self.receipt.reference_fates
    }

    /// The fate of one File 1 utterance, or `None` if there is no such
    /// utterance. The pointwise query, in O(1).
    #[must_use]
    pub fn reference_fate(&self, index: ReferenceIdx) -> Option<&ReferenceFate> {
        self.receipt.reference_fates.get(index.utterance().raw())
    }

    /// File 1 utterances dropped because their speaker is not retained, in
    /// file order.
    ///
    /// Derived from [`Merged::reference_fates`] rather than stored beside it,
    /// so the two cannot disagree.
    pub fn dropped_not_retained(&self) -> impl Iterator<Item = ReferenceIdx> + '_ {
        self.receipt
            .reference_fates
            .iter()
            .enumerate()
            .filter(|(_, fate)| matches!(fate, ReferenceFate::DroppedNotRetained { .. }))
            .map(|(index, _)| ReferenceIdx::new(UtteranceIdx::new(index)))
    }

    /// The distinct speakers whose File 1 utterances were dropped, with how
    /// many each lost, in first-appearance order.
    ///
    /// The reporting question, answered from the merge's own record. A caller
    /// does not need File 1 to ask it, which is the point: resolving ordinals
    /// against a `ChatFile` the caller happens to hold is how a report ends up
    /// describing the wrong file.
    pub fn dropped_speakers(&self) -> Vec<(SpeakerCode, usize)> {
        let mut counts: Vec<(SpeakerCode, usize)> = Vec::new();
        for fate in &self.receipt.reference_fates {
            // Exhaustive, not `let ... else`: a third variant must be decided
            // here rather than falling through a `continue`.
            let speaker = match fate {
                ReferenceFate::DroppedNotRetained { speaker } => speaker,
                ReferenceFate::Retained => continue,
            };
            match counts.iter_mut().find(|(code, _)| code == speaker) {
                Some((_, count)) => *count += 1,
                None => counts.push((speaker.clone(), 1)),
            }
        }
        counts
    }

    /// What became of every donor utterance, in donor order.
    ///
    /// Indexed by the donor's own `utterances()` ordinal, so
    /// `donor_fates()[n]` is the fate of donor utterance `n`.
    #[must_use]
    pub fn donor_fates(&self) -> &[DonorFate] {
        &self.receipt.donor_fates
    }

    /// The fate of one donor utterance, or `None` if the donor has no such
    /// utterance.
    ///
    /// The pointwise query, in O(1). It is what lets a consumer tell an
    /// utterance kept out BY POLICY from one that went missing, which an
    /// absence from [`Merged::origins`] alone cannot express.
    #[must_use]
    pub fn donor_fate(&self, index: DonorIdx) -> Option<&DonorFate> {
        self.receipt.donor_fates.get(index.utterance().raw())
    }

    /// Donor utterances the `retain` filter kept out, in donor order.
    ///
    /// Derived from [`Merged::donor_fates`] rather than stored beside it, so
    /// the two cannot disagree.
    ///
    /// Named for the one axis it covers. Its File 1 counterpart is
    /// [`Merged::dropped_not_retained`].
    ///
    /// THE BOUNDARY: utterance-level provenance is TOTAL over both inputs,
    /// and HEADER-level provenance is absent. Under that line sit a donor
    /// `@Participants` / `@ID` row deduped against a vestigial File 1
    /// declaration, which is a judgement rather than a flat policy, and donor
    /// headers other than `@ID` and `@Comment`.
    ///
    /// Tier stripping is reported, not omitted: see
    /// [`InsertedUtterance::dependent_tiers`](crate::transcript_merge::InsertedUtterance::dependent_tiers).
    pub fn excluded_by_retain(&self) -> impl Iterator<Item = DonorIdx> + '_ {
        self.receipt
            .donor_fates
            .iter()
            .enumerate()
            .filter(|(_, fate)| matches!(fate, DonorFate::ExcludedByRetain))
            .map(|(index, _)| DonorIdx::new(UtteranceIdx::new(index)))
    }

    /// Hand every File 1 utterance the merge dropped to `sink`, and yield the
    /// file.
    ///
    /// THE ONLY ROUTE from a merge to a serializable file, and that is the
    /// point rather than ceremony. Dropping a File 1 speaker empties it while
    /// its `@Participants` row survives, so a consumer that never looks is a
    /// consumer that ships a transcript contradicted by its own header. Two
    /// commands in this workspace did exactly that until they were fixed by
    /// hand, one at a time; a third consumer would have repeated it, because
    /// nothing but prose said the obligation existed.
    ///
    /// A caller that genuinely wants silence writes `report(|_| {})`, which is
    /// an explicit and greppable act rather than an omission.
    #[must_use]
    pub fn report(self, mut sink: impl FnMut(&SpeakerCode, usize)) -> Reported {
        for (speaker, count) in self.dropped_speakers() {
            sink(&speaker, count);
        }
        Reported(self.file)
    }
}

/// A merged transcript whose notices have been offered to a sink.
///
/// The existence of one of these is the proof that [`Merged::report`] ran. It
/// has no other constructor, so "serialize a merge without ever asking what it
/// dropped" is not a thing that can be written.
#[derive(Debug, Clone)]
pub struct Reported(talkbank_model::validation::ValidChatFile);

impl Reported {
    /// Consume the validated result into an editable model. Any subsequent
    /// edit requires fresh validation before publication.
    #[must_use]
    pub fn into_file(self) -> ChatFile {
        self.0.into_unchecked()
    }

    /// The merged, validated transcript, borrowed: it reads as a
    /// [`ChatFile`] and writes as a valid transcript.
    #[must_use]
    pub fn file(&self) -> &talkbank_model::validation::ValidChatFile {
        &self.0
    }
}
