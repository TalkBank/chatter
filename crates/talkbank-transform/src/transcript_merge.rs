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
mod gem_exterior;
mod obligation;
mod ordered;
mod receipt;
mod relative_order;
mod selection;
pub use draft_order::{DraftOrderReason, DraftOrderReview, OutputUtteranceBoundary};
pub use gem_exterior::{GemExterior, GemExteriorPlacement};
pub use obligation::{
    MediaObligation, MediaSettleError, MediaSettlement, MediaSettlementOutcome,
    ObligationPlacement, TimingObligation, UndischargedObligation,
};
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

use talkbank_model::ParticipantRole;
use talkbank_model::SpeakerCode;
use talkbank_model::UtteranceIdx;
use talkbank_model::WriteChat;
use talkbank_model::generated::phon_tier_labels::PhonTierKind;
use talkbank_model::model::header::{Header, LanguageCodes, ParticipantEntries, ParticipantEntry};
use talkbank_model::model::{
    ChatFile, DeclaredLanguage, DeclaredRole, LanguageCode, Line, Utterance,
};
use talkbank_model::validation::{DeferredTimingChatRef, DeferredTimingDocument, FindingKey};

/// Which transcript failed a merge-input precondition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeInput {
    /// Contributor/reference transcript.
    Reference,
    /// Additional donor transcript.
    Donor,
}

/// Shared declaration admission failure, retained in the merge's input context.
pub use talkbank_model::model::LanguageDeclarationError as LanguageDeclarationProblem;

