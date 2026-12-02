//! Pending timing admission is immutable and mutation consumes it into a draft.

use super::{TimingRegenerationAdmission, ValidationFailure};
use crate::model::{OwnedTranscriptName, TranscriptName};
use crate::{ChatFile, ChatFileEdit, ErrorSink, ParseError, RefusedChatEdit};

/// An observed `@Media` declaration whose requirement awaits timing: a
/// linked one with no timing evidence (awaiting timing regeneration, or a
/// successor's timing), or an untimed `unlinked` one whose linkage a
/// successor's timing decides. Which it is, is the variant that holds it
/// ([`DeferredMedia`]); a [`PendingTimingChatFile`] holds only the linked
/// kind. Inspection retains the location from the checked snapshot.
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
#[derive(Debug, Clone, PartialEq, Eq)]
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

/// The media obligation one deferral observed: which requirement the
/// document's `@Media` declaration leaves to the successor transform. Both
/// kinds hold the declaration's location; the variant is the requirement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeferredMedia {
    /// A linked declaration with no timing evidence (E544's condition): the
    /// successor must bring timing, or its output is invalid.
    UntimedLinked(MediaTimingObligation),
    /// An `unlinked` declaration whose linkage the successor's timing
    /// decides. The input may be untimed (valid as it stands) or already
    /// timed (E552 on its own: a merge tool placed timing on a source whose
    /// declaration still describes the untimed source). A merge whose draft
    /// is timed must link it (an `unlinked` declaration with timing is
    /// E552), and one whose draft is untimed keeps it.
    LinkagePending(MediaTimingObligation),
}

impl DeferredMedia {
    /// A linked declaration at `header_location` with no timing evidence.
    pub(crate) const fn untimed_linked(header_location: crate::Location) -> Self {
        Self::UntimedLinked(MediaTimingObligation { header_location })
    }

    /// An `unlinked` declaration at `header_location`, timed or not.
    pub(crate) const fn linkage_pending(header_location: crate::Location) -> Self {
        Self::LinkagePending(MediaTimingObligation { header_location })
    }
}

/// The timing requirements a document was admitted with as obligations
/// instead of findings: the media obligation of its `@Media` declaration
/// ([`DeferredMedia`]: a linked declaration with no timing evidence, E544's
/// condition, or an untimed `unlinked` one whose linkage is pending) and its
/// speaker timing findings (E362 document order, E701, E704), each as the
/// deferral observed it.
///
/// Made only by deferral ([`crate::ChatFile::validate_construction_deferring_timing`], or
/// [`super::InvalidModel::into_deferred_timing`] from a refusal). Empty for
/// a document with no timing requirement, and for every
/// [`crate::ErrorFreeDocument`] read through [`DeferredTimingDocument`]: a
/// valid document's `unlinked` declaration becomes a pending linkage only
/// when that document is admitted by deferral. A successor transform
/// discharges these; its own output is held to complete validation, which
/// reports any that its output still has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeferredTiming {
    media: Option<DeferredMedia>,
    speaker_timing: Vec<crate::validation::SpeakerTimingFinding>,
}

/// What a valid document defers: nothing.
static NOTHING_DEFERRED: DeferredTiming = DeferredTiming {
    media: None,
    speaker_timing: Vec::new(),
};

impl DeferredTiming {
    /// The obligations one deferral observed.
    pub(crate) const fn new(
        media: Option<DeferredMedia>,
        speaker_timing: Vec<crate::validation::SpeakerTimingFinding>,
    ) -> Self {
        Self {
            media,
            speaker_timing,
        }
    }

    /// The media obligation of the document's declaration, if any.
    #[must_use]
    pub const fn media(&self) -> Option<&DeferredMedia> {
        self.media.as_ref()
    }

    /// The speaker timing findings, in the order
    /// [`ChatFile::speaker_timing_findings`] yields them, with the deferred
    /// document's utterance positions.
    #[must_use]
    pub fn speaker_timing(&self) -> &[crate::validation::SpeakerTimingFinding] {
        &self.speaker_timing
    }
}

/// Immutable structure admitted by complete validation except for its timing
/// requirements, which it carries as [`DeferredTiming`] obligations for a
/// successor transform (a structural merge) to discharge.
///
/// It is not valid, and is no [`crate::ErrorFreeDocument`]: no writer, no
/// JSON export and no transform that produces a transcript from a valid one
/// accepts it. Every other finding of complete validation refused it, so a
/// document with any other invalidity never becomes one. Read it through
/// [`DeferredTimingDocument`], which every valid document also implements,
/// with nothing deferred.
///
/// Guards: a document admitted with deferred timing cannot reach a reader of valid transcripts.
/// Kind: contract
/// Not a type: this compiler control pins the absence of the valid-reader capability while the deferral API evolves.
/// State: an isolated caller compiles with a deferred document parameter.
/// Concurrency: none, the compiler checks one caller.
///
/// ```compile_fail,E0277
/// fn reader(_: &impl talkbank_model::ErrorFreeDocument) {}
/// fn deferred(file: &talkbank_model::validation::DeferredTimingChatFile) {
///     reader(file);
/// }
/// ```
#[derive(Debug)]
pub struct DeferredTimingChatFile {
    document: ChatFile,
    deferred: DeferredTiming,
    diagnostics: Vec<ParseError>,
    rules: crate::RuleSelection,
    name: OwnedTranscriptName,
}

