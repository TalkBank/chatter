//! Source coordinates for a caller-selected donor projection.

use super::*;
use ordered::SectionBracket;
use std::num::NonZeroUsize;
use talkbank_model::model::MediaTiming;
use talkbank_model::validation::{DeferredTimingChatRef, DeferredTimingDocument};
use talkbank_model::{ErrorFreeLine, ErrorFreeUtterance, SemanticEq};

/// A selected transcript bound to its original header positions and parents,
/// and to the one reference it will be merged into.
///
/// This verifies structural coordinates, not the caller's authority to omit
/// speech or the acoustic correctness of supplied segment timings. Those
/// decisions require external evidence. Output donor origins index `selected`;
/// `parents` translates them back to original utterances.
///
/// The reference is bound once, by [`Self::bind`]. Every policy attached
/// afterwards (relative order, a timed gem exterior, flagged draft order)
/// describes coordinates in that reference, and the merge functions take no
/// separate reference, so a policy cannot be applied to a reference it was
/// not established for.
pub struct SourceBoundDonorSelection<'a> {
    reference: DeferredTimingChatRef<'a>,
    original: &'a ChatFile,
    selected: DeferredTimingChatRef<'a>,
    parents: Vec<DonorIdx>,
    headers: ResolvedHeaders,
    relative_order: Option<super::relative_order::OrderConstraints>,
    timed_gem: Option<super::gem_exterior::TimedGem<'a>>,
    draft_order: super::draft_order::DraftOrderPolicy,
}

/// Header scope cannot carry a body bracket while claiming to be metadata.
#[derive(Clone, Copy)]
pub(super) enum HeaderContext {
    Opening,
    Body(SectionBracket),
}

#[derive(Default)]
struct ResolvedHeaders {
    opening: usize,
    body: Vec<HeaderRun>,
}

struct HeaderRun {
    count: NonZeroUsize,
    bracket: SectionBracket,
}

/// All pending headers since the last timed row share that predecessor and
/// await the same successor. Only resolved runs enter the stored vector.
#[derive(Default)]
struct HeaderContexts {
    resolved: ResolvedHeaders,
    pending: usize,
    previous: Option<MediaTiming>,
}

impl HeaderContexts {
    fn observe_timed(&mut self, timing: MediaTiming) -> Result<(), MergeError> {
        if self
            .previous
            .is_some_and(|before| timing.start_ms() < before.start_ms())
        {
            return Err(MergeError::InvalidDonorSelection);
        }
        self.resolve_pending(Some(timing));
        self.previous = Some(timing);
        Ok(())
    }

    fn resolve_pending(&mut self, next: Option<MediaTiming>) {
        if let Some(count) = NonZeroUsize::new(std::mem::take(&mut self.pending)) {
            self.resolved.body.push(HeaderRun {
                count,
                bracket: SectionBracket::admit(self.previous, next),
            });
        }
    }

    fn finish(mut self) -> ResolvedHeaders {
        self.resolve_pending(None);
        self.resolved
    }
}

#[derive(Clone, Copy)]
enum HeaderRegion {
    Opening,
    Body,
}

fn terminal_timing(row: ErrorFreeUtterance<'_>) -> Result<Option<MediaTiming>, MergeError> {
    row.terminal_timing()
        .map_err(|_| MergeError::InvalidDonorSelection)
}

impl<'a> SourceBoundDonorSelection<'a> {
    /// Bind every selected utterance to a nondecreasing original parent, for
    /// a merge into `reference`.
    /// Headers must survive unchanged, in order and at their source boundary.
    /// Multiple selected children may name one parent; omitted parents have no
    /// selected child. Speaker relabeling is outside this operation's contract.
    /// `reference` is not inspected here; it is held for the policies below
    /// and for the merge.
    ///
    /// Each input is valid, or valid save for timing it deferred
    /// ([`talkbank_model::ChatFile::validate_construction_deferring_timing`]).
    /// The reference's and the selection's obligations travel into the
    /// draft ([`MergeDraft::timing_obligations`],
    /// [`MergeDraft::pending_media_obligations`]). The original's are not
    /// carried: none of its content is output, and it is read here only for
    /// its coordinates and header brackets.
    pub fn bind(
        reference: &'a impl DeferredTimingDocument,
        original: &'a impl DeferredTimingDocument,
        selected: &'a impl DeferredTimingDocument,
        parents: Vec<DonorIdx>,
    ) -> Result<Self, MergeError> {
        let reference_proof = reference.deferred_timing_ref();
        let selected_proof = selected.deferred_timing_ref();
        let original = original.deferred_timing_ref();
        let mut selected_lines = selected_proof.error_free_lines().iter();
        let mut remaining_parents = parents.iter().peekable();
        let mut headers = HeaderContexts::default();
        let mut original_count = 0;
        let mut region = HeaderRegion::Opening;
        for line in original.error_free_lines().iter() {
            match line {
                ErrorFreeLine::Utterance(row) => {
                    region = HeaderRegion::Body;
                    let parent = DonorIdx::new(UtteranceIdx::new(original_count));
                    original_count += 1;
                    let parent_timing = terminal_timing(row)?;
                    while remaining_parents
                        .next_if(|&index| *index == parent)
                        .is_some()
                    {
                        let Some(ErrorFreeLine::Utterance(child)) = selected_lines.next() else {
                            return Err(MergeError::InvalidDonorSelection);
                        };
                        if row.main.speaker != child.main.speaker {
                            return Err(MergeError::InvalidDonorSelection);
                        }
                        // Containment binds a timed child to the same original
                        // timeline that supplies the section brackets.
                        if let (Some(parent), Some(child)) =
                            (parent_timing, terminal_timing(child)?)
                            && (child.start_ms() < parent.start_ms()
                                || child.end_ms() > parent.end_ms())
                        {
                            return Err(MergeError::InvalidDonorSelection);
                        }
                    }
                    if let Some(timing) = parent_timing {
                        headers.observe_timed(timing)?;
                    }
                }
                ErrorFreeLine::Header(header) => {
                    if matches!(
                        header.as_ref(),
                        Header::BeginGem { .. } | Header::EndGem { .. } | Header::LazyGem { .. }
                    ) {
                        region = HeaderRegion::Body;
                    }
                    let Some(ErrorFreeLine::Header(candidate)) = selected_lines.next() else {
                        return Err(MergeError::InvalidDonorSelection);
                    };
                    if !header.as_ref().semantic_eq(candidate.as_ref()) {
                        return Err(MergeError::InvalidDonorSelection);
                    }
                    // @End is checked here but the donor's final marker is
                    // never emitted, so it needs no ordering context.
                    if !matches!(header.as_ref(), Header::End) {
                        match region {
                            HeaderRegion::Opening => headers.resolved.opening += 1,
                            HeaderRegion::Body => headers.pending += 1,
                        }
                    }
                }
            }
        }
        if remaining_parents.next().is_some() || selected_lines.next().is_some() {
            return Err(MergeError::InvalidDonorSelection);
        }
        Ok(Self {
            reference: reference_proof,
            original: original.document(),
            selected: selected_proof,
            parents,
            headers: headers.finish(),
            relative_order: None,
            timed_gem: None,
            draft_order: super::draft_order::DraftOrderPolicy::Strict,
        })
    }