/// Errors that can arise from the merge operation.
///
/// Every variant is a PRECONDITION the merge refuses on, so every one maps to
/// exit 2. There is no parse variant: `merge_chat_files` takes files that are
/// already parsed, so a parse failure is the caller's to report before the
/// merge is reached. `chatter`'s `merge_exit_code` owns the mapping.
///
/// Documented design home: `book/src/architecture/merge-domain-types.md`.
/// This enum lives in `talkbank-transform::transcript_merge` for v1;
/// it may move to `talkbank-model::merge::errors` once an
/// out-of-transform consumer needs it.
#[derive(Debug, thiserror::Error)]
pub enum MergeError {
    /// A merge input holds a line no parser could admit; its content
    /// cannot be placed, kept or dropped by speaker.
    #[error("a merge input holds a line that could not be read")]
    UnreadableLine,
    /// A declaration has no observed role and cannot supply merge metadata.
    #[error("speaker '{speaker}' has no declared participant role")]
    MissingParticipantRole {
        /// Speaker whose declaration must be repaired.
        speaker: SpeakerCode,
    },
    /// An occupied media position contains rejected source, not a timeline value.
    #[error("selected utterance {origin:?} contains unparsed timing")]
    UnparsedTiming {
        /// Source identity of the rejected utterance.
        origin: MergeOrigin,
    },
    /// An end-of-line bullet is empty or backward, so it names no place on
    /// the timeline. Validation reports this (E362), so a valid input never
    /// holds one.
    #[error("selected utterance {origin:?} has non-positive timing: {reason}")]
    NonPositiveTiming {
        /// Source identity of the refused utterance.
        origin: MergeOrigin,
        /// Why its written timing is not an interval.
        reason: talkbank_model::model::NonPositiveTiming,
    },
    /// Language subset comparison requires actual, unambiguous declarations.
    #[error("{input:?} language declaration is {problem:?}")]
    InvalidLanguageDeclaration {
        /// Transcript that must be repaired before merge admission.
        input: MergeInput,
        /// Reason declaration admission failed.
        problem: LanguageDeclarationProblem,
    },
    /// The selected donor does not preserve source parent/header coordinates.
    #[error(
        "invalid donor selection: parent order, speaker, header boundary or original timeline mismatch"
    )]
    InvalidDonorSelection,
    /// Relative ordering proposals contradict each other or their bound inputs.
    #[error("invalid or contradictory source-bound relative order")]
    InvalidRelativeOrder,
    /// An attested ordering conflicts with disjoint timing bounds at these frontiers.
    /// Bounds may come from neighboring speech; this does not certify either bullet.
    #[error(
        "relative order conflicts with timing bounds between reference {reference:?} and donor {donor:?}"
    )]
    RelativeOrderTimingConflict {
        /// Utterance coordinate in the bound reference source.
        reference: ReferenceIdx,
        /// Utterance coordinate in the selected donor source.
        donor: DonorIdx,
    },
    /// Gem exterior placement needs one paired, nonempty, fully timed gem.
    #[error("invalid source-bound timed gem exterior")]
    InvalidGemExterior,
    /// Neither source order nor genuine timing anchors order the two frontiers.
    #[error("source order is ambiguous between {reference:?} and {donor:?}")]
    AmbiguousUtteranceOrder {
        /// Selected reference utterance.
        reference: ReferenceIdx,
        /// Selected donor utterance.
        donor: DonorIdx,
    },
    /// A bullet edit claimed to repair a speaker timing finding that still
    /// holds in the edited draft. Full validation would refuse the draft too
    /// (every speaker timing rule is an invalidity); this names the edit.
    #[error(
        "the bullet edit of output utterance {output} claims to repair a {rule} finding that still holds",
        rule = finding.rule().kind().stored_name()
    )]
    UnrepairedTimingFinding {
        /// The output utterance whose edit claimed the repair.
        output: OutputIdx,
        /// The finding as it holds in the edited draft.
        finding: Box<talkbank_model::validation::SpeakerTimingFinding>,
    },
    /// The draft still has obligations its inputs were admitted with
    /// ([`talkbank_model::ChatFile::validate_construction_deferring_timing`]):
    /// a media declaration (untimed linked, or `unlinked` with its linkage
    /// pending) [`MergeDraft::settle_media`] has not settled, or an
    /// input's speaker timing finding the draft still holds. Every one is
    /// named, in the order the draft lists them (media first).
    #[error(
        "{count} obligation(s) of the merge inputs are undischarged; first: {first}",
        count = obligations.len(),
        first = obligations.first()
    )]
    UndischargedObligations {
        /// Each undischarged obligation.
        obligations: talkbank_model::model::NonEmptyVec<UndischargedObligation>,
    },
    /// Reordering an invalid donor's opening metadata would silently repair it.
    #[error("donor @ID occurs after an opening @Comment; repair header order before merging")]
    DonorMetadataOrder,
    /// Source timing bounds do not determine which side of a section marker
    /// owns a competing utterance. No arbitrary boundary is chosen.
    #[error(
        "cannot place {competing:?} around {header}: preceding end {previous_end:?}, following start {next_start:?}"
    )]
    AmbiguousSectionPlacement {
        /// The source marker retained for adjudication.
        header: String,
        /// End of the preceding selected source utterance, if one exists.
        previous_end: Option<u64>,
        /// Start of the following selected source utterance, if one exists.
        next_start: Option<u64>,
        /// The competing utterance's exact source identity.
        competing: MergeOrigin,
    },
    /// Two sources' section timing brackets do not establish their ordering.
    #[error("section order is ambiguous between reference {reference} and donor {donor}")]
    AmbiguousSectionOrder {
        /// Reference marker.
        reference: String,
        /// Donor marker.
        donor: String,
    },
    /// The assembled transcript must pass full model validation before it can
    /// become a reportable merge result.
    #[error("merged output is invalid: {0}")]
    InvalidOutput(Box<talkbank_model::validation::ValidationFailure>),
    /// Reconciled participant headers cannot produce a consistent model map.
    #[error("merged participant declarations are inconsistent: {diagnostics:?}")]
    InvalidParticipantJoin {
        /// Diagnostics retained from the canonical model join.
        diagnostics: Vec<talkbank_model::ParseError>,
    },
    /// An utterance selected for insertion has no admitted timeline position.
    #[error(
        "selected utterance {origin:?} has no time bullet; supply an explicit placement before merging"
    )]
    UnpositionedUtterance {
        /// Source identity of the unpositioned utterance.
        origin: MergeOrigin,
    },
    /// Source order and ascending start-time order disagree. Sorting would
    /// alter the source transcript, so placement must be resolved by the caller.
    #[error(
        "source timeline reverses between {previous:?} and {current:?}; source order cannot be changed by merge"
    )]
    SourceTimelineReversal {
        /// Earlier source utterance with the later start time.
        previous: MergeOrigin,
        /// Later source utterance with the earlier start time.
        current: MergeOrigin,
    },
    /// File 1 declares no utterances for any speaker in the retain
    /// set. The merge would produce a file with no retained content
    /// (a degenerate output that researchers would mistake for a
    /// successful merge); we refuse instead.
    #[error("File 1 declares no utterances for any speaker in --retain ({retain:?})")]
    RetainSpeakersMissing {
        /// The retain set passed to [`merge_chat_files`], surfaced so the
        /// operator sees which speaker codes were searched for without
        /// re-reading the invoking command.
        retain: Vec<SpeakerCode>,
    },

    /// File 1 has retained-speaker utterances but none carry a time
    /// bullet. Without a bulleted utterance the merge has no shared
    /// timeline against which to position File 2's content, so any
    /// "merge" would be a meaningless start-time-less concatenation.
    #[error("File 1 has no time-bulleted utterances; cannot merge against a shared timeline")]
    NoTimelineInFile1,

    /// File 2 (the donor) declares an `@Languages` code not present in
    /// File 1 (the reference)'s set. Reference is treated as authoritative
    /// (typically hand-coded); donor under-claiming (e.g., ASR run in a
    /// fixed language mode) is expected and fine, but donor over-claiming
    /// is suspicious enough to refuse: it may signal a wrong-file pairing,
    /// or a language the annotator missed, either way needs a human look
    /// rather than a silent merge. Both files' declared code lists are
    /// preserved in the payload so the operator can diagnose the mismatch
    /// without re-reading the inputs.
    #[error(
        "File 2 declares language(s) not present in File 1's @Languages; \
         File 1 = {f1} ; File 2 = {f2}",
        f1 = file1.to_chat_string(),
        f2 = file2.to_chat_string(),
    )]
    LanguageMismatch {
        /// File 1's declared `@Languages` code list (empty if the file
        /// had no `@Languages` header at all).
        file1: LanguageCodes,
        /// File 2's declared `@Languages` code list (empty if the file
        /// had no `@Languages` header at all).
        file2: LanguageCodes,
    },

    /// File 2 (the donor) declares a different PRIMARY language from File 1
    /// (the reference). The primary is the language every utterance without
    /// a `[- code]` precode is in, so merging would silently move each
    /// unmarked donor utterance into the reference's primary language (and a
    /// donor `[- reference primary]` precode would be E780). A primary
    /// mismatch is always a defect, a mispaired recording or an ASR run in
    /// the wrong language, so the merge refuses rather than re-expressing the
    /// donor. Checked after the subset rule, so the donor's primary is
    /// declared by the reference, in another role.
    #[error("File 2's primary language {donor} differs from File 1's primary language {reference}")]
    PrimaryLanguageMismatch {
        /// File 1's primary (first) `@Languages` code.
        reference: LanguageCode,
        /// File 2's primary (first) `@Languages` code.
        donor: LanguageCode,
    },

    /// An input lacks readable participant identity headers.
    #[error("Cannot merge {input:?}: {reason}")]
    SpeakerHeaders {
        /// Input whose declaration was unavailable.
        input: MergeInput,
        /// Shared speaker-rewrite admission failure.
        reason: crate::SpeakerRewriteError,
    },

    /// A speaker code outside the retain set appears in both files.
    /// The merge has no rule to choose between File 1's version of the
    /// speaker's utterances and File 2's, so it refuses. The operator
    /// resolves by either adding the code to `--retain` (File 1's
    /// version wins) or by renaming the conflicting code in File 2 as
    /// a preprocessing step.
    #[error(
        "speaker {speaker} appears in both files but is not in --retain; \
         add it to --retain or rename it in File 2"
    )]
    AmbiguousSpeaker {
        /// The conflicting speaker code, named so the operator does
        /// not have to diff participant lists to identify it.
        speaker: SpeakerCode,
    },

    /// A participant code the donor uses (outside `--retain`) is already
    /// declared in File 1 with either real utterances or metadata that
    /// disagrees with the donor's declaration for that code. Silently
    /// keeping one side's declaration would either discard real content
    /// or paper over a genuine identity mismatch, so the merge refuses.
    #[error(
        "speaker {speaker} is already declared in File 1 (role {file1_role}) and also appears \
         in File 2's non-retained participants (role {donor_role}); this is ambiguous, resolve \
         by adding {speaker} to --retain or renaming it in File 2"
    )]
    ParticipantAlreadyDeclared {
        /// The colliding speaker code.
        speaker: SpeakerCode,
        /// File 1's declared role for this code.
        file1_role: ParticipantRole,
        /// The role the donor's entry for this code declares.
        donor_role: ParticipantRole,
    },
}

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
/// how [`MergeDraft::repair_terminal_bullet`] finds its target from a finding.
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
    /// [`Merged::utterances`].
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
    /// [`InsertedUtterance`] receipt, not here. It used to be a tier count on this variant,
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

