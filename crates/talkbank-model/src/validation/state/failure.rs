//! Evidence retained when model validation cannot issue an accepted document.

use super::{
    DeferredMedia, DeferredTiming, DeferredTimingChatFile, RejectedChatFile,
    SharedValidationFailure, TimingRegenerationAdmission, ValidationRecord,
};
use crate::model::{OwnedTranscriptName, TranscriptName, UtteranceCoverage};
use crate::validation::SpeakerTimingFinding;
use crate::validation::shared::{RejectedValidation, SharedValidationRecord};
use crate::{
    ChatFile, CompletedDiagnostics, ErrorCode, ErrorSink, InternalFailure, ParseError,
    RuleSelection,
};
use std::num::NonZeroUsize;

/// Rejected model and its evidence, retained for inspection or repair.
#[derive(Debug)]
pub struct ValidationFailure {
    payload: Box<RejectedPayload>,
    rules: RuleSelection,
    name: OwnedTranscriptName,
}

/// The model and its observations move together in the allocation already
/// needed for a refusal's document. Nested parse outcomes stay small.
#[derive(Debug)]
struct RejectedPayload {
    document: ChatFile,
    evidence: ValidationFailureEvidence,
}

/// A validation refusal carries the typed evidence produced by admission.
#[derive(Debug)]
pub(super) enum ValidationFailureEvidence {
    Internal(InternalFailure),
    Incomplete {
        diagnostics: CompletedDiagnostics,
        errors: Option<NonZeroUsize>,
    },
    Invalid {
        diagnostics: CompletedDiagnostics,
        errors: NonZeroUsize,
        timing: CheckedTiming,
    },
}

/// What the completed check did with its timing requirements.
#[derive(Debug)]
pub(super) enum CheckedTiming {
    /// Speaker timing is attached to individual findings. Media can remain a
    /// merge obligation even without a diagnostic (an untimed unlinked file).
    Reported(Option<DeferredMedia>),
    /// Deferral has already removed the timing requirements from diagnostics.
    Deferred,
}

impl ValidationFailureEvidence {
    fn observe(
        diagnostics: Vec<ParseError>,
    ) -> Result<(CompletedDiagnostics, Option<NonZeroUsize>), InternalFailure> {
        CompletedDiagnostics::admit_with(diagnostics, 0, |count, _, diagnostic| {
            if diagnostic.is_error() {
                *count += 1;
            }
        })
        .map(|(diagnostics, count)| (diagnostics, NonZeroUsize::new(count)))
    }

    /// Classify intrinsic failures and count error findings in one pass.
    pub(super) fn admit<Outcome>(
        diagnostics: Vec<ParseError>,
        coverage: UtteranceCoverage,
        outcome: Outcome,
        refused: impl FnOnce(Outcome) -> CheckedTiming,
    ) -> Result<(CompletedDiagnostics, Outcome), Self> {
        let (diagnostics, errors) = Self::observe(diagnostics).map_err(Self::Internal)?;
        match (coverage, errors) {
            (UtteranceCoverage::Incomplete, errors) => Err(Self::Incomplete {
                diagnostics,
                errors,
            }),
            (UtteranceCoverage::Complete, Some(errors)) => Err(Self::Invalid {
                diagnostics,
                errors,
                timing: refused(outcome),
            }),
            (UtteranceCoverage::Complete, None) => Ok((diagnostics, outcome)),
        }
    }

    /// Construction found an unreadable line before alignment.
    pub(super) fn missing_parse(diagnostic: ParseError) -> Self {
        match Self::observe(vec![diagnostic]) {
            Ok((diagnostics, errors)) => Self::Incomplete {
                diagnostics,
                errors,
            },
            Err(failure) => Self::Internal(failure),
        }
    }

    const fn reason(&self) -> ValidationFailureReason {
        match self {
            Self::Internal(_) => ValidationFailureReason::InternalFailure,
            Self::Incomplete { .. } => ValidationFailureReason::IncompleteParse,
            Self::Invalid { .. } => ValidationFailureReason::Invalidity,
        }
    }

