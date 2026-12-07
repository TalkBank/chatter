//! Refusals of the structural merge and their source roles.

use talkbank_model::model::{LanguageCode, LanguageCodes};
use talkbank_model::{ParticipantRole, SpeakerCode, WriteChat};

use super::{DonorIdx, MergeOrigin, OutputIdx, ReferenceIdx, UndischargedObligation};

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
    /// A declaration has no observed role and cannot supply merge metadata.
    #[error("speaker '{speaker}' has no declared participant role")]
    MissingParticipantRole {
        /// Speaker whose declaration must be repaired.
        speaker: SpeakerCode,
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
    /// pending) [`MergeDraft::settle_media`](super::MergeDraft::settle_media) has not settled, or an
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
        /// The retain set passed to [`merge_chat_files`](super::merge_chat_files), surfaced so the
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
    /// donor `[- reference primary]` precode would be W780). A primary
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
