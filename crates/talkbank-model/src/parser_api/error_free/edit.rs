//! Consuming edits withdraw admission until their completed payload is checked.

use std::borrow::Borrow;

use super::{ErrorFreeChatFile, RecoveredContent, recovery_in_line};
use crate::model::TranscriptName;
use crate::validation::{ValidChatFile, ValidationFailure};
use crate::{ChatFile, ErrorSink, Line, ParseError, RuleSelection};

/// An owned editing phase consumed from an admitted or rejected model record.
/// Mutable access grants no completed parse or validation capability.
///
/// Guards: an unfinished edit cannot supply admitted input to a reader or writer.
/// Kind: contract
/// Not a type: this compiler control pins the sealed capability restriction against accidental implementations for drafts.
/// State: a downstream caller is compiled with an owned edit parameter and no resources.
/// Concurrency: none, the compiler checks one caller.
///
/// ```compile_fail,E0277
/// fn publish(edit: talkbank_model::ChatFileEdit) {
///     fn writer(_: &impl talkbank_model::ErrorFreeDocument) {}
///     writer(&edit);
/// }
/// ```
///
/// Guards: an unfinished edit cannot lend an admitted utterance.
/// Kind: contract
/// Not a type: this compiler control protects the method boundary used by source-bound transforms.
/// State: a downstream caller is compiled with an edit parameter.
/// Concurrency: none, the compiler checks one caller.
///
/// ```compile_fail,E0599
/// fn split(edit: talkbank_model::ChatFileEdit) {
///     let _ = edit.error_free_utterances();
/// }
/// ```
#[derive(Debug, Clone)]
pub struct ChatFileEdit {
    document: ChatFile,
    warnings: Vec<ParseError>,
}

impl ChatFileEdit {
    pub(crate) const fn new(document: ChatFile, warnings: Vec<ParseError>) -> Self {
        Self { document, warnings }
    }

    /// Inspect the current candidate without admission authority.
    #[must_use]
    pub const fn document(&self) -> &ChatFile {
        &self.document
    }

    /// Modify the candidate before its consuming readmission.
    pub const fn document_mut(&mut self) -> &mut ChatFile {
        &mut self.document
    }

    /// Release the candidate with its old derived evidence withdrawn.
    #[must_use]
    pub fn into_document(self) -> ChatFile {
        self.document.into_unadmitted()
    }

    /// Consume the completed edit and admit its recovery-free structure.
    /// The same pass withdraws source parse health, alignments and diagnostics.
    /// Model validity requires construction validation.
    pub fn admit(self) -> Result<ErrorFreeChatFile<EditedChatFile>, RefusedChatEdit> {
        self.complete()
            .map_err(|rejected| RefusedChatEdit(Box::new(rejected)))
    }

    /// Observe the completed edit once. Each caller chooses which refusal
    /// needs to own the candidate before allocating its public error.
    fn complete(mut self) -> Result<ErrorFreeChatFile<EditedChatFile>, UnreadableEdit> {
        let mut recovered = None;
        for (index, line) in self
            .document
            .lines_mut()
            .as_mut_slice()
            .iter_mut()
            .enumerate()
        {
            if recovered.is_none() {
                recovered = recovery_in_line(index, line);
            }
            if let Line::Utterance(utterance) = line {
                utterance.forget_edit_metadata();
            }
        }
        if let Some(recovered) = recovered {
            return Err(UnreadableEdit {
                edit: self,
                recovered,
            });
        }
        Ok(ErrorFreeChatFile {
            document: EditedChatFile(self.document),
            warnings: self.warnings,
        })
    }

    /// Complete recovery admission and validate this same edited model.
    /// The input's parse warnings describe the old source. The returned
    /// validation record owns the new model's findings.
    ///
    /// # Errors
    /// The edit retains parse recovery or its completed construction fails
    /// validation. Either refusal keeps the edited model and its findings.
    pub fn validate(
        self,
        rules: RuleSelection,
        errors: &impl ErrorSink,
        name: TranscriptName<'_>,
    ) -> Result<ValidChatFile, ValidationFailure> {
        let completed = self.complete().map_err(|refused| {
            ValidationFailure::unreadable_construction(
                refused.edit.document,
                refused.recovered,
                rules,
                errors,
                name,
            )
        })?;
        completed.validate(rules, errors, name)
    }
}

