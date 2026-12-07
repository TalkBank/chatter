//! Owned validation evidence. Mutable models and accepted models have distinct APIs.

use super::shared::{SharedValidChatFile, SharedValidationFailure};
use crate::model::{OwnedTranscriptName, TranscriptName};
use crate::{ChatFile, ErrorCollector, ErrorSink, ParseError, RuleSelection, WriteChat};

mod failure;
mod json_export;
mod json_import;
mod json_wire;
mod repair;
mod timing;
pub(super) use failure::ValidationFailureReason;
use failure::{CheckedTiming, ValidationFailureEvidence};
pub use failure::{
    ClassifiedFailure, FailureOutcome, FailureVerdict, InvalidModel, ValidationFailure,
};
pub use json_import::JsonImportRefusal;
pub use repair::{PlannedChatRepair, RejectedChatFile};
pub use timing::{
    DeferredMedia, DeferredTiming, DeferredTimingChatFile, DeferredTimingChatRef,
    DeferredTimingDocument, MediaTimingObligation, PendingTimingChatFile, TimingRegenerationEdit,
    TimingRegenerationFailure,
};

/// How much of the model a REPORT checks: with or without dependent-tier
/// alignment.
///
/// A report's coverage, never a proof's. Every validity proof
/// ([`ValidChatFile`]) comes from an aligned file
/// (`AlignedChatFile::validate`), so it always covers alignment; this value
/// only says what a diagnostics report (`chatter validate --skip-alignment`,
/// `ChatFile::report`) ran.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AlignmentValidation {
    /// Check model rules without computing tier alignment: a partial report.
    Structure,
    /// Also compute and check tier alignments: the complete check.
    IncludeTierAlignment,
}

/// The exact rule selection and alignment coverage of a diagnostics report.
///
/// What a report ran, not what a proof certifies: a proof records only its
/// [`RuleSelection`], because its alignment coverage is always complete.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReportCoverage {
    rules: RuleSelection,
    alignment: AlignmentValidation,
}

impl ReportCoverage {
    /// Select rules and alignment coverage explicitly.
    #[must_use]
    pub const fn new(rules: RuleSelection, alignment: AlignmentValidation) -> Self {
        Self { rules, alignment }
    }

    /// The complete check as a report: default rules, alignment included.
    #[must_use]
    pub const fn complete() -> Self {
        Self::new(
            RuleSelection::new(),
            AlignmentValidation::IncludeTierAlignment,
        )
    }

    /// Rules actually run by this report.
    #[must_use]
    pub const fn rules(&self) -> RuleSelection {
        self.rules
    }

    /// Alignment coverage actually run by this report.
    #[must_use]
    pub const fn alignment(&self) -> AlignmentValidation {
        self.alignment
    }
}

/// Immutable model accepted by complete validation under the recorded rule
/// selection, alignment included.
///
/// Made only by validating an [`AlignedChatFile`], so every utterance of a
/// valid file has its alignments computed and checked; read them through
/// [`Self::aligned_utterances`], which needs no `Option`. This proves model
/// validation, not that a source recording agrees with its transcription. Source parsing diagnostics must be handled before this boundary.
/// It cannot be deserialized or constructed from a raw model. Editing consumes
/// the proof through [`Self::into_unchecked`]. Serialization preserves the existing
/// CHAT/JSON representation without serializing the evidence as transcript content.
///
/// Guards: validated model access remains immutable.
/// Kind: contract
/// Not a type: this compiler control pins the public capability because the downstream assignment must stay rejected when validation-record representations change.
/// State: an isolated caller is compiled with a typed model parameter or literal JSON, without runtime effects.
/// Concurrency: none, the compiler checks one caller.
///
/// ```compile_fail,E0596
/// # fn edit(file: &mut talkbank_model::validation::ValidChatFile) {
/// *file.document().lines_mut() = Vec::new().into();
/// # }
/// ```
///
/// Guards: validation authority cannot enter through JSON deserialization.
/// Kind: contract
/// Not a type: this compiler control pins the public capability because the downstream serde caller must stay rejected across public trait changes.
/// State: an isolated caller is compiled with a typed model parameter or literal JSON, without runtime effects.
/// Concurrency: none, the compiler checks one caller.
///
/// ```compile_fail,E0277
/// # use talkbank_model::validation::ValidChatFile;
/// let forged: ValidChatFile = serde_json::from_str("{}").unwrap();
/// ```
#[derive(Debug, Clone)]
pub struct ValidChatFile {
    document: ChatFile,
    rules: RuleSelection,
    name: OwnedTranscriptName,
    diagnostics: Vec<ParseError>,
}