    /// Attach externally attested cross-source order without adding timestamps.
    /// Coordinates refer to the bound reference and selected donor populations.
    /// Contradictory proposals refuse; the caller owns their semantic authority.
    pub fn with_relative_order(
        mut self,
        proposals: Vec<RelativeOrderConstraint>,
    ) -> Result<Self, MergeError> {
        self.relative_order = Some(super::relative_order::OrderConstraints::bind(
            self.reference.utterances().count(),
            self.selected.utterances().count(),
            proposals,
        )?);
        Ok(self)
    }

    pub(super) fn relative_order(&self) -> Option<&super::relative_order::OrderConstraints> {
        self.relative_order.as_ref()
    }

    /// Permit complete donor intervals strictly outside this named gem of the
    /// bound reference to remain outside its markers. All enclosed reference
    /// rows must be timed; the caller remains responsible for timing
    /// reliability and scope.
    /// Does not authorize lexical deletion, speaker changes or new timestamps.
    pub fn with_timed_gem_exterior(mut self, label: &str) -> Result<Self, MergeError> {
        self.timed_gem = Some(super::gem_exterior::TimedGem::bind(self.reference, label)?);
        Ok(self)
    }

    pub(super) fn timed_gem(&self) -> Option<&super::gem_exterior::TimedGem<'a>> {
        self.timed_gem.as_ref()
    }

    /// Explicitly permit unresolved cross-source frontiers to serialize
    /// reference-first with structured review records, never inserted comments.
    /// Known constraints, validity, source order and speech retention still apply.
    pub fn with_flagged_draft_order(mut self) -> Self {
        self.draft_order = super::draft_order::DraftOrderPolicy::FlaggedReferenceFirst;
        self
    }

    pub(super) fn draft_order(&self) -> super::draft_order::DraftOrderPolicy {
        self.draft_order
    }

    /// Original parent for each selected-donor ordinal, in selected order.
    pub fn parents(&self) -> &[DonorIdx] {
        &self.parents
    }

    pub(super) fn original(&self) -> &'a ChatFile {
        self.original
    }
    pub(super) fn headers(&self) -> impl Iterator<Item = HeaderContext> + '_ {
        std::iter::repeat_n(HeaderContext::Opening, self.headers.opening).chain(
            self.headers.body.iter().flat_map(|run| {
                std::iter::repeat_n(HeaderContext::Body(run.bracket), run.count.get())
            }),
        )
    }
}

/// Merge a selected donor without rediscovering header scope from its reduced
/// utterance population. Original recorded header brackets constrain ordering;
/// they never become selected-utterance time bullets.
/// The reference is the one the selection was bound to.
/// An empty retain set is accepted only when the reference has no utterances;
/// its headers remain the metadata base and all selected donor speech survives.
pub fn merge_chat_files_with_donor_selection(
    donor: &SourceBoundDonorSelection<'_>,
    retain: &[SpeakerCode],
    strip_tiers: &[String],
) -> Result<Merged, MergeError> {
    merge_chat_files_with_donor_selection_draft(donor, retain, strip_tiers)
        .and_then(MergeDraft::validate)
}

/// The same merge, stopped before model validation. See [`MergeDraft`] for the
/// one edit a draft admits and for its only route to a validated [`Merged`].
///
/// `R` is the caller's own bullet edit reason ([`CallerEditReason`]); it is
/// inferred from the edits made, and a caller that makes none can name
/// [`NoCallerReason`].
pub fn merge_chat_files_with_donor_selection_draft<R: CallerEditReason>(
    donor: &SourceBoundDonorSelection<'_>,
    retain: &[SpeakerCode],
    strip_tiers: &[String],
) -> Result<MergeDraft<R>, MergeError> {
    merge_with_placement(
        &donor.reference,
        &donor.selected,
        retain,
        strip_tiers,
        ordered::Placement::SourceOrder,
        Some(donor),
    )
}