/// The per-output and per-input records of one merge, shared unchanged by
/// the draft and the validated result, so validation moves them whole.
#[derive(Debug, Clone)]
struct Receipt<R> {
    /// One record per output utterance, in output order.
    utterances: Vec<OutputUtterance<R>>,
    reference_fates: Vec<ReferenceFate>,
    donor_fates: Vec<DonorFate>,
    /// Section placements made by the flagged draft order.
    draft_order_reviews: Vec<DraftOrderReview>,
    /// Each input speaker timing finding admitted as an obligation, placed
    /// in the output (see [`TimingObligation`]).
    timing_obligations: Vec<TimingObligation>,
    /// The settlement of the draft's `@Media`, once
    /// [`MergeDraft::settle_media`] has run.
    media_settlement: Option<MediaSettlement>,
}

impl<R> Receipt<R> {
    fn origins(&self) -> impl Iterator<Item = MergeOrigin> + '_ {
        self.utterances.iter().map(OutputUtterance::origin)
    }

    fn bullet_edits(&self) -> impl Iterator<Item = (OutputIdx, &BulletEdit<R>)> {
        self.utterances
            .iter()
            .enumerate()
            .filter_map(|(output, utterance)| {
                Some((
                    OutputIdx(UtteranceIdx::new(output)),
                    utterance.bullet_edit()?,
                ))
            })
    }

    /// The first finding of `file` (the draft's model, refused by validation)
    /// that an edit claimed to repair, as [`MergeError::UnrepairedTimingFinding`]
    /// naming that edit; `None` when no claimed repair still holds.
    ///
    /// A claim and a held finding match by [`FindingKey`]: the same rule
    /// between the same two turns, whatever the turns' timings or the overlap
    /// now are. Called only on the refusal path, so a draft that validates
    /// never pays for this walk.
    fn unrepaired(&self, file: &ChatFile) -> Option<MergeError> {
        let claims: std::collections::HashMap<FindingKey, OutputIdx> = self
            .bullet_edits()
            .flat_map(|(output, edit)| {
                edit.reasons()
                    .iter()
                    .filter_map(move |reason| match reason {
                        BulletEditReason::Repairs(finding) => Some((finding.key(), output)),
                        BulletEditReason::Caller(_) => None,
                    })
            })
            .collect();
        if claims.is_empty() {
            return None;
        }
        file.speaker_timing_findings().find_map(|held| {
            let output = *claims.get(&held.key())?;
            Some(MergeError::UnrepairedTimingFinding {
                output,
                finding: Box::new(held),
            })
        })
    }
}

