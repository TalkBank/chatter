//! Async validation runtime orchestration for integration with async runtimes.
//!
//! Validation is inherently CPU-bound (parsing, tree traversal, checks), not I/O-bound.
//! These entry points allow running validation on async runtimes like Tokio by:
//! - Offloading to blocking thread pools (tokio::task::spawn_blocking)
//! - Reusing async-compatible error sinks from the core error subsystem
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//!
//! Enable the crate's `async` feature and call these functions from a Tokio
//! runtime. Complete validation returns [`crate::validation::ValidChatFile`];
//! selecting individual rules reports findings without producing that proof.
//!
//! # Example with a caller-supplied document
//!
//! Guards: the async collection recipe compiles through opaque input transfer and an owned channel sink.
//! Kind: contract
//! Not a type: this independent downstream example checks that the documented source-to-task call and diagnostic collection recipe remains expressible through the public API.
//! State: the compiler builds an async function without running a task or opening a channel.
//! Concurrency: none, the example is compile-only.
//!
//! ```no_run
//! use talkbank_model::{AsyncChannelErrorSink, ChatFile, ParseError};
//! use talkbank_model::model::OwnedTranscriptName;
//! use talkbank_model::validation::{AsyncValidationError, ValidChatFile, validate_async};
//!
//! async fn validate_document(
//!     file: ChatFile,
//! ) -> (Result<ValidChatFile, AsyncValidationError>, Vec<ParseError>) {
//!     let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
//!
//!     // The task owns the sink. Its sender is dropped when the task completes.
//!     let result = validate_async(
//!         file.into(), AsyncChannelErrorSink::new(sender), OwnedTranscriptName::Anonymous,
//!     ).await;
//!
//!     // Retain even partial findings if the result reports a task failure.
//!     let mut diagnostics = Vec::new();
//!     while let Some(diagnostic) = receiver.recv().await {
//!         diagnostics.push(diagnostic);
//!     }
//!     (result, diagnostics)
//! }
//! # fn main() {}
//! ```

use crate::ErrorSink;
use crate::model::ChatFile;
use crate::validation::RuleSelection;

/// An owned model held unchanged until its blocking-validation operation.
/// Construct it from a raw model or consume an immutable parse owner with `into()`.
/// It exposes no model access, mutation or release operation. The async operations
/// validate the model and retain model findings; input parse-warning ownership is
/// consumed by a parse-owner transfer.
///
/// Guards: transferred validation input cannot release a mutable source model.
/// Kind: contract
/// Not a type: this downstream compiler control pins the opaque payload boundary against future public extraction APIs.
/// State: a downstream function compiles with an input parameter and no actual runtime.
/// Concurrency: none, this control compiles without spawning a task.
///
/// ```compile_fail,E0599
/// fn mutate(input: talkbank_model::validation::ValidationInput) {
///     let _ = input.into_document();
/// }
/// ```
#[derive(Debug)]
pub struct ValidationInput(ChatFile);

impl From<ChatFile> for ValidationInput {
    fn from(file: ChatFile) -> Self {
        Self(file)
    }
}

