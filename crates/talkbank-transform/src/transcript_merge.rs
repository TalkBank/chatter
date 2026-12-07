//! Structural merge of two CHAT transcripts sharing a media timeline.
//!
//! See `book/src/chatter/user-guide/merge.md` for the user contract
//! and `book/src/architecture/merge-test-plan.md` for the cycle plan
//! that drives this module's incremental growth.
//!
//! Retained-set speakers' utterances come from File 1 and everything
//! else from File 2, interleaved by start time, with File 1's headers
//! extended by File 2's participants, `@ID` rows and `@Comment` rows.
//!
//! Inputs are valid documents, or, for the selected-donor merge, documents
//! valid save for timing they deferred to the merge (an untimed linked
//! `@Media`, speaker timing findings): see [`MergeDraft`]'s obligations.
//!
//! Preconditions REFUSE rather than merging: File 1 declaring no
//! retained utterances, File 1 carrying no timeline to position File 2
//! against, a non-retained speaker appearing in both files, and a
//! donor participant colliding with a File 1 declaration that has real
//! content or disagreeing metadata. Each is a case where the merge has
//! no rule to choose, and choosing silently would damage a corpus. Selected
//! utterances also require time bullets and nondecreasing source start times;
//! the merge never sorts away a source-order conflict.
//!
//! One typed entry point, and its phase split matters. [`merge_chat_files`]
//! returns [`Merged`], which must transition through [`Merged::report`] before
//! serialization can expose a [`Reported`] file. Parsing remains at the caller
//! boundary, so an in-memory `ChatFile` is never serialized merely to be
//! parsed again.
//!
//! The earlier note here described a cycle-1 skeleton with no
//! preconditions, no tier stripping and no domain newtypes. All three
//! arrived; the note did not.

mod draft_order;
mod errors;
mod gem_exterior;
mod lifecycle;
mod ordered;
mod participants;
mod provenance;
mod receipt;
mod relative_order;
mod selection;
pub use draft_order::{DraftOrderReason, DraftOrderReview, OutputUtteranceBoundary};
pub use errors::{LanguageDeclarationProblem, MergeError, MergeInput};
pub use gem_exterior::{GemExterior, GemExteriorPlacement};
pub use lifecycle::{
    BulletEditError, FindingTurn, MediaObligation, MediaSettleError, MediaSettlement,
    MediaSettlementOutcome, MergeDraft, Merged, ObligationPlacement, Reported, TerminalEdit,
    TimingObligation, UndischargedObligation,
};
pub use provenance::{DonorFate, DonorIdx, MergeOrigin, OutputIdx, ReferenceFate, ReferenceIdx};
pub use receipt::{
    BulletEdit, BulletEditReason, BulletPreservation, CallerEditReason, DependentTierPreservation,
    GuessBasis, InsertedUtterance, NoCallerReason, OrderDecision, OrderGuess, OutputUtterance,
    RetainedUtterance, SourcePosition, StoredReason, TerminalBulletOutcome, TimedAnchor,
    UntimedRun,
};
pub use relative_order::RelativeOrderConstraint;
pub use selection::{
    SourceBoundDonorSelection, merge_chat_files_with_donor_selection,
    merge_chat_files_with_donor_selection_draft,
};

use talkbank_model::SpeakerCode;
use talkbank_model::UtteranceIdx;
use talkbank_model::generated::phon_tier_labels::PhonTierKind;
use talkbank_model::model::header::{Header, LanguageCodes};
use talkbank_model::model::{ChatFile, DeclaredLanguage, Line, Utterance};
use talkbank_model::validation::DeferredTimingDocument;

/// Default set of dependent-tier kinds stripped from inserted-speaker
/// utterances during merge. Each of these has an authoritative
/// producer stage downstream of merge (`align` regenerates `%wor`;
/// `morphotag` regenerates `%mor` / `%gra`; FA owns `%pho`), so
/// carrying them across the merge boundary leaves the merged file in
/// an inconsistent half-state. The actual-source Phon companions must be
/// stripped with `%pho`: retaining `%phosyl`, `%phoaln` or `%phoint` without
/// their source violates RC3. Explicit custom strip sets remain the caller's
/// selection and the final validated-output transition refuses orphaned tiers.
/// Stripping at merge time pushes the
/// merged file into a clean "no derived tiers" state that downstream
/// stages can own end-to-end.
///
/// Listed lowercase to match `DependentTier::kind()`. Callers that
/// want a `Vec<String>`-form of this set (e.g. CLI argument
/// defaulting) use [`default_strip_tiers`].
pub const DEFAULT_STRIP_TIERS: &[&str] = &[
    "wor",
    "mor",
    "gra",
    "pho",
    PhonTierKind::Phosyl.key(),
    PhonTierKind::Phoaln.key(),
    PhonTierKind::Phoint.key(),
];

/// `Vec<String>` form of [`DEFAULT_STRIP_TIERS`] for boundary code
/// (CLI argument parsing, library calls that hold owned strings)
/// that needs an allocated owned value rather than the static
/// `&[&str]` constant.
pub fn default_strip_tiers() -> Vec<String> {
    DEFAULT_STRIP_TIERS
        .iter()
        .map(|s| (*s).to_string())
        .collect()
}

/// What assembly produced: the output and its per-utterance and per-input
/// records, before the inputs' obligations join them in a [`MergeDraft`].
struct Assembled<R> {
    file: ChatFile,
    utterances: Vec<OutputUtterance<R>>,
    reference_fates: Vec<ReferenceFate>,
    donor_fates: Vec<DonorFate>,
    draft_order_reviews: Vec<DraftOrderReview>,
}