impl ValidChatFile {
    /// Transfer the model and its complete admission record to a shared owner.
    /// Cloning the resulting proof retains the same payload, rules, name and
    /// diagnostics without repeating validation or copying their contents.
    #[must_use]
    pub fn into_shared(self) -> SharedValidChatFile {
        super::shared::SharedValidationRecord::new(
            self.document,
            self.rules,
            self.name,
            self.diagnostics,
            super::shared::AcceptedValidation::new(),
        )
    }

    /// Borrow the accepted payload without mutation authority.
    #[must_use]
    pub const fn document(&self) -> &ChatFile {
        &self.document
    }

    /// Transfer the payload to an edit that owns its final evidence withdrawal.
    pub(crate) fn into_document_for_edit(self) -> ChatFile {
        self.document
    }

    /// Consume the proof before editing this transcript. The edit is the
    /// input of the transitions that complete one (its own `admit`, or a
    /// consuming transform such as media/timing reconciliation), and it
    /// carries no parse warnings, since this owner holds none.
    #[must_use]
    pub fn into_editable(self) -> crate::ChatFileEdit {
        crate::ChatFileEdit::new(self.into_document_for_edit(), Vec::new())
    }

    /// Release unrestricted ownership after withdrawing source parse health,
    /// alignment metadata and diagnostics.
    #[must_use]
    pub fn into_unchecked(self) -> ChatFile {
        self.document.into_unadmitted()
    }

    /// The rules under which this payload was accepted. Alignment was
    /// always checked.
    #[must_use]
    pub const fn rules(&self) -> RuleSelection {
        self.rules
    }

    /// The name used for filename-dependent checks, or explicit anonymity.
    #[must_use]
    pub fn name(&self) -> TranscriptName<'_> {
        self.name.borrow()
    }

    /// Diagnostics retained from the successful attempt (warnings only).
    #[must_use]
    pub fn diagnostics(&self) -> &[ParseError] {
        &self.diagnostics
    }

    /// Every utterance in file order with the alignment validation checked.
    /// If an internal invariant fails, the unaligned turn remains visible as
    /// `Err` at its original position.
    pub fn aligned_utterances(
        &self,
    ) -> impl Iterator<Item = Result<AlignedUtterance<'_>, &crate::Utterance>> {
        self.document.utterances().map(AlignedUtterance::new)
    }
}

impl std::borrow::Borrow<ChatFile> for ValidChatFile {
    fn borrow(&self) -> &ChatFile {
        self.document()
    }
}

/// Read access to the validated model, wherever a reader takes a
/// [`ChatFile`]. Read-only: editing consumes the proof
/// ([`ValidChatFile::into_editable`], or [`ValidChatFile::into_unchecked`]
/// for a raw model).
impl std::ops::Deref for ValidChatFile {
    type Target = ChatFile;

    fn deref(&self) -> &ChatFile {
        self.document()
    }
}

/// The canonical CHAT writer. A valid transcript is the only whole-file value
/// it accepts: a bare [`ChatFile`] (a recovered parse, a draft, an edit in
/// progress) claims nothing and writes nothing.
impl WriteChat for ValidChatFile {
    fn write_chat<W: crate::model::ChatWriter>(&self, writer: &mut W) -> Result<(), W::Error> {
        self.document.write_lines(writer)
    }
}

/// The public JSON schema describes valid transcripts: it is generated from
/// this type. Its shape is the model's own (a valid file serializes as its
/// document), with every recovery-only variant omitted, since validation
/// always refuses them (`#[schemars(skip)]` on each).
impl schemars::JsonSchema for ValidChatFile {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        <json_export::ChatJson<'_> as schemars::JsonSchema>::schema_name()
    }

    fn schema_id() -> std::borrow::Cow<'static, str> {
        "talkbank_model::validation::ValidChatFile".into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        <json_export::ChatJson<'_> as schemars::JsonSchema>::json_schema(generator)
    }
}

impl serde::Serialize for ValidChatFile {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        json_export::ChatJson::from_valid(self).serialize(serializer)
    }
}

