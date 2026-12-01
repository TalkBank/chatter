//! Model validation retains either immutable outcome with its parse owner.

use std::borrow::Borrow;

use super::ErrorFreeChatFile;
use crate::validation::{AlignedChatFile, ValidChatFile, ValidationFailure};
use crate::{ChatFile, ErrorSink, RuleSelection, model::TranscriptName};

/// A completed model-validation attempt retaining its accepted or rejected owner.
///
/// Parse admission and input warnings remain with the enclosing error-free owner.
/// Model validity is available only through the successful result variant.
#[derive(Debug)]
pub struct ValidationAttempt(Result<ValidChatFile, ValidationFailure>);

impl Borrow<ChatFile> for ValidationAttempt {
    fn borrow(&self) -> &ChatFile {
        match &self.0 {
            Ok(accepted) => accepted.document(),
            Err(rejected) => rejected.document(),
        }
    }
}

impl ErrorFreeChatFile<AlignedChatFile> {
    /// Consume the aligned model through validation while retaining either
    /// outcome. This permits diagnostic inspection without releasing a raw
    /// mutable model; both outcomes hold the aligned model.
    pub fn observe_validation(
        self,
        rules: RuleSelection,
        errors: &impl ErrorSink,
        name: TranscriptName<'_>,
    ) -> ErrorFreeChatFile<ValidationAttempt> {
        ErrorFreeChatFile {
            document: ValidationAttempt(self.document.validate(rules, errors, name)),
            warnings: self.warnings,
        }
    }
}

impl ErrorFreeChatFile<ValidationAttempt> {
    /// Inspect the exact completed validation record without repeating checks.
    pub const fn validation_result(&self) -> Result<&ValidChatFile, &ValidationFailure> {
        self.document.0.as_ref()
    }

    /// Model findings retained by this completed attempt, excluding input parse warnings.
    #[must_use]
    pub fn validation_diagnostics(&self) -> &[crate::ParseError] {
        match self.validation_result() {
            Ok(accepted) => accepted.diagnostics(),
            Err(rejected) => rejected.diagnostics(),
        }
    }

    /// Retain parse admission and warnings on both branches of model validation.
    pub fn into_validation_result(
        self,
    ) -> Result<ErrorFreeChatFile<ValidChatFile>, ErrorFreeChatFile<ValidationFailure>> {
        match self.document.0 {
            Ok(document) => Ok(ErrorFreeChatFile {
                document,
                warnings: self.warnings,
            }),
            Err(document) => Err(ErrorFreeChatFile {
                document,
                warnings: self.warnings,
            }),
        }
    }
}

impl ErrorFreeChatFile<ValidationFailure> {
    /// The rejected validation record, retaining model, policy, name and findings.
    #[must_use]
    pub const fn validation_failure(&self) -> &ValidationFailure {
        &self.document
    }

    /// Release the completed refusal with its original parse warnings.
    #[must_use]
    pub fn into_validation_failure(self) -> (ValidationFailure, Vec<crate::ParseError>) {
        (self.document, self.warnings)
    }
}