/// A merged transcript together with the receipt of every utterance in it.
///
/// # Why the merge returns this rather than a bare `ChatFile`
///
/// [`merge_chat_files`] assigns each selected utterance its source ordinal
/// before admitting it to a forward-only stream. Assembly consumes the whole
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
/// `R` is the caller's own bullet edit reason (see [`CallerEditReason`]); a
/// merge that never edits uses the default, [`NoCallerReason`].
///
/// Prefer [`Merged::utterances_with_origin`] to pairing the receipt with the
/// file by hand: zipping [`Merged::utterances`] against `file().lines()`
/// type-checks and is wrong by the number of header lines.
#[derive(Debug, Clone)]
pub struct Merged<R = NoCallerReason> {
    file: talkbank_model::validation::ValidChatFile,
    receipt: Receipt<R>,
}

impl<R> Merged<R> {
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
    /// Ambiguous utterance pairs are not here: each is an [`OrderGuess`] on
    /// the later output utterance (see [`OutputUtterance::order_decisions`]).
    pub fn draft_order_reviews(&self) -> &[DraftOrderReview] {
        &self.receipt.draft_order_reviews
    }

    /// The inputs' speaker timing findings admitted as obligations, with
    /// their output positions, all discharged (validation refuses otherwise).
    /// A repair that discharged one is the [`BulletEdit`] of the output it
    /// names, whose [`BulletEditReason::Repairs`] cites the draft's finding.
    #[must_use]
    pub fn timing_obligations(&self) -> &[TimingObligation] {
        &self.receipt.timing_obligations
    }

    /// The settlement of the merged `@Media`, if the draft settled it.
    #[must_use]
    pub const fn media_settlement(&self) -> Option<&MediaSettlement> {
        self.receipt.media_settlement.as_ref()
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
            .map(|(index, _)| ReferenceIdx(UtteranceIdx::new(index)))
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
    /// [`InsertedUtterance::dependent_tiers`].
    pub fn excluded_by_retain(&self) -> impl Iterator<Item = DonorIdx> + '_ {
        self.receipt
            .donor_fates
            .iter()
            .enumerate()
            .filter(|(_, fate)| matches!(fate, DonorFate::ExcludedByRetain))
            .map(|(index, _)| DonorIdx(UtteranceIdx::new(index)))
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

/// A merged transcript assembled in output order, before model validation.
///
/// # Typestate
///
/// Assembly produces a `MergeDraft`, and [`MergeDraft::validate`] is the only
/// route to a [`Merged`], so every reportable merge result has passed full
/// model validation. A draft admits edits to two things only. The first is
/// the `@Media` linkage status, which [`MergeDraft::settle_media`] settles
/// from the draft's own timing evidence (see [`MediaSettlement`]). The
/// second is an output utterance's end-of-line bullet, by two routes:
///
/// - [`MergeDraft::repair_terminal_bullet`] repairs a speaker timing finding
///   of the draft. It takes the finding and which of its two turns to edit,
///   so the edited output is derived from the finding and cannot be one the
///   finding does not name.
/// - [`MergeDraft::set_terminal_bullet`] and
///   [`MergeDraft::withdraw_terminal_bullet`] edit for the caller's own reason
///   (see [`CallerEditReason`]).
///
/// It offers no way to add, remove or reorder utterances or headers, so the
/// one-receipt-per-output-utterance invariant documented on [`Merged`] holds
/// for an edited draft by construction.
///
/// # Obligations
///
/// An input admitted with deferred timing
/// ([`talkbank_model::ChatFile::validate_construction_deferring_timing`])
/// brings its obligations into the draft: an untimed `@Media`, linked or
/// `unlinked` with its linkage pending
/// ([`MergeDraft::pending_media_obligations`], discharged by
/// [`MergeDraft::settle_media`]) and its speaker timing findings placed at
/// output positions ([`MergeDraft::timing_obligations`], discharged once the
/// draft no longer holds them, which is what
/// [`MergeDraft::repair_terminal_bullet`] does). [`MergeDraft::validate`]
/// refuses while one is undischarged, then holds the output to complete
/// validation like any other merge. See the `obligation` module.
///
/// This lets a caller repair timing that would fail validation, such as a start
/// that runs backwards once two sources are interleaved, or withdraw timing
/// that cannot be repaired, before validating.
/// Every edit is recorded in the edited utterance's receipt
/// ([`OutputUtterance::bullet_edit`]) and
/// carried into [`Merged`], so a validated merge always says which timings are
/// not the ones it assembled, and why.
#[derive(Debug, Clone)]
pub struct MergeDraft<R = NoCallerReason> {
    file: ChatFile,
    receipt: Receipt<R>,
    /// Media obligations of the inputs not yet discharged by
    /// [`MergeDraft::settle_media`].
    pending_media: Vec<MediaObligation>,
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

/// Why a draft refused a bullet edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BulletEditError {
    /// The occupied terminal slot is rejected source, not editable timing.
    #[error("output utterance {output} has unparsed terminal timing")]
    UnparsedTerminalBullet {
        /// The output utterance the edit targeted.
        output: OutputIdx,
    },
    /// The draft has no output utterance at this position. For a repair, the
    /// finding names a turn the draft does not have: it came from another
    /// file.
    #[error("the merged draft has no output utterance {output}")]
    NoSuchUtterance {
        /// The output utterance the edit targeted.
        output: OutputIdx,
    },
    /// The utterance has no end-of-line bullet. A draft edit replaces or
    /// withdraws timing; it never gives an utterance timing it did not have,
    /// so a withdrawn bullet stays withdrawn.
    #[error("output utterance {output} has no end-of-line bullet to edit")]
    NoTerminalBullet {
        /// The output utterance the edit targeted.
        output: OutputIdx,
    },
    /// The finding a repair cites does not hold in the draft as it stands:
    /// taken from another file, or already repaired. Held means the same rule
    /// between the same two turns
    /// ([`talkbank_model::validation::SpeakerTimingFinding::key`]), so a
    /// finding an earlier repair edit changed but did not remove still holds.
    #[error("the finding the edit of output utterance {output} claims to repair does not hold")]
    RepairNotHeld {
        /// The output utterance the edit targeted.
        output: OutputIdx,
    },
}

/// Which turn of a speaker timing finding a repair edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindingTurn {
    /// The earlier turn the rule compared against
    /// ([`talkbank_model::validation::SpeakerTimingFinding::previous`]).
    Previous,
    /// The turn that violates the rule
    /// ([`talkbank_model::validation::SpeakerTimingFinding::current`]).
    Current,
}

impl FindingTurn {
    /// The output utterance this turn of `finding` is. A draft's utterances
    /// are its output utterances in order, so a finding of the draft names
    /// outputs by position.
    fn of(self, finding: &talkbank_model::validation::SpeakerTimingFinding) -> OutputIdx {
        OutputIdx(match self {
            Self::Previous => finding.previous().idx(),
            Self::Current => finding.current().idx(),
        })
    }
}

/// What a draft edit does to an end-of-line bullet.
#[derive(Debug, Clone, PartialEq)]
pub enum TerminalEdit {
    /// Replace the bullet with this one. Replacing it with the timing the
    /// merge assembled restores it: the edit record and its reasons go.
    Replace(talkbank_model::model::Bullet),
    /// Remove the bullet; the utterance's line and words stay.
    Withdraw,
}

impl<R> MergeDraft<R> {
    /// The receipt of every output utterance, in output order, with the
    /// edits made so far. Index `n` describes output utterance `n`.
    #[must_use]
    pub fn utterances(&self) -> &[OutputUtterance<R>] {
        &self.receipt.utterances
    }