    fn diagnostics(&self) -> &[ParseError] {
        match self {
            Self::Internal(failure) => failure.diagnostics(),
            Self::Incomplete { diagnostics, .. } | Self::Invalid { diagnostics, .. } => {
                diagnostics.diagnostics()
            }
        }
    }

    fn into_diagnostics(self) -> Vec<ParseError> {
        match self {
            Self::Internal(failure) => failure.into_diagnostics(),
            Self::Incomplete { diagnostics, .. } | Self::Invalid { diagnostics, .. } => {
                diagnostics.into_diagnostics()
            }
        }
    }
}

/// Why no accepted-model evidence could be issued. Internal failure takes
/// precedence over input findings and does not assert invalid CHAT.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::validation) enum ValidationFailureReason {
    InternalFailure,
    IncompleteParse,
    Invalidity,
}

impl ValidationFailure {
    pub(super) fn new(
        document: ChatFile,
        evidence: ValidationFailureEvidence,
        rules: RuleSelection,
        name: TranscriptName<'_>,
    ) -> Self {
        Self {
            payload: Box::new(RejectedPayload { document, evidence }),
            rules,
            name: name.to_owned_name(),
        }
    }

    pub(in crate::validation) fn from_internal(
        document: ChatFile,
        failure: InternalFailure,
        rules: RuleSelection,
        name: TranscriptName<'_>,
    ) -> Self {
        Self::new(
            document,
            ValidationFailureEvidence::Internal(failure),
            rules,
            name,
        )
    }

    /// Report the recovery already observed during construction admission.
    pub(crate) fn unreadable_construction(
        document: ChatFile,
        recovered: crate::RecoveredContent,
        rules: RuleSelection,
        errors: &impl ErrorSink,
        name: TranscriptName<'_>,
    ) -> Self {
        let diagnostic = recovered.unparsed_line_diagnostic();
        errors.report_ref(&diagnostic);
        Self::new(
            document,
            ValidationFailureEvidence::missing_parse(diagnostic),
            rules,
            name,
        )
    }

    /// Inspect the original rejected model.
    #[must_use]
    pub fn document(&self) -> &ChatFile {
        &self.payload.document
    }

    /// The speaker timing findings recorded by this attempt, in diagnostic
    /// order. Findings deferred by the selected phase are not reported here.
    pub fn speaker_timing_findings(&self) -> impl Iterator<Item = &SpeakerTimingFinding> {
        self.diagnostics()
            .iter()
            .filter_map(ParseError::speaker_timing)
    }

    /// Share the complete immutable rejection record without copying the AST.
    #[must_use]
    pub fn into_shared(self) -> SharedValidationFailure {
        let RejectedPayload { document, evidence } = *self.payload;
        let state = RejectedValidation::new(evidence.reason());
        SharedValidationRecord::new(
            document,
            self.rules,
            self.name,
            evidence.into_diagnostics(),
            state,
        )
    }

    /// Release unrestricted ownership after withdrawing runtime evidence.
    #[must_use]
    pub fn into_unchecked(self) -> ChatFile {
        self.payload.document.into_unadmitted()
    }

    /// Split this refusal by its reason, so an operation that only one
    /// reason permits is a method of that reason's type: a tool failure, an
    /// incomplete parse, or a model shown only to be invalid
    /// ([`InvalidModel`]).
    #[must_use]
    pub fn classify(self) -> ClassifiedFailure {
        match self.payload.evidence.reason() {
            ValidationFailureReason::InternalFailure => ClassifiedFailure::Internal(self),
            ValidationFailureReason::IncompleteParse => ClassifiedFailure::Incomplete(self),
            ValidationFailureReason::Invalidity => ClassifiedFailure::Invalid(InvalidModel(self)),
        }
    }