impl DeferredTimingChatFile {
    pub(super) const fn new(
        document: ChatFile,
        deferred: DeferredTiming,
        diagnostics: Vec<ParseError>,
        rules: crate::RuleSelection,
        name: OwnedTranscriptName,
    ) -> Self {
        Self {
            document,
            deferred,
            diagnostics,
            rules,
            name,
        }
    }

    /// Inspect the admitted structure without mutation authority.
    #[must_use]
    pub const fn document(&self) -> &ChatFile {
        &self.document
    }

    /// The obligations this admission deferred.
    #[must_use]
    pub const fn deferred_timing(&self) -> &DeferredTiming {
        &self.deferred
    }

    /// Warnings from this admission.
    #[must_use]
    pub fn diagnostics(&self) -> &[ParseError] {
        &self.diagnostics
    }

    /// The rules the admission ran.
    #[must_use]
    pub const fn rules(&self) -> crate::RuleSelection {
        self.rules
    }

    /// Transcript identity used by the admission.
    #[must_use]
    pub fn name(&self) -> TranscriptName<'_> {
        self.name.borrow()
    }

    /// Release a mutable model, consuming the admission: provenance and
    /// computed alignments are withdrawn, as every admitted owner releases
    /// its model, so no mutable copy sits beside a proof that still vouches
    /// for it. The deferred obligations go with the admission.
    #[must_use]
    pub fn into_document(self) -> ChatFile {
        self.document.into_unadmitted()
    }
}

mod deferred_sealed {
    pub trait Sealed {}
}

/// Read capability of a document admitted by complete validation, save for
/// the timing requirements it defers ([`DeferredTiming`]).
///
/// Every [`crate::ErrorFreeDocument`] (a valid document) is one, deferring
/// nothing; a [`DeferredTimingChatFile`] is one deferring its obligations.
/// Sealed, so no other owner can claim either. A transform that can discharge
/// deferred timing (the structural merge) reads its inputs through this, and
/// a transform that cannot keeps requiring [`crate::ErrorFreeDocument`].
pub trait DeferredTimingDocument: deferred_sealed::Sealed {
    /// Lend the document with its obligations, read-only, while this owner
    /// stays borrowed. The two come from one admission and travel together.
    fn deferred_timing_ref(&self) -> DeferredTimingChatRef<'_>;
}

impl<T: crate::ErrorFreeDocument> deferred_sealed::Sealed for T {}

/// A valid document defers nothing.
impl<T: crate::ErrorFreeDocument> DeferredTimingDocument for T {
    fn deferred_timing_ref(&self) -> DeferredTimingChatRef<'_> {
        DeferredTimingChatRef {
            document: crate::ErrorFreeDocument::document(self),
            deferred: &NOTHING_DEFERRED,
        }
    }
}

impl deferred_sealed::Sealed for DeferredTimingChatFile {}

impl DeferredTimingDocument for DeferredTimingChatFile {
    fn deferred_timing_ref(&self) -> DeferredTimingChatRef<'_> {
        DeferredTimingChatRef {
            document: &self.document,
            deferred: &self.deferred,
        }
    }
}

/// A borrowed [`DeferredTimingDocument`]: a document and the obligations its
/// admission deferred, lent together by their owner. Only
/// [`DeferredTimingDocument::deferred_timing_ref`] makes one.
#[derive(Clone, Copy, Debug)]
pub struct DeferredTimingChatRef<'file> {
    document: &'file ChatFile,
    deferred: &'file DeferredTiming,
}

impl<'file> DeferredTimingChatRef<'file> {
    /// The document, for the owner's whole borrow.
    #[must_use]
    pub const fn document(self) -> &'file ChatFile {
        self.document
    }

    /// The obligations its admission deferred (empty for a valid document).
    #[must_use]
    pub const fn deferred_timing(self) -> &'file DeferredTiming {
        self.deferred
    }
}

impl deferred_sealed::Sealed for DeferredTimingChatRef<'_> {}

/// A lent document lends itself again, so a caller holding either kind of
/// owner can pass one borrowed value.
impl DeferredTimingDocument for DeferredTimingChatRef<'_> {
    fn deferred_timing_ref(&self) -> DeferredTimingChatRef<'_> {
        *self
    }
}

impl std::ops::Deref for DeferredTimingChatRef<'_> {
    type Target = ChatFile;
    fn deref(&self) -> &ChatFile {
        self.document
    }
}