    /// Section placements the flagged draft order made, available even when
    /// the draft cannot validate. These records are not inserted into the
    /// transcript as comments.
    pub fn draft_order_reviews(&self) -> &[DraftOrderReview] {
        &self.receipt.draft_order_reviews
    }

    /// Each output utterance with where it came from, in output order.
    pub fn utterances_with_origin(&self) -> impl Iterator<Item = (&Utterance, MergeOrigin)> {
        self.file.utterances().zip(self.receipt.origins())
    }

    /// Where each output utterance came from, in output order.
    pub fn origins(&self) -> impl Iterator<Item = MergeOrigin> + '_ {
        self.receipt.origins()
    }

    /// The assembled transcript, not yet validated, borrowed.
    #[must_use]
    pub fn file(&self) -> &ChatFile {
        &self.file
    }

    /// The bullet edits made so far, with their output positions, in output
    /// order.
    pub fn bullet_edits(&self) -> impl Iterator<Item = (OutputIdx, &BulletEdit<R>)> {
        self.receipt.bullet_edits()
    }

    /// The inputs' speaker timing findings admitted as obligations, with
    /// their output positions. A placed one is discharged once the draft no
    /// longer holds its finding; repair it with
    /// [`MergeDraft::repair_terminal_bullet`], citing the draft's own finding
    /// (`file().speaker_timing_findings()`) at those positions.
    #[must_use]
    pub fn timing_obligations(&self) -> &[TimingObligation] {
        &self.receipt.timing_obligations
    }

    /// The inputs' media obligations [`MergeDraft::settle_media`] has not
    /// discharged yet.
    #[must_use]
    pub fn pending_media_obligations(&self) -> &[MediaObligation] {
        &self.pending_media
    }

    /// The settlement of the draft's `@Media`, once settled.
    #[must_use]
    pub const fn media_settlement(&self) -> Option<&MediaSettlement> {
        self.receipt.media_settlement.as_ref()
    }

    /// The draft of an assembly, with the obligations `reference` and
    /// `donor` were admitted with placed in its output.
    fn admit(
        assembled: Assembled<R>,
        reference: DeferredTimingChatRef<'_>,
        donor: DeferredTimingChatRef<'_>,
    ) -> Self {
        let Assembled {
            file,
            utterances,
            reference_fates,
            donor_fates,
            draft_order_reviews,
        } = assembled;
        let obligations = obligation::AdmittedObligations::admit(
            reference.deferred_timing(),
            donor.deferred_timing(),
            &utterances,
        );
        Self {
            file,
            receipt: Receipt {
                utterances,
                reference_fates,
                donor_fates,
                draft_order_reviews,
                timing_obligations: obligations.timing,
                media_settlement: None,
            },
            pending_media: obligations.media,
        }
    }
}