    /// Consume input rejection into an owner for read-only planning followed
    /// by application and completed edit admission. The model is moved without
    /// copying its AST. A tool failure is not evidence
    /// about the model, so it is handed back unchanged as `Err`.
    ///
    /// # Errors
    /// Returns the original failure when the tool did not determine validity.
    ///
    /// Guards: callers cannot split a rejected record into an interchangeable draft/findings tuple.
    /// Kind: contract
    /// Not a type: this downstream compiler control pins the consuming repair-owner API against reintroducing the old tuple exit.
    /// State: an isolated caller compiles with an owned validation failure.
    /// Concurrency: none, the compiler checks one caller.
    ///
    /// ```compile_fail,E0308
    /// fn split(failure: talkbank_model::validation::ValidationFailure) {
    ///     if let Ok((draft, findings)) = failure.into_rejection() {
    ///         drop((draft, findings));
    ///     }
    /// }
    /// ```
    pub const fn into_rejection(self) -> Result<RejectedChatFile, Self> {
        match self.payload.evidence.reason() {
            ValidationFailureReason::InternalFailure => Err(self),
            ValidationFailureReason::IncompleteParse | ValidationFailureReason::Invalidity => {
                Ok(RejectedChatFile::new(self))
            }
        }
    }

    pub(super) fn into_repair_parts(self) -> (ChatFile, Vec<ParseError>) {
        let RejectedPayload { document, evidence } = *self.payload;
        (document, evidence.into_diagnostics())
    }

    /// All diagnostics, including warnings, emitted during the attempt.
    #[must_use]
    pub fn diagnostics(&self) -> &[ParseError] {
        self.payload.evidence.diagnostics()
    }

    /// Consume a failed model and retain its original diagnostic batch.
    #[must_use]
    pub fn into_diagnostics(self) -> Vec<ParseError> {
        self.payload.evidence.into_diagnostics()
    }

    /// Release the internal failure when admission observed a tool fault.
    /// Incomplete or invalid input keeps its model and original evidence.
    ///
    /// # Errors
    /// Returns the original input rejection if validation did not observe a tool fault.
    pub fn into_internal_failure(self) -> Result<InternalFailure, Self> {
        match self.payload.evidence {
            ValidationFailureEvidence::Internal(failure) => Ok(failure),
            ValidationFailureEvidence::Incomplete { .. }
            | ValidationFailureEvidence::Invalid { .. } => Err(self),
        }
    }

    /// Rule selection of the failed attempt.
    #[must_use]
    pub const fn rules(&self) -> RuleSelection {
        self.rules
    }

    /// Name against which the model was checked.
    #[must_use]
    pub fn name(&self) -> TranscriptName<'_> {
        self.name.borrow()
    }

    /// Whether unknown or recovered tier provenance prevented full checking.
    #[must_use]
    pub fn has_incomplete_parse(&self) -> bool {
        self.payload.evidence.reason() == ValidationFailureReason::IncompleteParse
    }

    /// Whether the tool failed instead of completing a validity determination.
    #[must_use]
    pub fn has_internal_failure(&self) -> bool {
        self.payload.evidence.reason() == ValidationFailureReason::InternalFailure
    }

    /// What this failure says about the transcript: the one classification
    /// every surface (`validate`, `to-json`, `from-json`, the desktop app)
    /// reads, so one file has one verdict. Any Error-severity finding makes
    /// it invalid, even when a tier that failed its own rule also left the
    /// utterance without complete parse provenance. Only an internal failure,
    /// or missing provenance with no error to show for it, leaves validity
    /// undetermined.
    #[must_use]
    pub const fn verdict(&self) -> FailureVerdict {
        match &self.payload.evidence {
            ValidationFailureEvidence::Invalid { errors, .. }
            | ValidationFailureEvidence::Incomplete {
                errors: Some(errors),
                ..
            } => FailureVerdict::Invalid { errors: *errors },
            ValidationFailureEvidence::Internal(_)
            | ValidationFailureEvidence::Incomplete { errors: None, .. } => {
                FailureVerdict::Undetermined
            }
        }
    }
}