/// Regeneration may start from a complete retained document or from a checked
/// working document with an explicit remaining media/timing obligation.
#[derive(Debug)]
pub enum TimingRegenerationAdmission {
    /// All requirements are already satisfied.
    Ready(ValidChatFile),
    /// Timing must be established before complete output admission.
    Pending(PendingTimingChatFile),
}

/// Forward a borrowed observation, then move the diagnostic into its owning record.
struct RecordingSink<'a, S> {
    collected: &'a ErrorCollector,
    target: &'a S,
}

impl<S: ErrorSink> ErrorSink for RecordingSink<'_, S> {
    fn report(&self, diagnostic: ParseError) {
        self.target.report_ref(&diagnostic);
        self.collected.report(diagnostic);
    }
}

/// Completed validation retains its model, findings and identity. What a
/// phase hands back beside it (a timing obligation) is returned with it, not
/// stored in it, so no field is meaningful for one phase only.
struct ValidationRecord {
    document: ChatFile,
    diagnostics: Vec<ParseError>,
    rules: RuleSelection,
    name: OwnedTranscriptName,
}

impl ValidationRecord {
    /// The complete proof, for a phase that leaves no timing obligation.
    fn into_valid(self) -> ValidChatFile {
        ValidChatFile {
            document: self.document,
            rules: self.rules,
            name: self.name,
            diagnostics: self.diagnostics,
        }
    }

    /// The admission of a phase that deferred its timing requirements.
    fn into_deferred(self, deferred: DeferredTiming) -> DeferredTimingChatFile {
        DeferredTimingChatFile::new(
            self.document,
            deferred,
            self.diagnostics,
            self.rules,
            self.name,
        )
    }

    /// Finish regeneration admission with the linked media obligation, if any.
    fn into_regeneration(self, media: Option<DeferredMedia>) -> TimingRegenerationAdmission {
        match media {
            Some(DeferredMedia::UntimedLinked(obligation)) => {
                TimingRegenerationAdmission::Pending(self.into_pending_timing(obligation))
            }
            None | Some(DeferredMedia::LinkagePending(_)) => {
                TimingRegenerationAdmission::Ready(self.into_valid())
            }
        }
    }

    fn into_pending_timing(self, obligation: MediaTimingObligation) -> PendingTimingChatFile {
        PendingTimingChatFile::new(self.document, obligation, self.diagnostics, self.name)
    }
}

/// Construction input whose actual lines have passed the recovery check.
/// There is no mutable document access between that check and alignment.
struct AdmittedConstruction {
    document: ChatFile,
}

/// Readable structure whose construction provenance is ready for validation.
struct PreparedConstruction(AdmittedConstruction);

/// Preserve the rejected input and its first unreadable line together.
struct UnreadableConstruction {
    document: ChatFile,
    recovered: crate::RecoveredContent,
}

impl UnreadableConstruction {
    fn into_failure(
        self,
        rules: RuleSelection,
        errors: &impl ErrorSink,
        name: TranscriptName<'_>,
    ) -> ValidationFailure {
        ValidationFailure::unreadable_construction(
            self.document,
            self.recovered,
            rules,
            errors,
            name,
        )
    }
}

impl AdmittedConstruction {
    fn admit(document: ChatFile) -> Result<Self, UnreadableConstruction> {
        match crate::parser_api::first_recovery(&document) {
            Some(recovered) => Err(UnreadableConstruction {
                document,
                recovered,
            }),
            None => Ok(Self { document }),
        }
    }

    /// Only enrich runtime provenance here. The admitted lines stay intact.
    fn prepare_authored(mut self) -> PreparedConstruction {
        for line in self.document.lines_mut() {
            if let crate::Line::Utterance(utterance) = line {
                utterance.prepare_construction_validation();
            }
        }
        PreparedConstruction(self)
    }

    fn prepare_edit(edited: crate::EditedChatFile) -> PreparedConstruction {
        let mut document = edited.into_document_for_validation();
        for line in document.lines_mut() {
            if let crate::Line::Utterance(utterance) = line {
                utterance.prepare_completed_edit_validation();
            }
        }
        PreparedConstruction(Self { document })
    }

    fn align_retained(self) -> AlignedChatFile {
        AlignedChatFile::align(self.document)
    }
}

