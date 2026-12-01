//! Shared immutable validation records with state-specific capabilities.

use super::state::ValidationFailureReason;
use crate::model::{OwnedTranscriptName, TranscriptName};
use crate::{ChatFile, ParseError, RuleSelection};
use std::sync::Arc;

/// Successful validation state, minted only by model validation.
#[derive(Debug, Clone)]
pub struct AcceptedValidation(());

impl AcceptedValidation {
    pub(super) const fn new() -> Self {
        Self(())
    }
}

/// Failed validation state retaining its intrinsic reason.
#[derive(Debug, Clone)]
pub struct RejectedValidation(ValidationFailureReason);

impl RejectedValidation {
    pub(super) const fn new(reason: ValidationFailureReason) -> Self {
        Self(reason)
    }
}

/// Immutable shared model, exact rules, transcript name and findings.
///
/// Private constructors associate the state with the model actually checked.
/// Cloning shares the complete record and never copies the AST.
#[derive(Debug, Clone)]
pub struct SharedValidationRecord<State>(Arc<SharedValidation<State>>);

#[derive(Debug)]
struct SharedValidation<State> {
    document: Arc<ChatFile>,
    rules: RuleSelection,
    name: OwnedTranscriptName,
    diagnostics: Vec<ParseError>,
    state: State,
}

/// Shared accepted-model evidence.
pub type SharedValidChatFile = SharedValidationRecord<AcceptedValidation>;
/// Shared rejected-model evidence, including incomplete and internal outcomes.
///
/// Guards: a shared rejection cannot mutate its retained checked model.
/// Kind: contract
/// Not a type: this downstream compiler control pins immutable document access against accidental API expansion.
/// State: an isolated function is compiled with a shared rejection parameter and no runtime resource.
/// Concurrency: none, the compiler checks one caller.
///
/// ```compile_fail,E0596
/// fn edit(rejected: talkbank_model::validation::SharedValidationFailure) {
///     rejected.document().lines_mut().clear();
/// }
/// ```
///
/// Guards: rejected shared evidence cannot authorize an accepted-model consumer.
/// Kind: contract
/// Not a type: this compiler control protects the accepted and rejected state distinction across the shared generic implementation.
/// State: an isolated caller supplies rejection evidence to an accepted-only function.
/// Concurrency: none, compilation uses no shared resources.
///
/// ```compile_fail,E0308
/// use talkbank_model::validation::{SharedValidChatFile, SharedValidationFailure};
/// fn accepted(_: SharedValidChatFile) {}
/// fn forge(rejected: SharedValidationFailure) { accepted(rejected); }
/// ```
pub type SharedValidationFailure = SharedValidationRecord<RejectedValidation>;

impl<State> SharedValidationRecord<State> {
    pub(super) fn new(
        document: ChatFile,
        rules: RuleSelection,
        name: OwnedTranscriptName,
        diagnostics: Vec<ParseError>,
        state: State,
    ) -> Self {
        Self(Arc::new(SharedValidation {
            document: Arc::new(document),
            rules,
            name,
            diagnostics,
            state,
        }))
    }

    /// Borrow the same immutable model checked by validation.
    #[must_use]
    pub fn document(&self) -> &ChatFile {
        &self.0.document
    }
    /// Share the model without copying it or granting mutable record access.
    #[must_use]
    pub fn shared_document(&self) -> Arc<ChatFile> {
        Arc::clone(&self.0.document)
    }
    /// The rules validation ran (alignment is always checked).
    #[must_use]
    pub fn rules(&self) -> RuleSelection {
        self.0.rules
    }
    /// Name used by source-name-dependent validation.
    #[must_use]
    pub fn name(&self) -> TranscriptName<'_> {
        self.0.name.borrow()
    }
    /// Complete findings retained by this outcome.
    #[must_use]
    pub fn diagnostics(&self) -> &[ParseError] {
        &self.0.diagnostics
    }
}

impl SharedValidationFailure {
    /// The tool failed before it could determine input validity.
    #[must_use]
    pub fn has_internal_failure(&self) -> bool {
        self.0.state.0 == ValidationFailureReason::InternalFailure
    }
    /// Unknown or recovered provenance prevented complete checking.
    #[must_use]
    pub fn has_incomplete_parse(&self) -> bool {
        self.0.state.0 == ValidationFailureReason::IncompleteParse
    }
}
