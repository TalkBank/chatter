//! The admission `chatter to-json` runs for a CHAT file: one complete
//! parse, its diagnostics forwarded, then alignment and validation, with no
//! route that returns an unchecked model; its refusal type; and the
//! error-free admission step every route shares.
//!
//! The sequence itself is the source-bound owner's (`validated.rs`):
//! [`parse_validated_with_parser`] runs it and releases only the model.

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
/// The one admission sequence every source-bound route runs: parse
/// ([`super::parse_source_with_parser`]), error-free admission
/// ([`super::ParsedSourceChat::admit_error_free`]), then alignment and
/// validation under `rules` ([`super::SourceChat::admit`]'s sequence). Only
/// the model is released, since the rules are the caller's.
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
    Ok(super::parse_source_with_parser(parser, content)
        .admit_error_free(errors)?
        .admit_with_rules(rules, name, errors)?
        .into_valid_file())
}

/// Forward every parse diagnostic, then admit the parse through the model's
/// one error-free check.
pub(super) fn admit_error_free(
    parsed: SourceParseAttempt,
    errors: &impl ErrorSink,
) -> Result<ErrorFreeChatFile<SourceChatFile>, ParseRefusal> {
    parsed.admit_reported(errors).map_err(ParseRefusal::from)
}