impl<R: CallerEditReason> MergeDraft<R> {
    /// Repair `finding`, a speaker timing finding of this draft, by editing
    /// the end-of-line bullet of its `turn`.
    ///
    /// The edited output is the finding's own turn, so a repair cannot edit
    /// an utterance the finding does not name. The finding must hold in the
    /// draft as it stands, by its key: the same rule between the same two
    /// turns. So two repairs may cite the same finding as first observed, for
    /// instance shortening the earlier turn of an E704 overlap and then, if
    /// that cannot reach the bound, moving the later turn's start; the second
    /// is admitted because the shortened overlap is still that finding. Once
    /// a repair removes it, citing it again is refused with
    /// [`BulletEditError::RepairNotHeld`].
    ///
    /// The receipt records the finding as given, in
    /// [`BulletEditReason::Repairs`]. [`MergeDraft::validate`] refuses the draft
    /// while a cited finding still holds.
    pub fn repair_terminal_bullet(
        &mut self,
        finding: &talkbank_model::validation::SpeakerTimingFinding,
        turn: FindingTurn,
        edit: TerminalEdit,
    ) -> Result<(), BulletEditError> {
        let output = turn.of(finding);
        // The cheap refusals (no such utterance, no parsed bullet) come before
        // the walk of the file, so a mistargeted repair does not pay for it.
        // The target is found again below: the walk needs the whole file
        // borrowed, which the target's mutable borrow would prevent, and the
        // draft does not change in between.
        self.target(output)?;
        let key = finding.key();
        if !self
            .file
            .speaker_timing_findings()
            .any(|held| held.key() == key)
        {
            return Err(BulletEditError::RepairNotHeld { output });
        }
        self.edit(output, edit, BulletEditReason::Repairs(finding.clone()))
    }

    /// Replace the end-of-line bullet of output utterance `output` for the
    /// caller's `reason`. Editing an utterance again keeps its assembled
    /// timing in the record and adds the new reason; restoring that timing
    /// removes the record and its reasons.
    pub fn set_terminal_bullet(
        &mut self,
        output: OutputIdx,
        bullet: talkbank_model::model::Bullet,
        reason: R,
    ) -> Result<(), BulletEditError> {
        self.edit(
            output,
            TerminalEdit::Replace(bullet),
            BulletEditReason::Caller(reason),
        )
    }

    /// Remove the end-of-line bullet of output utterance `output` for the
    /// caller's `reason`. The utterance's line and words stay; only its timing
    /// goes.
    ///
    /// For timing that cannot be repaired, such as a final bullet past the end
    /// of the measured media. A withdrawal after a replacement keeps the
    /// assembled timing in the record. A withdrawn bullet cannot be set again:
    /// a draft edit never gives an utterance timing it does not have.
    pub fn withdraw_terminal_bullet(
        &mut self,
        output: OutputIdx,
        reason: R,
    ) -> Result<(), BulletEditError> {
        self.edit(
            output,
            TerminalEdit::Withdraw,
            BulletEditReason::Caller(reason),
        )
    }

    /// Apply one admitted edit and record it with `reason`.
    fn edit(
        &mut self,
        output: OutputIdx,
        edit: TerminalEdit,
        reason: BulletEditReason<R>,
    ) -> Result<(), BulletEditError> {
        let target = self.target(output)?;
        match edit {
            TerminalEdit::Replace(bullet) => {
                let replacement = bullet.timing;
                *target.slot = Some(talkbank_model::BulletState::Parsed(bullet));
                if replacement == target.assembled {
                    *target.preservation = BulletPreservation::Source;
                } else {
                    target.record(TerminalBulletOutcome::Replaced(replacement), reason);
                }
            }
            TerminalEdit::Withdraw => {
                *target.slot = None;
                target.record(TerminalBulletOutcome::Withdrawn, reason);
            }
        }
        Ok(())
    }

    /// Output utterance `output`'s bullet record and its end-of-line bullet
    /// slot. Nothing is changed until both are found, so a refusal leaves the
    /// draft as it was.
    fn target(&mut self, output: OutputIdx) -> Result<EditTarget<'_, R>, BulletEditError> {
        let preservation = self
            .receipt
            .utterances
            .get_mut(output.utterance().raw())
            .ok_or(BulletEditError::NoSuchUtterance { output })?
            .terminal_bullet_mut();
        let (slot, current) = parsed_terminal_bullet(&mut self.file, output)?;
        // An edited bullet keeps the timing the merge assembled; an unedited
        // one holds it.
        let assembled = match &*preservation {
            BulletPreservation::Source => current,
            BulletPreservation::Edited(edit) => edit.assembled,
        };
        Ok(EditTarget {
            preservation,
            slot,
            assembled,
        })
    }

    /// Validate the draft with the full model policy, producing the reportable
    /// merge result.
    ///
    /// A draft with an undischarged input obligation (a media declaration not
    /// settled, an input timing finding the draft still holds) is refused
    /// first, with [`MergeError::UndischargedObligations`] naming each one.
    /// Otherwise the draft is held to complete validation, the same as a
    /// merge of valid inputs, so E544, E552, E701, E704 and E362 apply to the
    /// output whatever the inputs deferred.
    ///
    /// When validation refuses and a [`BulletEditReason::Repairs`] claim still
    /// holds (a finding with the same key), the refusal is
    /// [`MergeError::UnrepairedTimingFinding`], naming the edit: every speaker
    /// timing rule is an invalidity, so this names which repair failed rather
    /// than refusing anything validation accepts. A draft that validates is
    /// not walked for claims.
    pub fn validate(self) -> Result<Merged<R>, MergeError> {
        let Self {
            file,
            receipt,
            pending_media,
        } = self;
        // A pending media obligation is refused before validation, naming
        // every undischarged obligation. A timing obligation still held is
        // a speaker timing invalidity, so validation refuses it, and it is
        // named only then: a draft that validates is not walked for it.
        if !pending_media.is_empty() {
            let held = obligation::HeldFindings::of(&file);
            if let Some(obligations) =
                obligation::undischarged(&pending_media, &receipt.timing_obligations, &held)
            {
                return Err(MergeError::UndischargedObligations { obligations });
            }
        }
        match file.validate_construction(
            talkbank_model::RuleSelection::new(),
            &talkbank_model::NullErrorSink,
            talkbank_model::model::TranscriptName::Anonymous,
        ) {
            Ok(file) => Ok(Merged { file, receipt }),
            Err(failure) => {
                let held = obligation::HeldFindings::of(failure.document());
                Err(
                    match obligation::undischarged(&[], &receipt.timing_obligations, &held) {
                        Some(obligations) => MergeError::UndischargedObligations { obligations },
                        None => match receipt.unrepaired(failure.document()) {
                            Some(unrepaired) => unrepaired,
                            None => MergeError::InvalidOutput(Box::new(failure)),
                        },
                    },
                )
            }
        }
    }
}