impl PreparedConstruction {
    /// The one preparation of a raw model for validation, shared by
    /// [`ChatFile::validate_construction`] and
    /// [`ChatFile::validate_for_timing_regeneration`]: construction admission
    /// (no line that did not parse), then construction provenance for every
    /// utterance whose provenance is unknown. A refusal is reported under
    /// `rules` and withdraws whatever it granted.
    fn of_raw(
        document: ChatFile,
        rules: RuleSelection,
        errors: &impl ErrorSink,
        name: TranscriptName<'_>,
    ) -> Result<Self, ValidationFailure> {
        AdmittedConstruction::admit(document)
            .map(AdmittedConstruction::prepare_authored)
            .map_err(|refused| refused.into_failure(rules, errors, name))
    }

    fn validate(
        self,
        rules: RuleSelection,
        errors: &impl ErrorSink,
        name: TranscriptName<'_>,
    ) -> Result<ValidChatFile, ValidationFailure> {
        self.0.align_retained().validate(rules, errors, name)
    }

    fn validate_regenerating(
        self,
        errors: &impl ErrorSink,
        name: TranscriptName<'_>,
    ) -> Result<TimingRegenerationAdmission, ValidationFailure> {
        self.0.align_retained().validate_regenerating(errors, name)
    }

    fn validate_deferring(
        self,
        rules: RuleSelection,
        errors: &impl ErrorSink,
        name: TranscriptName<'_>,
    ) -> Result<DeferredTimingChatFile, ValidationFailure> {
        self.0
            .align_retained()
            .validate_deferring(rules, errors, name)
    }
}

impl ChatFile {
    /// Validate an explicitly assembled typed document without reparsing CHAT:
    /// construction admission, alignment, then complete validation under
    /// `rules`.
    ///
    /// The one route from a raw model to a [`ValidChatFile`]. It certifies
    /// only the supplied structure, never its completeness relative to
    /// original source text. A model holding a line that did not parse (a
    /// recovery node) is refused before alignment, whether or not anything
    /// reported it, and recorded parser recovery inside a line still rejects.
    /// Unknown utterances are checked as new constructions. Only success
    /// returns validity. Failure keeps the observed computations in an
    /// immutable rejection, with no mutation or output authority.
    pub fn validate_construction(
        self,
        rules: RuleSelection,
        errors: &impl ErrorSink,
        name: TranscriptName<'_>,
    ) -> Result<ValidChatFile, ValidationFailure> {
        PreparedConstruction::of_raw(self, rules, errors, name)?.validate(rules, errors, name)
    }

    /// Validate an assembled typed document for a successor transform (a
    /// structural merge), with its timing requirements kept as obligations
    /// instead of findings: an untimed linked-media declaration (E544) and
    /// speaker timing findings (E362 document order, E701, E704). An
    /// `unlinked` declaration is kept as a pending linkage
    /// ([`super::DeferredMedia::LinkagePending`]), whether the input is
    /// untimed (valid on its own) or already timed (E552 on its own, when
    /// the merge tool placed timing on the input): the successor's timing
    /// decides the linkage, so the successor settles it.
    ///
    /// The same construction admission, alignment and complete check sequence
    /// as [`Self::validate_construction`]; every other finding still refuses.
    /// A document with no timing requirement is admitted with empty
    /// [`super::DeferredTiming`], so a caller admits every input of the
    /// transform once, into one type, whether or not it defers anything.
    ///
    /// # Errors
    /// The refusal when the document is invalid for any reason other than
    /// the deferred timing requirements.
    pub fn validate_construction_deferring_timing(
        self,
        rules: RuleSelection,
        errors: &impl ErrorSink,
        name: TranscriptName<'_>,
    ) -> Result<DeferredTimingChatFile, ValidationFailure> {
        PreparedConstruction::of_raw(self, rules, errors, name)?
            .validate_deferring(rules, errors, name)
    }

    pub(crate) fn validate_edited_construction(
        edited: crate::EditedChatFile,
        rules: RuleSelection,
        errors: &impl ErrorSink,
        name: TranscriptName<'_>,
    ) -> Result<ValidChatFile, ValidationFailure> {
        AdmittedConstruction::prepare_edit(edited).validate(rules, errors, name)
    }

    pub(crate) fn validate_edited_timing_regeneration(
        edited: crate::EditedChatFile,
        errors: &impl ErrorSink,
        name: TranscriptName<'_>,
    ) -> Result<TimingRegenerationAdmission, ValidationFailure> {
        AdmittedConstruction::prepare_edit(edited).validate_regenerating(errors, name)
    }

