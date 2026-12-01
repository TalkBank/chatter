//! Pending timing admission is immutable and mutation consumes it into a draft.

use super::{TimingRegenerationAdmission, ValidationFailure};
use crate::model::{OwnedTranscriptName, TranscriptName};
use crate::{ChatFile, ChatFileEdit, ErrorSink, ParseError, RefusedChatEdit};

/// The observed linked-media declaration awaiting timing regeneration.
/// Inspection retains the location from the checked snapshot.
///
/// Guards: a copied obligation cannot certify a different model.
/// Kind: contract
/// Not a type: this compiler control pins the absence of an independent model-admission operation on location receipts.
/// State: an isolated caller compiles with a pending transcript and another model.
/// Concurrency: none, the compiler checks one caller.
///
/// ```compile_fail,E0599
/// fn judge(pending: &talkbank_model::validation::PendingTimingChatFile,
///          other: &talkbank_model::ChatFile) {
///     let _ = pending.obligation().clone().discharge(other);
/// }
/// ```
#[derive(Debug, Clone)]
pub struct MediaTimingObligation {
    header_location: crate::Location,
}

impl MediaTimingObligation {
    /// The retained declaration that requires actual timing evidence.
    #[must_use]
    pub const fn header_location(&self) -> crate::Location {
        self.header_location
    }
}

/// Immutable retained structure with an outstanding linked-media requirement.
/// Editing consumes this snapshot's admission, findings and obligation.
///
/// Guards: pending timing admission cannot directly issue complete validity.
/// Kind: contract
/// Not a type: this compiler control pins the public capability distinction while regeneration APIs evolve.
/// State: an isolated caller compiles with an owned pending transcript parameter.
/// Concurrency: none, the compiler checks one caller.
///
/// ```compile_fail,E0599
/// fn certify(pending: talkbank_model::validation::PendingTimingChatFile) {
///     let _ = pending.into_valid_file();
/// }
/// ```
///
/// Guards: pending admission grants inspection until mutation consumes that admission.
/// Kind: contract
/// Not a type: this compiler control pins the public mutation prerequisite of timing regeneration.
/// State: an isolated caller compiles with an owned pending transcript parameter.
/// Concurrency: none, the compiler checks one caller.
///
/// ```compile_fail,E0599
/// fn mutate(mut pending: talkbank_model::validation::PendingTimingChatFile) {
///     let _ = pending.document_mut();
/// }
/// ```
#[derive(Debug)]
pub struct PendingTimingChatFile {
    document: ChatFile,
    obligation: MediaTimingObligation,
    diagnostics: Vec<ParseError>,
    name: OwnedTranscriptName,
}

impl PendingTimingChatFile {
    pub(super) const fn new(
        document: ChatFile,
        header_location: crate::Location,
        diagnostics: Vec<ParseError>,
        name: OwnedTranscriptName,
    ) -> Self {
        Self {
            document,
            obligation: MediaTimingObligation { header_location },
            diagnostics,
            name,
        }
    }

    /// Inspect the exact retained structure without mutation authority.
    #[must_use]
    pub const fn document(&self) -> &ChatFile {
        &self.document
    }

    /// Outstanding requirement observed in this snapshot.
    #[must_use]
    pub const fn obligation(&self) -> &MediaTimingObligation {
        &self.obligation
    }

    /// Warnings from this retained-structure admission.
    #[must_use]
    pub fn diagnostics(&self) -> &[ParseError] {
        &self.diagnostics
    }

    /// Transcript identity used by the original validation attempt.
    #[must_use]
    pub fn name(&self) -> TranscriptName<'_> {
        self.name.borrow()
    }

    /// Copy the retained structure into a separate plain edit, for a
    /// producer that attempts the timing more than once. The copy carries
    /// neither this snapshot's obligation nor its regeneration admission: it
    /// completes only through its own admission and complete validation,
    /// which holds a still-untimed result to the linked-media rule.
    #[must_use]
    pub fn edit_copy(&self) -> ChatFileEdit {
        ChatFileEdit::new(self.document.clone(), Vec::new())
    }

    /// Consume snapshot evidence before changing the retained model.
    /// Prior validation findings are superseded by completion's fresh attempt.
    #[must_use]
    pub fn into_editable(self) -> TimingRegenerationEdit {
        TimingRegenerationEdit {
            edit: ChatFileEdit::new(self.document, Vec::new()),
            name: self.name,
        }
    }
}

/// A timing-regeneration draft retaining its original transcript identity.
/// Completion withdraws stale metadata and revalidates the edited construction.
///
/// Guards: an unfinished regeneration edit cannot be serialized as admitted CHAT.
/// Kind: contract
/// Not a type: this compiler control pins the absence of writer capability on the mutable phase.
/// State: an isolated caller compiles with an owned regeneration edit parameter.
/// Concurrency: none, the compiler checks one caller.
///
/// ```compile_fail,E0277
/// fn publish(edit: talkbank_model::validation::TimingRegenerationEdit) {
///     fn writer(_: &impl talkbank_model::WriteChat) {}
///     writer(&edit);
/// }
/// ```
///
/// Guards: completing regeneration consumes that draft exactly once.
/// Kind: contract
/// Not a type: this compiler control pins ownership at the public completion edge.
/// State: an isolated caller compiles with an owned regeneration edit and a discarding sink.
/// Concurrency: none, the compiler checks one caller.
///
/// ```compile_fail,E0382
/// fn twice(edit: talkbank_model::validation::TimingRegenerationEdit) {
///     let _ = edit.complete(&talkbank_model::NullErrorSink);
///     let _ = edit.complete(&talkbank_model::NullErrorSink);
/// }
/// ```
#[derive(Debug)]
pub struct TimingRegenerationEdit {
    edit: ChatFileEdit,
    name: OwnedTranscriptName,
}

impl TimingRegenerationEdit {
    /// Inspect the current draft without admission authority.
    #[must_use]
    pub const fn document(&self) -> &ChatFile {
        self.edit.document()
    }

    /// Modify the draft whose completion will re-establish model facts.
    pub const fn document_mut(&mut self) -> &mut ChatFile {
        self.edit.document_mut()
    }

    /// Identity retained across editing and completion.
    #[must_use]
    pub fn name(&self) -> TranscriptName<'_> {
        self.name.borrow()
    }

    /// Complete edit admission and run all regeneration rules once.
    /// Fresh validation returns complete admission or a new pending snapshot.
    /// Recovery and validation refusals retain their candidate and name.
    pub fn complete(
        self,
        errors: &impl ErrorSink,
    ) -> Result<TimingRegenerationAdmission, TimingRegenerationFailure> {
        let completed = match self.edit.admit() {
            Ok(completed) => completed,
            Err(refused) => {
                return Err(TimingRegenerationFailure::Edit {
                    refused,
                    name: self.name,
                });
            }
        };
        // The deprecated public route is the shared body of this one; it is
        // deprecated for callers holding a released model, not here.
        #[allow(deprecated)]
        let admitted = completed.validate_for_timing_regeneration(errors, self.name.borrow());
        admitted.map_err(TimingRegenerationFailure::Validation)
    }
}

/// Actual candidate retained when regeneration completion refuses admission.
#[derive(Debug, thiserror::Error)]
pub enum TimingRegenerationFailure {
    /// The edited structure still contains parser recovery.
    #[error("{refused}")]
    Edit {
        /// Refused draft and its concrete recovery site.
        refused: RefusedChatEdit,
        /// Original identity retained with this draft.
        name: OwnedTranscriptName,
    },
    /// Complete regeneration validation rejected this edited model.
    #[error(transparent)]
    Validation(ValidationFailure),
}