/// One output utterance's bullet slot and bullet record, found together so
/// an edit changes both or neither.
struct EditTarget<'draft, R> {
    preservation: &'draft mut BulletPreservation<R>,
    slot: &'draft mut Option<talkbank_model::BulletState>,
    /// The timing the merge assembled for this bullet, before any edit.
    assembled: talkbank_model::model::WrittenTiming,
}

impl<R> EditTarget<'_, R> {
    /// Record one edit: a first edit starts a record, a later one updates its
    /// outcome and adds its reason.
    fn record(self, outcome: TerminalBulletOutcome, reason: BulletEditReason<R>) {
        match self.preservation {
            BulletPreservation::Edited(edit) => {
                edit.outcome = outcome;
                edit.reasons.push(reason);
            }
            BulletPreservation::Source => {
                *self.preservation = BulletPreservation::Edited(BulletEdit {
                    assembled: self.assembled,
                    outcome,
                    reasons: talkbank_model::model::NonEmptyVec::new(reason, []),
                });
            }
        }
    }
}

/// The end-of-line bullet slot of output utterance `output`, with the timing
/// it holds, admitted only when it holds parsed timing.
///
/// The one place every draft edit finds and checks its target, so the
/// refusals are the same for a repair, a replacement and a withdrawal.
fn parsed_terminal_bullet(
    file: &mut ChatFile,
    output: OutputIdx,
) -> Result<
    (
        &mut Option<talkbank_model::BulletState>,
        talkbank_model::model::WrittenTiming,
    ),
    BulletEditError,