impl std::ops::Deref for ChatFileEdit {
    type Target = ChatFile;

    fn deref(&self) -> &ChatFile {
        self.document()
    }
}

impl std::ops::DerefMut for ChatFileEdit {
    fn deref_mut(&mut self) -> &mut ChatFile {
        self.document_mut()
    }
}

/// Recovery-free structure completed by the edit admission boundary.
/// Its provenance is construction, and its derived relationships are uncomputed.
#[derive(Debug, Clone, PartialEq)]
pub struct EditedChatFile(ChatFile);

impl EditedChatFile {
    pub(crate) fn into_document_for_validation(self) -> ChatFile {
        self.0
    }
}

impl Borrow<ChatFile> for EditedChatFile {
    fn borrow(&self) -> &ChatFile {
        &self.0
    }
}

impl ErrorFreeChatFile<EditedChatFile> {
    /// Consume admission before editing this constructed payload again.
    #[must_use]
    pub fn into_editable(self) -> ChatFileEdit {
        ChatFileEdit::new(self.document.0, self.warnings)
    }

    /// Release the completed construction without admission authority.
    #[must_use]
    pub fn into_document(self) -> ChatFile {
        self.document.0
    }

    /// Consume a completed edit through model-only construction validation.
    /// The returned record retains model findings. Input parse warnings belong
    /// to the caller's source record when using this model-only operation.
    pub fn validate(
        self,
        rules: crate::RuleSelection,
        errors: &impl crate::ErrorSink,
        name: crate::model::TranscriptName<'_>,
    ) -> Result<crate::validation::ValidChatFile, crate::validation::ValidationFailure> {
        ChatFile::validate_edited_construction(self.document, rules, errors, name)
    }

    /// Consume a completed repair through construction-aware timing admission.
    /// A pending media obligation remains attached to this same model.
    /// This model-only operation consumes the input parse-warning owner.
    pub fn validate_for_timing_regeneration(
        self,
        errors: &impl crate::ErrorSink,
        name: crate::model::TranscriptName<'_>,
    ) -> Result<crate::validation::TimingRegenerationAdmission, crate::validation::ValidationFailure>
    {
        ChatFile::validate_edited_timing_regeneration(self.document, errors, name)
    }

    /// Consume the completed edit through model-owned construction validation.
    pub fn validated(
        self,
        rules: crate::RuleSelection,
        errors: &impl crate::ErrorSink,
        name: crate::model::TranscriptName<'_>,
    ) -> Result<
        ErrorFreeChatFile<crate::validation::ValidChatFile>,
        crate::validation::ValidationFailure,
    > {
        let document = ChatFile::validate_edited_construction(self.document, rules, errors, name)?;
        Ok(ErrorFreeChatFile {
            document,
            warnings: self.warnings,
        })
    }
}

/// A refused edit retains the entire candidate, original warnings and recovery site.
#[derive(Debug, thiserror::Error)]
#[error("the completed edit contains {}", .0.recovered)]
pub struct RefusedChatEdit(Box<UnreadableEdit>);

#[derive(Debug)]
struct UnreadableEdit {
    edit: ChatFileEdit,
    recovered: RecoveredContent,
}

impl RefusedChatEdit {
    /// The first recovery marker found in the edited model.
    #[must_use]
    pub const fn recovered(&self) -> &RecoveredContent {
        &self.0.recovered
    }

    /// Return the same candidate for correction before another admission attempt.
    #[must_use]
    pub fn into_editable(self) -> ChatFileEdit {
        self.0.edit
    }
}

impl ChatFile {
    /// Withdraw validation computations while the reviewed structure is unchanged.
    pub(crate) fn forget_validation_metadata(&mut self) {
        for line in self.lines_mut() {
            if let Line::Utterance(utterance) = line {
                utterance.forget_validation_metadata();
            }
        }
    }

    /// Release unrestricted model ownership with every runtime authority withdrawn.
    pub(crate) fn into_unadmitted(mut self) -> Self {
        for line in self.lines_mut() {
            if let Line::Utterance(utterance) = line {
                utterance.forget_edit_metadata();
            }
        }
        self
    }
}
