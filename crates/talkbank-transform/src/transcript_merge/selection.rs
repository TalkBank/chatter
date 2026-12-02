//! Source coordinates for a caller-selected donor projection.

use super::*;
use talkbank_model::SemanticEq;
use talkbank_model::validation::starts_before;
use talkbank_model::validation::{DeferredTimingChatRef, DeferredTimingDocument};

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
    headers: Vec<HeaderContext<'a>>,
    relative_order: Option<super::relative_order::OrderConstraints>,
    timed_gem: Option<super::gem_exterior::TimedGem>,
    draft_order: super::draft_order::DraftOrderPolicy,
}

/// Header scope cannot carry a body bracket while claiming to be metadata.
pub(super) enum HeaderContext<'a> {
    Opening,
    Body(SourceHeaderBracket<'a>),
    End,
}

/// Neighbor facts borrow the actual immutable source bullets. A preceding
/// start and end cannot come from different utterances or differ in presence.
pub(super) struct SourceHeaderBracket<'a> {
    previous: Option<&'a talkbank_model::model::Bullet>,
    next: Option<&'a talkbank_model::model::Bullet>,
}

impl SourceHeaderBracket<'_> {
    pub(super) fn previous_start(&self) -> Option<u64> {
        self.previous.map(|b| b.timing.start_ms)
    }
    pub(super) fn previous_end(&self) -> Option<u64> {
        self.previous.map(|b| b.timing.end_ms)
    }
    pub(super) fn next_start(&self) -> Option<u64> {
        self.next.map(|b| b.timing.start_ms)
    }
}

#[derive(Clone, Copy)]
enum HeaderRegion {
    Opening,
    Body,
}

fn terminal_bullet(
    row: &talkbank_model::Utterance,
) -> Result<Option<&talkbank_model::Bullet>, MergeError> {
    match row.main.content.bullet.as_ref() {
        None => Ok(None),
        Some(talkbank_model::BulletState::Parsed(bullet)) => Ok(Some(bullet)),
        Some(talkbank_model::BulletState::Unparsed { .. }) => {
            Err(MergeError::InvalidDonorSelection)
        }
    }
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
        let original = original.deferred_timing_ref().document();
        let selected = selected_proof.document();
        let originals: Vec<_> = original.utterances().collect();
        let selected_rows: Vec<_> = selected.utterances().collect();
        if parents.len() != selected_rows.len() {
            return Err(MergeError::InvalidDonorSelection);
        }
        let mut previous_parent = None;
        for (parent, child) in parents.iter().zip(&selected_rows) {
            let index = parent.utterance().raw();
            let Some(source) = originals.get(index) else {
                return Err(MergeError::InvalidDonorSelection);
            };
            if previous_parent.is_some_and(|previous| index < previous)
                || source.main.speaker != child.main.speaker
            {
                return Err(MergeError::InvalidDonorSelection);
            }
            // A child replaces part of its parent, so a timed child lies inside a
            // timed parent. Header brackets come from the original timeline; a
            // child timed outside its parent would be placed against brackets
            // that do not describe it.
            if let (Some(parent_bullet), Some(child_bullet)) =
                (terminal_bullet(source)?, terminal_bullet(child)?)
                && (child_bullet.timing.start_ms < parent_bullet.timing.start_ms
                    || child_bullet.timing.end_ms > parent_bullet.timing.end_ms)
            {
                return Err(MergeError::InvalidDonorSelection);
            }
            previous_parent = Some(index);
        }
        let mut next_bullets = vec![None; original.lines().len()];
        let mut next = None;
        for (index, line) in original.lines().iter().enumerate().rev() {
            next_bullets[index] = next;
            if let Line::Utterance(row) = line {
                next = terminal_bullet(row)?.or(next);
            }
        }
        let mut projected_headers = selected
            .lines()
            .iter()
            .scan(0, |count, line| {
                Some(match line {
                    Line::Utterance(_) => {
                        *count += 1;
                        None
                    }
                    Line::Header(header) => Some((*count, header.as_ref())),
                    // Admitted (`DeferredTimingDocument`): admission refused
                    // any unreadable line, so none is counted here.
                    Line::Unreadable(_) | Line::Record(_) => None,
                })
            })
            .flatten();
        let mut headers = Vec::new();
        let (mut original_count, mut selected_count) = (0, 0);
        let mut previous: Option<&talkbank_model::model::Bullet> = None;
        let mut region = HeaderRegion::Opening;
        for (index, line) in original.lines().iter().enumerate() {
            match line {
                // Admitted (`DeferredTimingDocument`): admission refused any unreadable line.
                Line::Unreadable(_) | Line::Record(_) => return Err(MergeError::UnreadableLine),
                Line::Utterance(row) => {
                    region = HeaderRegion::Body;
                    original_count += 1;
                    while parents
                        .get(selected_count)
                        .is_some_and(|p| p.utterance().raw() < original_count)
                    {
                        selected_count += 1;
                    }
                    if let Some(bullet) = terminal_bullet(row)? {
                        // The document's timeline: each terminal bullet
                        // against the previous one, whoever spoke it.
                        if previous
                            .is_some_and(|before| starts_before(&before.timing, &bullet.timing))
                        {
                            return Err(MergeError::InvalidDonorSelection);
                        }
                        previous = Some(bullet);
                    }
                }
                Line::Header(header) => {
                    if matches!(
                        header.as_ref(),
                        Header::BeginGem { .. } | Header::EndGem { .. } | Header::LazyGem { .. }
                    ) {
                        region = HeaderRegion::Body;
                    }
                    if !projected_headers.next().is_some_and(|(count, candidate)| {
                        count == selected_count && header.as_ref().semantic_eq(candidate)
                    }) {
                        return Err(MergeError::InvalidDonorSelection);
                    }
                    let context = match (header.as_ref(), region) {
                        (Header::End, _) => HeaderContext::End,
                        (_, HeaderRegion::Opening) => HeaderContext::Opening,
                        (_, HeaderRegion::Body) => HeaderContext::Body(SourceHeaderBracket {
                            previous,
                            next: next_bullets[index],
                        }),
                    };
                    headers.push(context);
                }
            }
        }
        if projected_headers.next().is_some() {
            return Err(MergeError::InvalidDonorSelection);
        }
        Ok(Self {
            reference: reference_proof,
            original,
            selected: selected_proof,
            parents,
            headers,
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
        self.timed_gem = Some(super::gem_exterior::TimedGem::bind(&self.reference, label)?);
        Ok(self)
    }

    pub(super) fn timed_gem(&self) -> Option<&super::gem_exterior::TimedGem> {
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
    pub(super) fn headers(&self) -> &[HeaderContext<'a>] {
        &self.headers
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