> {
    let utterance = file
        .lines_mut()
        .as_mut_slice()
        .iter_mut()
        .filter_map(|line| match line {
            Line::Utterance(utterance) => Some(utterance),
            Line::Header(_) | Line::Unreadable(_) | Line::Record(_) => None,
        })
        .nth(output.utterance().raw())
        .ok_or(BulletEditError::NoSuchUtterance { output })?;
    let slot = &mut utterance.edit_tiers().main.content.bullet;
    let timing = match slot {
        None => return Err(BulletEditError::NoTerminalBullet { output }),
        Some(talkbank_model::BulletState::Unparsed { .. }) => {
            return Err(BulletEditError::UnparsedTerminalBullet { output });
        }
        Some(talkbank_model::BulletState::Parsed(existing)) => existing.timing,
    };
    Ok((slot, timing))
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
    let (f1, f2) = (reference.file(), donor.file());

    let in_retain = |speaker: &SpeakerCode| retain.iter().any(|s| s == speaker);

    // Precondition: File 1 must declare at least one utterance for
    // some speaker in `retain`. Without this, the merge would emit a
    // file with no retained content, a degenerate output that
    // looks like a successful merge but is actually missing the
    // authoritative data the operator wanted to preserve. Refuse
    // loudly instead.
    let retained_utts_in_f1: Vec<&Line> = f1
        .lines()
        .as_slice()
        .iter()
        .filter(|line| {
            line.as_utterance()
                .is_some_and(|u| in_retain(&u.main.speaker))
        })
        .collect();
    // The selected-donor API can preserve a genuinely header-only reference.
    // An empty retain set is intentional here, not a missing-speaker fallback.
    // Other entry points and nonempty references keep the original refusal.
    let header_only_selection =
        selection.is_some() && retain.is_empty() && f1.utterances().next().is_none();
    if retained_utts_in_f1.is_empty() && !header_only_selection {
        return Err(MergeError::RetainSpeakersMissing {
            retain: retain.to_vec(),
        });
    }

    // Precondition: at least one retained utterance must carry a
    // time bullet. The merge orders all utterances by `start_ms`
    // and positions File 2's content against File 1's bullets; with
    // zero bullets there is no anchor for the shared timeline.
    let any_bulleted = retained_utts_in_f1.iter().any(|line| {
        line.as_utterance()
            .is_some_and(|u| u.main.content.bullet.is_some())
    });
    if placement == ordered::Placement::Timed && !any_bulleted {
        return Err(MergeError::NoTimelineInFile1);
    }

    // Precondition: a non-retained speaker appearing in both files is
    // ambiguous, the merge has no rule to choose between File 1's and
    // File 2's versions. Detect by walking File 2's utterances in
    // document order; the first non-retained speaker that also appears
    // in File 1 is reported. Document-order traversal gives a
    // deterministic, reproducible error across runs.
    let f1_speakers: std::collections::HashSet<SpeakerCode> =
        f1.unique_utterance_speakers().into_iter().collect();
    for line in f2.lines().as_slice().iter() {
        if let Line::Utterance(u) = line {
            let sp = &u.main.speaker;
            if !in_retain(sp) && f1_speakers.contains(sp) {
                return Err(MergeError::AmbiguousSpeaker {
                    speaker: sp.clone(),
                });
            }
        }
    }

    // Precondition: a donor participant code (outside `--retain`) that
    // File 1 already declares must either be a safe silent dedupe
    // (File 1's declaration is vestigial: zero utterances, matching
    // role/name metadata) or a refusal (File 1 has real content under
    // that code, or the two declarations disagree). Build the dedupe
    // set up front so the insertion filters below can consult it.
    let f1_declared = declared_participants(f1);
    let mut dedupe_codes: std::collections::HashSet<SpeakerCode> = std::collections::HashSet::new();
    for line in f2.lines().as_slice().iter() {
        if let Line::Header(header) = line
            && let Header::Participants { entries } = header.as_ref()
        {
            for donor_entry in entries.iter() {
                if in_retain(&donor_entry.speaker_code) {
                    continue;
                }
                if let Some(f1_entry) = f1_declared.get(&donor_entry.speaker_code) {
                    let vestigial = utterance_count_for(f1, &donor_entry.speaker_code) == 0;
                    let file1_role =
                        f1_entry
                            .role()
                            .ok_or_else(|| MergeError::MissingParticipantRole {
                                speaker: f1_entry.speaker_code.clone(),
                            })?;
                    let donor_role =
                        donor_entry
                            .role()
                            .ok_or_else(|| MergeError::MissingParticipantRole {
                                speaker: donor_entry.speaker_code.clone(),
                            })?;
                    let roles_match = file1_role == donor_role;
                    // Name is part of the dedupe metadata only when BOTH
                    // sides actually declare one; if either side has no
                    // name there is nothing to compare on that dimension,
                    // so it must not by itself force a refusal.
                    let names_match = match (f1_entry.name(), donor_entry.name()) {
                        (Some(f1_name), Some(donor_name)) => f1_name == donor_name,
                        (None, _) | (_, None) => true,
                    };
                    let metadata_matches = roles_match && names_match;
                    if !vestigial || !metadata_matches {
                        return Err(MergeError::ParticipantAlreadyDeclared {
                            speaker: donor_entry.speaker_code.clone(),
                            file1_role: file1_role.clone(),
                            donor_role: donor_role.clone(),
                        });
                    }
                    dedupe_codes.insert(donor_entry.speaker_code.clone());
                }
            }
        }
    }

    // Collect File 2's participant entries for speakers NOT in
    // `retain`; these will extend File 1's @Participants header.
    let inserted_participants = participant_entries(f2)
        .filter(|entry| {
            !in_retain(&entry.speaker_code) && !dedupe_codes.contains(&entry.speaker_code)
        })
        .cloned()
        .collect();

    let assembled = ordered::merge(
        f1,
        f2,
        retain,
        strip_tiers,
        ordered::OpeningAdditions::from_donor(
            selection.map_or(f2, |s| s.original()),
            retain,
            &dedupe_codes,
            inserted_participants,
        )?,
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
        match reference.0.member(donor).map(DeclaredLanguage::role) {
            Some(DeclaredRole::Primary) => Ok(()),
            Some(DeclaredRole::Secondary | DeclaredRole::Further) | None => {
                Err(MergeError::PrimaryLanguageMismatch {
                    reference: reference.0.primary().clone(),
                    donor: donor.clone(),
                })
            }
        }
    }
}

/// Speaker codes declared in `chat_file`'s `@Participants` header,
/// mapped to their full entry. Empty if the file has no
/// `@Participants` header line (CHAT expects exactly one; this stays
/// defensive rather than assuming).
fn declared_participants(
    chat_file: &ChatFile,
) -> std::collections::HashMap<SpeakerCode, ParticipantEntry> {
    participant_entries(chat_file)
        .cloned()
        .map(|entry| (entry.speaker_code.clone(), entry))
        .collect()
}

fn participant_entries(file: &ChatFile) -> impl Iterator<Item = &ParticipantEntry> {
    file.lines()
        .iter()
        .filter_map(|line| {
            if let Line::Header(header) = line
                && let Header::Participants { entries } = header.as_ref()
            {
                Some(entries.iter())
            } else {
                None
            }
        })
        .flatten()
}

/// Number of main-tier utterances in `chat_file` whose speaker is `code`.
fn utterance_count_for(chat_file: &ChatFile, code: &SpeakerCode) -> usize {
    chat_file
        .lines()
        .as_slice()
        .iter()
        .filter(|line| matches!(line, Line::Utterance(u) if &u.main.speaker == code))
        .count()
}