impl ValidationFailure {
    /// Consume the failure into its verdict's owner: the invalid failure
    /// itself, or, when validity was not determined, the tool-failure
    /// evidence (every diagnostic of the attempt, plus one internal finding
    /// naming the missing provenance when no diagnostic already says the
    /// tool failed).
    #[must_use]
    pub fn into_outcome(self) -> FailureOutcome {
        match self.payload.evidence {
            ValidationFailureEvidence::Invalid { errors, .. }
            | ValidationFailureEvidence::Incomplete {
                errors: Some(errors),
                ..
            } => FailureOutcome::Invalid {
                failure: self,
                errors,
            },
            ValidationFailureEvidence::Internal(failure) => FailureOutcome::Undetermined(failure),
            ValidationFailureEvidence::Incomplete {
                diagnostics,
                errors: None,
            } => FailureOutcome::Undetermined(InternalFailure::with_cause(
                diagnostics.into_diagnostics(),
                "validation could not complete: unknown or recovered parse provenance, \
                     with no finding to show for it",
            )),
        }
    }
}

/// A [`ValidationFailure`] consumed into the owner of its verdict.
#[derive(Debug)]
pub enum FailureOutcome {
    /// The transcript is invalid.
    Invalid {
        /// The failure.
        failure: ValidationFailure,
        /// Its Error-severity findings, counted once.
        errors: NonZeroUsize,
    },
    /// Validity was not determined: the tool-failure evidence.
    Undetermined(crate::InternalFailure),
}

/// What a [`ValidationFailure`] establishes about the transcript.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureVerdict {
    /// The transcript is invalid: its Error-severity findings show why.
    Invalid {
        /// How many there are.
        errors: NonZeroUsize,
    },
    /// The tool could not determine validity: an internal failure, or
    /// incomplete provenance with no error to show for it.
    Undetermined,
}

impl std::fmt::Display for ValidationFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.payload.evidence.reason() {
            ValidationFailureReason::InternalFailure => {
                write!(f, "internal tool failure; CHAT validity was not determined")?;
            }
            ValidationFailureReason::IncompleteParse => {
                write!(
                    f,
                    "model validation incomplete: unknown or recovered parse provenance"
                )?;
            }
            ValidationFailureReason::Invalidity => write!(f, "model validation failed")?,
        }
        for diagnostic in self.diagnostics() {
            write!(f, "\n  {} {}", diagnostic.code.as_str(), diagnostic.message)?;
        }
        Ok(())
    }
}

impl std::error::Error for ValidationFailure {}

/// A [`ValidationFailure`] split by why it refused.
#[derive(Debug)]
pub enum ClassifiedFailure {
    /// The tool failed: no evidence about the model.
    Internal(ValidationFailure),
    /// The parse did not establish complete provenance (it recovered, or a
    /// line did not parse).
    Incomplete(ValidationFailure),
    /// Complete provenance, and the model is invalid.
    Invalid(InvalidModel),
}

/// A refusal that showed only invalidity: complete provenance, no tool
/// failure. Made only by [`ValidationFailure::classify`], so the operations
/// that need those facts cannot be called on any other refusal.
#[derive(Debug)]
pub struct InvalidModel(ValidationFailure);

