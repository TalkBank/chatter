//! Shared error-free parse admission retaining either model-validation outcome.

use std::sync::Arc;

use super::{ErrorFreeChatFile, ValidationAttempt};
use crate::validation::{
    AcceptedValidation, RejectedValidation, SharedValidChatFile, SharedValidationFailure,
    SharedValidationRecord, ValidChatFile, ValidationFailure,
};
use crate::{ChatFile, ParseError};

/// Parse warnings share payload only when the admitted batch is nonempty.
#[derive(Debug, Clone)]
enum SharedWarnings {
    Empty,
    Present(Arc<Vec<ParseError>>),
}

impl SharedWarnings {
    fn new(warnings: Vec<ParseError>) -> Self {
        if warnings.is_empty() {
            Self::Empty
        } else {
            Self::Present(Arc::new(warnings))
        }
    }

    fn diagnostics(&self) -> &[ParseError] {
        match self {
            Self::Empty => &[],
            Self::Present(warnings) => warnings,
        }
    }
}

/// Shared immutable parse proof, original warnings and completed validation record.
/// Only a consuming transition from an error-free validation owner constructs it.
#[derive(Debug, Clone)]
pub struct SharedParsedChatFile<State> {
    validation: SharedValidationRecord<State>,
    warnings: SharedWarnings,
}

impl<State> SharedParsedChatFile<State> {
    /// The same model checked by both admission phases.
    #[must_use]
    pub fn document(&self) -> &ChatFile {
        self.validation.document()
    }

    /// Original parse warnings, retained independently of model findings.
    #[must_use]
    pub fn warnings(&self) -> &[ParseError] {
        self.warnings.diagnostics()
    }

    /// Full model-validation record with its state-restricted capabilities.
    #[must_use]
    pub const fn validation(&self) -> &SharedValidationRecord<State> {
        &self.validation
    }
}

impl ErrorFreeChatFile<ValidChatFile> {
    /// Share accepted validation while retaining parse admission and warnings.
    #[must_use]
    pub fn into_shared(self) -> SharedParsedChatFile<AcceptedValidation> {
        SharedParsedChatFile {
            validation: self.document.into_shared(),
            warnings: SharedWarnings::new(self.warnings),
        }
    }
}

impl ErrorFreeChatFile<ValidationFailure> {
    /// Share rejected validation without discarding its error-free parse proof.
    #[must_use]
    pub fn into_shared(self) -> SharedParsedChatFile<RejectedValidation> {
        SharedParsedChatFile {
            validation: self.document.into_shared(),
            warnings: SharedWarnings::new(self.warnings),
        }
    }
}

/// Either completed model outcome retains the writer's separate parse capability.
#[derive(Debug, Clone)]
pub enum SharedParsedValidation {
    /// Full model validity was admitted.
    Accepted(SharedParsedChatFile<AcceptedValidation>),
    /// Model validation failed while parse admission remains intact.
    Rejected(SharedParsedChatFile<RejectedValidation>),
}

impl SharedParsedValidation {
    /// Borrow the exact immutable model in either completed state.
    #[must_use]
    pub fn document(&self) -> &ChatFile {
        match self {
            Self::Accepted(file) => file.document(),
            Self::Rejected(file) => file.document(),
        }
    }

    /// Inspect the original model-validation state without reconstructing it.
    pub const fn validation_result(
        &self,
    ) -> Result<&SharedValidChatFile, &SharedValidationFailure> {
        match self {
            Self::Accepted(file) => Ok(file.validation()),
            Self::Rejected(file) => Err(file.validation()),
        }
    }

    /// Model findings retained with their owning record.
    #[must_use]
    pub fn validation_diagnostics(&self) -> &[ParseError] {
        match self.validation_result() {
            Ok(valid) => valid.diagnostics(),
            Err(rejected) => rejected.diagnostics(),
        }
    }

    /// Original parse warnings without cloning their payload.
    #[must_use]
    pub fn warnings(&self) -> &[ParseError] {
        match self {
            Self::Accepted(file) => file.warnings(),
            Self::Rejected(file) => file.warnings(),
        }
    }

    /// Share the model already retained by this complete owner.
    #[must_use]
    pub fn shared_document(&self) -> Arc<ChatFile> {
        match self.validation_result() {
            Ok(valid) => valid.shared_document(),
            Err(rejected) => rejected.shared_document(),
        }
    }
}

impl ErrorFreeChatFile<ValidationAttempt> {
    /// Move either completed outcome into shared ownership without parsing or checking again.
    #[must_use]
    pub fn into_shared(self) -> SharedParsedValidation {
        match self.into_validation_result() {
            Ok(valid) => SharedParsedValidation::Accepted(valid.into_shared()),
            Err(rejected) => SharedParsedValidation::Rejected(rejected.into_shared()),
        }
    }
}