    /// Admit retained structure for a timing-producing operation, without
    /// treating an outstanding linked-media requirement as complete validity.
    /// Recovery refusal, alignment and all default structure, provenance and
    /// internal-failure checks remain mandatory. Source-dependent eligibility
    /// belongs to the parser's source-bound removal plan, not to this generic
    /// model operation.
    ///
    /// Provenance is admitted exactly as [`Self::validate_construction`]
    /// admits it: an utterance with unknown provenance (one released by
    /// `into_unchecked`, or assembled by hand) is checked as a new
    /// construction, parser provenance is kept, and a recorded parser
    /// recovery still refuses, since no withdrawal removes one.
    /// A failure retains the immutable observation.
    /// [`InvalidModel::into_timing_regeneration`] is the consuming
    /// route that never releases the model.
    #[deprecated(note = "a refused model: `ValidationFailure::classify`, then \
                `ClassifiedFailure::Invalid(model) => model.into_timing_regeneration(..)`; \
                kept until downstream adopts that route")]
    pub fn validate_for_timing_regeneration(
        self,
        errors: &impl ErrorSink,
        name: TranscriptName<'_>,
    ) -> Result<TimingRegenerationAdmission, ValidationFailure> {
        PreparedConstruction::of_raw(self, RuleSelection::new(), errors, name)?
            .validate_regenerating(errors, name)
    }
}

/// A model in the alignment phase: admitted (by a parse or as a
/// construction), with every utterance's intrinsic alignments computed and
/// each mismatch recorded in its alignment set, awaiting validation.
///
/// Made only by aligning an admitted model ([`crate::ErrorFreeChatFile::align`],
/// or construction admission inside [`ChatFile::validate_construction`]), and
/// the only thing that validates into a [`ValidChatFile`]. Alignment is total:
/// a mismatch is a finding for validation to report, never a refusal.
///
/// It holds each utterance's Phon findings from the one Phon admission the
/// alignment ran, for validation to report with that utterance; the document
/// is private, so nothing can edit it between the two.
#[derive(Debug)]
pub struct AlignedChatFile {
    document: ChatFile,
    utterances: crate::model::AlignedUtterances,
    end: crate::model::DocumentEnd,
}

impl AlignedChatFile {
    /// Compute every utterance's alignments. Total.
    pub(crate) fn align(document: ChatFile) -> Self {
        Self::align_with_end(document, crate::model::DocumentEnd::Detached)
    }

    pub(crate) fn align_with_end(mut document: ChatFile, end: crate::model::DocumentEnd) -> Self {
        let utterances = crate::model::align_for_admission(&mut document);
        Self {
            document,
            utterances,
            end,
        }
    }

    /// The aligned model, read-only.
    #[must_use]
    pub const fn document(&self) -> &ChatFile {
        &self.document
    }

    /// Validate under `rules`, accepting warnings and rejecting errors. The
    /// internal collector owns the verdict: even a sink that discards errors
    /// cannot change rejection into success. Unknown or recovered tier
    /// provenance also rejects, because validation may have skipped checks on
    /// those tiers.
    pub(crate) fn validate(
        self,
        rules: RuleSelection,
        errors: &impl ErrorSink,
        name: TranscriptName<'_>,
    ) -> Result<ValidChatFile, ValidationFailure> {
        self.validate_owned(
            rules,
            errors,
            name,
            |document, utterances, sink, end| {
                document.validate_complete(utterances, rules, sink, name, end)
            },
            CheckedTiming::Reported,
        )
        .map(|(record, _)| record.into_valid())
    }

    /// Validate for timing regeneration: complete default rules, with an
    /// untimed linked-media declaration kept as an obligation.
    fn validate_regenerating(
        self,
        errors: &impl ErrorSink,
        name: TranscriptName<'_>,
    ) -> Result<TimingRegenerationAdmission, ValidationFailure> {
        let (record, media) = self.validate_owned(
            RuleSelection::new(),
            errors,
            name,
            |document, utterances, sink, end| {
                document.validate_regenerating_timing(utterances, sink, name, end)
            },
            CheckedTiming::Reported,
        )?;
        Ok(record.into_regeneration(media))
    }