impl InvalidModel {
    /// Consume the refusal straight into timing regeneration admission, for
    /// an operation that will produce the timing whose absence (E544)
    /// refused it. The model moves with the parse provenance validation
    /// observed, and uses the failure's recorded name. Regeneration requires
    /// the default rules, including speaker timing and linkage contradictions.
    /// A completed check covering those requirements can be reused. Other
    /// refusals need fresh regeneration admission.
    ///
    /// # Errors
    /// The new refusal when the model is invalid for a reason other than
    /// its pending timing.
    pub fn into_timing_regeneration(
        self,
        errors: &impl ErrorSink,
    ) -> Result<TimingRegenerationAdmission, ValidationFailure> {
        let mut failure = self.0;
        if failure.rules == RuleSelection::new()
            && let ValidationFailureEvidence::Invalid {
                diagnostics,
                errors: error_count,
                timing: CheckedTiming::Reported(media),
            } = &mut failure.payload.evidence
        {
            let Some(DeferredMedia::UntimedLinked(obligation)) = media else {
                // With no untimed linked declaration, every finding still applies.
                for diagnostic in diagnostics.diagnostics() {
                    errors.report_ref(diagnostic);
                }
                return Err(failure);
            };
            let omitted = diagnostics.report_retaining(errors, |diagnostic| {
                diagnostic.code != ErrorCode::MediaLinkageWithoutTiming
            });
            if let Some(remaining) = NonZeroUsize::new(error_count.get() - omitted) {
                *error_count = remaining;
                return Err(failure);
            }
            let obligation = obligation.clone();
            let RejectedPayload { document, evidence } = *failure.payload;
            let record = ValidationRecord {
                document,
                diagnostics: evidence.into_diagnostics(),
                rules: failure.rules,
                name: failure.name,
            };
            return Ok(TimingRegenerationAdmission::Pending(
                record.into_pending_timing(obligation),
            ));
        }

        // Another rule selection or merge deferral cannot stand in for this check.
        let ValidationFailure { payload, name, .. } = failure;
        #[allow(deprecated)]
        let admission = payload
            .document
            .validate_for_timing_regeneration(errors, name.borrow());
        admission
    }

    /// Consume the refusal into admission with deferred timing, for a
    /// successor transform (a structural merge) that will discharge the
    /// timing requirements that refused it: an untimed linked-media
    /// declaration (E544), pending linkage for an unlinked declaration
    /// (including E552), and speaker timing findings (E362 document order,
    /// E701, E704).
    ///
    /// The same immutable model, alignment, rules, name and completed
    /// validation findings are retained. Only the timing requirements become
    /// obligations. A caller that has yet to validate can instead use
    /// [`ChatFile::validate_construction_deferring_timing`].
    ///
    /// # Errors
    /// A refusal with the remaining diagnostics if any other error persists.
    pub fn into_deferred_timing(
        self,
        errors: &impl ErrorSink,
    ) -> Result<DeferredTimingChatFile, ValidationFailure> {
        let mut failure = self.0;
        let ValidationFailureEvidence::Invalid {
            diagnostics,
            errors: error_count,
            timing,
        } = &mut failure.payload.evidence
        else {
            return Err(failure);
        };
        let CheckedTiming::Reported(media) = std::mem::replace(timing, CheckedTiming::Deferred)
        else {
            // A refusal from deferring already has exactly the remaining findings.
            for diagnostic in diagnostics.diagnostics() {
                errors.report_ref(diagnostic);
            }
            return Err(failure);
        };
        let (mut speaker_timing, deferred_errors) =
            diagnostics.defer_timing(media.as_ref(), errors);
        let remaining = error_count.get() - deferred_errors;
        if let Some(remaining) = NonZeroUsize::new(remaining) {
            *error_count = remaining;
            return Err(failure);
        }
        // Reporting groups by rule. Deferral exposes the walk's file order.
        speaker_timing.sort_by(SpeakerTimingFinding::cmp_file_order);
        let deferred = DeferredTiming::new(media, speaker_timing);
        let RejectedPayload { document, evidence } = *failure.payload;
        Ok(DeferredTimingChatFile::new(
            document,
            deferred,
            evidence.into_diagnostics(),
            failure.rules,
            failure.name,
        ))
    }

    /// The refusal itself, for any other use of a failure.
    #[must_use]
    pub fn into_failure(self) -> ValidationFailure {
        self.0
    }

    /// Borrow the refusal.
    #[must_use]
    pub const fn failure(&self) -> &ValidationFailure {
        &self.0
    }
}