/// Async wrapper errors emitted by validation task orchestration.
#[cfg(feature = "async")]
#[derive(Debug, thiserror::Error)]
pub enum AsyncValidationError {
    /// The Tokio blocking task failed to join successfully.
    #[error("failed to join async validation task: {0}")]
    Join(#[from] tokio::task::JoinError),
    /// Model validation refused the document.
    #[error(transparent)]
    Validation(#[from] crate::validation::ValidationFailure),
}

/// Validate a `ChatFile` on Tokio's blocking pool and await completion.
///
/// Since validation is CPU-bound, this runs the validation on a blocking thread
/// to avoid blocking the async runtime's event loop.
///
/// # Parameters
///
/// * `file` - Opaque `ValidationInput` consumed by the blocking task
/// * `errors` - Owned error sink (`ErrorSink + Send + 'static`); no `Clone` bound
/// * `name` - The transcript's name, for the rules about it (`@Media`)
///
/// # Returns
///
/// A `ValidChatFile` after complete validation succeeds. Semantic refusal is
/// [`AsyncValidationError::Validation`]; task failure is [`AsyncValidationError::Join`].
///
/// # Example
///
/// Guards: the named validation recipe transfers its model and owned filename through the public async boundary.
/// Kind: contract
/// Not a type: the separately compiled documentation program detects source-level drift in the intended named-input recipe and its public error conversions.
/// State: the compiler checks an async function with model and name values, without executing Tokio.
/// Concurrency: none, this documented recipe is compiled without spawning tasks.
///
/// ```no_run
/// use talkbank_model::{ChatFile, ErrorCollector};
/// use talkbank_model::model::{OwnedFileStem, OwnedTranscriptName};
/// use talkbank_model::validation::{ValidChatFile, validate_async};
///
/// async fn validate_named(file: ChatFile) -> Result<ValidChatFile, Box<dyn std::error::Error>> {
///     let errors = ErrorCollector::new();
///     let name = OwnedTranscriptName::Named(OwnedFileStem::new("sample")?);
///     Ok(validate_async(file.into(), errors, name).await?)
/// }
/// # fn main() {}
/// ```
#[cfg(feature = "async")]
pub async fn validate_async<S>(
    file: ValidationInput,
    errors: S,
    name: crate::model::OwnedTranscriptName,
) -> Result<crate::validation::ValidChatFile, AsyncValidationError>
where
    S: ErrorSink + Send + 'static,
{
    let ValidationInput(file) = file;
    tokio::task::spawn_blocking(move || {
        file.validate_construction(RuleSelection::new(), &errors, name.borrow())
    })
    .await
    .map_err(AsyncValidationError::from)?
    .map_err(AsyncValidationError::from)
}

/// Validate a `ChatFile` asynchronously with a custom `RuleSelection`.
///
/// This variant mirrors `validate_async` but runs an explicit rule selection
/// rather than the default one.
///
/// # Parameters
///
/// * `file` - Opaque `ValidationInput` consumed by the blocking task
/// * `rules` - Which validation rules to run
/// * `errors` - Error sink for collecting validation errors (must be Send + 'static)
/// * `name` - The transcript's name, for the rules about it (`@Media`)
///
/// # Returns
///
/// Successful task completion, not proof that the document is valid. Selected
/// rules can report findings through `errors` while this function returns `Ok(())`.
/// Use [`validate_async`] when a complete `ValidChatFile` proof is required.
///
/// # Example
///
/// Guards: the selected-rule recipe compiles its owned sink and task-completion result without claiming model validity.
/// Kind: contract
/// Not a type: this independent program checks the documented custom-rule call shape and channel receive loop against the public async API.
/// State: the compiler builds the function while leaving its model, channel and runtime unexecuted.
/// Concurrency: none, no blocking work starts in a compile-only example.
///
/// ```no_run
/// use talkbank_model::{AsyncChannelErrorSink, ChatFile, ParseError};
/// use talkbank_model::model::OwnedTranscriptName;
/// use talkbank_model::validation::{validate_with_rules_async, RuleSelection};
/// use talkbank_model::validation::AsyncValidationError;
///
/// async fn collect_strict_linker_findings(
///     file: ChatFile,
/// ) -> (Result<(), AsyncValidationError>, Vec<ParseError>) {
///     let rules = RuleSelection::new().with_strict_linkers();
///     let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
///
///     let result = validate_with_rules_async(
///         file.into(), rules, AsyncChannelErrorSink::new(sender), OwnedTranscriptName::Anonymous,
///     ).await;
///     let mut diagnostics = Vec::new();
///     while let Some(diagnostic) = receiver.recv().await {
///         diagnostics.push(diagnostic);
///     }
///     (result, diagnostics)
/// }
/// # fn main() {}
/// ```
#[cfg(feature = "async")]
pub async fn validate_with_rules_async<S>(
    file: ValidationInput,
    rules: RuleSelection,
    errors: S,
    name: crate::model::OwnedTranscriptName,
) -> Result<(), AsyncValidationError>
where
    S: ErrorSink + Send + 'static,
{
    let ValidationInput(file) = file;
    tokio::task::spawn_blocking(move || {
        let mut file = file;
        file.report(
            crate::validation::ReportCoverage::new(
                rules,
                crate::validation::AlignmentValidation::Structure,
            ),
            &errors,
            name.borrow(),
        )
    })
    .await
    .map_err(AsyncValidationError::from)
}