/// Merge two ALREADY-PARSED CHAT files, returning the merged model and
/// the provenance of every utterance in it (see [`Merged`]).
///
/// Split out because a caller that has built or edited a [`ChatFile`] in memory
/// has nowhere else to go: serializing it back to a string only to have this
/// function re-parse it is re-parsing our own output, which this codebase bans
/// for good reason (it makes the serializer's canonicalization part of the
/// merge's semantics, silently). Returning the model rather than a string is
/// the same argument at the other end: a caller that wants to keep working on
/// the merged file should not have to parse it again either.
pub fn merge_chat_files(
    f1: &impl talkbank_model::ErrorFreeDocument,
    f2: &impl talkbank_model::ErrorFreeDocument,
    retain: &[SpeakerCode],
    strip_tiers: &[String],
) -> Result<Merged, MergeError> {
    merge_with_placement(f1, f2, retain, strip_tiers, ordered::Placement::Timed, None)
        .and_then(MergeDraft::validate)
}

/// Merge using immutable source order and genuine time anchors, without adding
/// time bullets to untimed utterances. Cross-source order must be uniquely
/// implied by strict anchor comparisons; incomparable frontiers refuse. Timed
/// utterances with equal recorded starts use reference-first serialization,
/// without claiming acoustic precedence. Missing starts are never time ties.
/// This proves structural order only. Common-media and external provenance
/// admission remain the caller's responsibility.
pub fn merge_chat_files_by_source_order(
    reference: &impl talkbank_model::ErrorFreeDocument,
    donor: &impl talkbank_model::ErrorFreeDocument,
    retain: &[SpeakerCode],
    strip_tiers: &[String],
) -> Result<Merged, MergeError> {
    merge_with_placement(
        reference,
        donor,
        retain,
        strip_tiers,
        ordered::Placement::SourceOrder,
        None,
    )
    .and_then(MergeDraft::validate)
}

fn merge_with_placement<R: CallerEditReason>(
    f1: &impl DeferredTimingDocument,
    f2: &impl DeferredTimingDocument,
    retain: &[SpeakerCode],
    strip_tiers: &[String],
    placement: ordered::Placement,
    selection: Option<&SourceBoundDonorSelection<'_>>,
) -> Result<MergeDraft<R>, MergeError> {
    // Precondition: donor (File 2) must not declare a language reference
    // (File 1) doesn't have. Donor under-claiming (ASR run in a fixed
    // language mode) is expected and fine; donor over-claiming is
    // suspicious enough to refuse (a wrong-file pairing, or a language
    // the annotator missed either way needs a human look, not a silent
    // merge). Exact-equality is the special case where both sets match.
    // The donor's primary must also BE the reference's primary: every
    // unmarked donor utterance is in it.
    let (reference_input, donor_input) = (f1.deferred_timing_ref(), f2.deferred_timing_ref());
    let reference_languages =
        DeclaredLanguages::admit(reference_input.document(), MergeInput::Reference)?;
    let donor_languages = DeclaredLanguages::admit(donor_input.document(), MergeInput::Donor)?;
    donor_languages.require_subset_of(&reference_languages)?;
    donor_languages.require_same_primary(&reference_languages)?;

    let reference =
        crate::speaker_headers::SpeakerRewriteInput::admit(reference_input).map_err(|reason| {
            MergeError::SpeakerHeaders {
                input: MergeInput::Reference,
                reason,
            }
        })?;
    let donor =
        crate::speaker_headers::SpeakerRewriteInput::admit(donor_input).map_err(|reason| {
            MergeError::SpeakerHeaders {
                input: MergeInput::Donor,
                reason,
            }
        })?;
    let participants = participants::ParticipantAdditions::admit(
        &reference, &donor, retain, placement, selection,
    )?;

    let assembled = ordered::merge(
        reference_input,
        donor_input,
        retain,
        strip_tiers,
        ordered::OpeningAdditions::from_donor(participants)?,
        placement,
        selection,
    )?;
    Ok(MergeDraft::admit(assembled, reference_input, donor_input))
}

/// Nonempty declaration borrowed from the exact input. No constructor accepts
/// bare codes, so subset comparison cannot interpret absence as a declaration.
struct DeclaredLanguages<'a>(talkbank_model::DeclaredLanguagesRef<'a>);

impl<'a> DeclaredLanguages<'a> {
    fn admit(file: &'a ChatFile, input: MergeInput) -> Result<Self, MergeError> {
        let codes = file
            .language_declaration()
            .map_err(|problem| MergeError::InvalidLanguageDeclaration { input, problem })?;
        Ok(Self(codes))
    }

    fn require_subset_of(&self, reference: &Self) -> Result<(), MergeError> {
        if self.0.iter().any(|code| !reference.0.contains(code)) {
            return Err(MergeError::LanguageMismatch {
                file1: LanguageCodes::new(reference.0.to_vec()),
                file2: LanguageCodes::new(self.0.to_vec()),
            });
        }
        Ok(())
    }

    /// The donor's primary language is the reference's primary, decided by the
    /// reference declaration's own membership proof (the role comparison every
    /// "language in force" question uses), not by comparing codes here.
    fn require_same_primary(&self, reference: &Self) -> Result<(), MergeError> {
        let donor = self.0.primary();
        match reference.0.member(donor) {
            Some(DeclaredLanguage::InForce(_)) => Ok(()),
            Some(DeclaredLanguage::Switch(_)) | None => Err(MergeError::PrimaryLanguageMismatch {
                reference: reference.0.primary().clone(),
                donor: donor.clone(),
            }),
        }
    }
}
