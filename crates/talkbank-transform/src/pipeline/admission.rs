//! The admission `chatter to-json` runs for a CHAT file: one complete
//! parse, its diagnostics forwarded, then alignment and validation, with no
//! route that returns an unchecked model.
//!
//! The library entry points built on it for other callers (source-bound
//! admission, sanitization, the writers' proof) live in `validated.rs`.

use talkbank_model::ErrorSink;
use talkbank_model::RuleSelection;
use talkbank_model::model::TranscriptName;
use talkbank_model::validation::{ValidChatFile, ValidationFailure};
use talkbank_model::{
    DocumentParser, ErrorFreeChatFile, ParseRefusal, SourceChatFile, SourceParseAttempt,
};

/// A failed source-to-valid-model transition retains every model that was built.
///
/// Its two phases are the two admissions a source passes: the parse
/// ([`ParseRefusal`], retained from the producing source admission) and the model ([`ValidationFailure`]).
#[derive(Debug, thiserror::Error)]
pub enum ValidatedParseError {
    /// The parse was refused: an internal failure, parse errors (an
    /// unbuildable parse included) or a parser defect. The refusal retains
    /// the parser's product.
    #[error(transparent)]
    Refused(#[from] ParseRefusal),
    /// Model admission failed. The retained evidence distinguishes an internal
    /// failure from invalidity or incomplete parse provenance.
    #[error(transparent)]
    Validation(#[from] ValidationFailure),
}

/// Parse a complete source document and require the requested model checks to pass.
/// Unlike optional-validation APIs, this function cannot return unchecked output.
/// All parse diagnostics are forwarded before model validation starts.
///
/// # Errors
/// The producer refused parsing or the model failed validation.
pub fn parse_validated_with_parser(
    parser: &impl DocumentParser,
    content: &str,
    rules: RuleSelection,
    name: TranscriptName<'_>,
    errors: &impl ErrorSink,
) -> Result<ValidChatFile, ValidatedParseError> {
    admit_source(
        SourceParseAttempt::parse(parser, content),
        rules,
        name,
        errors,
    )
}

/// One admission boundary for every complete parse attempt, before severity
/// filtering or model validation can discard producer-failure evidence.
pub(super) fn admit_source(
    parsed: SourceParseAttempt,
    rules: RuleSelection,
    name: TranscriptName<'_>,
    errors: &impl ErrorSink,
) -> Result<ValidChatFile, ValidatedParseError> {
    Ok(admit_error_free(parsed, errors)?
        .align()
        .validate(rules, errors, name)?)
}

/// Forward every parse diagnostic, then admit the parse through the model's
/// one error-free check.
pub(super) fn admit_error_free(
    parsed: SourceParseAttempt,
    errors: &impl ErrorSink,
) -> Result<ErrorFreeChatFile<SourceChatFile>, ParseRefusal> {
    parsed.admit_reported(errors).map_err(ParseRefusal::from)
}