    /// Validate for a successor transform under `rules`, with the timing
    /// requirements (an untimed linked-media declaration, the speaker timing
    /// findings) kept as obligations instead of findings. Reached from a
    /// construction ([`ChatFile::validate_construction_deferring_timing`])
    /// and from an error-free parse
    /// ([`crate::ErrorFreeChatFile::validate_deferring_timing`]).
    pub(crate) fn validate_deferring(
        self,
        rules: RuleSelection,
        errors: &impl ErrorSink,
        name: TranscriptName<'_>,
    ) -> Result<DeferredTimingChatFile, ValidationFailure> {
        let (record, deferred) = self.validate_owned(
            rules,
            errors,
            name,
            |document, utterances, sink, end| {
                document.validate_deferring_timing(utterances, rules, sink, name, end)
            },
            |_| CheckedTiming::Deferred,
        )?;
        Ok(record.into_deferred(deferred))
    }

    /// Run `check`, one phase of the complete check sequence, over the
    /// aligned document, and admit the result. The collector owns the
    /// verdict; what the phase hands back is returned beside the record.
    fn validate_owned<S: ErrorSink, Outcome>(
        self,
        rules: RuleSelection,
        errors: &S,
        name: TranscriptName<'_>,
        check: impl FnOnce(
            &ChatFile,
            crate::model::AlignedUtterances,
            &RecordingSink<'_, S>,
            crate::model::DocumentEnd,
        ) -> Outcome,
        refused: impl FnOnce(Outcome) -> CheckedTiming,
    ) -> Result<(ValidationRecord, Outcome), ValidationFailure> {
        let Self {
            document,
            utterances,
            end,
        } = self;
        let collected = ErrorCollector::new();
        let sink = RecordingSink {
            collected: &collected,
            target: errors,
        };
        let coverage = utterances.coverage();
        end.admit_text(&document, &sink);
        let outcome = check(&document, utterances, &sink, end);
        match ValidationFailureEvidence::admit(collected.into_vec(), coverage, outcome, refused) {
            Ok((diagnostics, outcome)) => Ok((
                ValidationRecord {
                    document,
                    diagnostics: diagnostics.into_diagnostics(),
                    rules,
                    name: name.to_owned_name(),
                },
                outcome,
            )),
            Err(evidence) => Err(ValidationFailure::new(document, evidence, rules, name)),
        }
    }
}

impl std::borrow::Borrow<ChatFile> for AlignedChatFile {
    fn borrow(&self) -> &ChatFile {
        self.document()
    }
}

/// One utterance of a [`ValidChatFile`] with the alignments its validation
/// checked. Made only by [`ValidChatFile::aligned_utterances`].
#[derive(Debug, Clone, Copy)]
pub struct AlignedUtterance<'file> {
    utterance: &'file crate::Utterance,
    alignments: &'file crate::model::AlignmentSet,
}

impl<'file> AlignedUtterance<'file> {
    fn new(utterance: &'file crate::Utterance) -> Result<Self, &'file crate::Utterance> {
        let alignments = utterance.alignments().ok_or(utterance)?;
        Ok(Self {
            utterance,
            alignments,
        })
    }

    /// The utterance.
    #[must_use]
    pub const fn utterance(self) -> &'file crate::Utterance {
        self.utterance
    }

    /// The utterance's alignments, as the alignment phase computed them.
    #[must_use]
    pub const fn alignments(self) -> &'file crate::model::AlignmentSet {
        self.alignments
    }
}

impl std::borrow::Borrow<ChatFile> for ValidationFailure {
    fn borrow(&self) -> &ChatFile {
        self.document()
    }
}

#[cfg(test)]
mod tests {
    use crate::model::TranscriptName;
    use crate::{ChatFile, NullErrorSink};

    /// Guards: A caller that discards diagnostics still cannot obtain a validity proof for invalid input.
    /// Kind: boundary
    /// Not a type: Raw constructors and JSON can still supply an empty line sequence, so model-only admission must actually emit its missing-header findings when the presentation sink discards them.
    /// State: An empty raw model and a diagnostic-discarding sink, both local values.
    /// Concurrency: No shared resources or mutation outside the consumed model.
    #[test]
    fn discarded_errors_cannot_authorize_valid_output() -> Result<(), Box<dyn std::error::Error>> {
        let result = ChatFile::new(vec![]).validate_construction(
            crate::RuleSelection::new(),
            &NullErrorSink,
            TranscriptName::Anonymous,
        );
        assert!(result.is_err());
        let rejected = result.err().ok_or("expected an error, found a success")?;
        assert_ne!(rejected.diagnostics(), []);
        assert!(rejected.document().lines().is_empty());
        Ok(())
    }
}
