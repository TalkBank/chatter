//! Error types and conversions for this subsystem.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

/// Errors that can occur in pipeline functions
#[derive(Debug)]
pub enum PipelineError {
    /// A speaker rewrite cannot establish readable participant identity headers.
    SpeakerRewrite(crate::SpeakerRewriteError),
    /// The tool failed without establishing CHAT validity.
    InternalFailure(talkbank_model::InternalFailure),
    /// I/O error (file reading/writing)
    Io(std::io::Error),
    /// Failed to create parser
    ParserCreation(String),
    /// Parse errors
    Parse(talkbank_model::ParseErrors),
    /// Validation errors
    Validation(Vec<talkbank_model::ParseError>),
    /// Recovered or unknown parse provenance prevented complete validation.
    IncompleteValidation(Box<talkbank_model::validation::ValidationFailure>),
    /// JSON serialization error
    JsonSerialization(String),
    /// Writing the serialized model over its source would DROP part of it.
    ///
    /// Distinct from [`PipelineError::Parse`] and
    /// [`PipelineError::Validation`] on purpose: the source may be perfectly
    /// valid CHAT and still round-trip lossily, and a caller that only
    /// refuses on invalidity will write the loss. See
    /// [`crate::Rewrite`].
    DroppedContent(super::rewrite::DroppedContent),
    /// The parser kept a line it could not read without reporting an error:
    /// a defect of the parser, not a fact about the CHAT.
    UnreportedRecovery(talkbank_model::RecoveredContent),
}

impl std::fmt::Display for PipelineError {
    /// Render a concise pipeline error summary.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PipelineError::SpeakerRewrite(reason) => write!(f, "{reason}"),
            PipelineError::InternalFailure(failure) => write!(f, "{failure}"),
            PipelineError::Io(err) => write!(f, "I/O error: {}", err),
            PipelineError::ParserCreation(msg) => write!(f, "Parser creation failed: {}", msg),
            PipelineError::Parse(errors) => write!(f, "Parse errors: {}", errors),
            PipelineError::Validation(errors) => {
                write!(f, "Validation failed with {} errors", errors.len())
            }
            PipelineError::IncompleteValidation(failure) => write!(f, "{failure}"),
            PipelineError::JsonSerialization(msg) => {
                write!(f, "JSON serialization failed: {}", msg)
            }
            PipelineError::DroppedContent(dropped) => write!(f, "{dropped}"),
            PipelineError::UnreportedRecovery(recovered) => {
                write!(
                    f,
                    "the parser kept a line it could not read without an error: {recovered}"
                )
            }
        }
    }
}

impl std::error::Error for PipelineError {}

impl PipelineError {
    /// The located diagnostics this failure carries, or `None` for a failure
    /// that has none (an I/O error, a parser that could not be created, a
    /// serialization failure, dropped content). The one place that knows
    /// which variants carry diagnostics, so no reporter can forget one: the
    /// CLI's renderer and speaker identification's recorded codes both read
    /// it, and each used to keep its own partial list.
    pub fn diagnostics(&self) -> Option<&[talkbank_model::ParseError]> {
        match self {
            PipelineError::InternalFailure(failure) => Some(failure.diagnostics()),
            PipelineError::Parse(errors) => Some(&errors.errors),
            PipelineError::Validation(errors) => Some(errors),
            PipelineError::IncompleteValidation(failure) => Some(failure.diagnostics()),
            PipelineError::SpeakerRewrite(_)
            | PipelineError::Io(_)
            | PipelineError::ParserCreation(_)
            | PipelineError::JsonSerialization(_)
            | PipelineError::DroppedContent(_)
            | PipelineError::UnreportedRecovery(_) => None,
        }
    }
}

impl From<talkbank_model::ParseRefusal> for PipelineError {
    /// A refused error-free admission: an internal failure, the parse errors
    /// (an unbuildable parse included), or a parser defect.
    ///
    /// No diagnostic is re-examined here. Only `ErrorFreeChatFile::admit`
    /// makes a refusal, and it classifies an internal failure before it
    /// looks at severity, so a `ParseErrors` refusal holds none.
    fn from(refusal: talkbank_model::ParseRefusal) -> Self {
        use talkbank_model::ParseRefusal;

        match refusal {
            ParseRefusal::Internal(refusal) => Self::InternalFailure(refusal.into_parts().1),
            // The summary keeps the diagnostics and drops the model, so move
            // them out of the product rather than copy them.
            ParseRefusal::ParseErrors(refused) => match *refused.into_product() {
                talkbank_model::ParseProduct::Built { diagnostics, .. }
                | talkbank_model::ParseProduct::Unbuildable { diagnostics } => {
                    Self::Parse(talkbank_model::ParseErrors::from(diagnostics))
                }
            },
            ParseRefusal::UnreportedRecovery(refused) => {
                Self::UnreportedRecovery(refused.into_recovery())
            }
        }
    }
}

impl From<std::io::Error> for PipelineError {
    /// Convert filesystem I/O errors into pipeline errors.
    fn from(err: std::io::Error) -> Self {
        PipelineError::Io(err)
    }
}

impl From<super::admission::ValidatedParseError> for PipelineError {
    /// Consume source-admission failure without conflating invalidity,
    /// incomplete provenance or a failed tool attempt. This error-summary
    /// conversion discards the parse product; incomplete model admission retains
    /// its rejected document, policy and transcript name.
    fn from(error: super::admission::ValidatedParseError) -> Self {
        use super::admission::ValidatedParseError;

        match error {
            ValidatedParseError::Refused(refusal) => Self::from(refusal),
            ValidatedParseError::Validation(failure) => Self::from(failure),
        }
    }
}

impl From<talkbank_model::validation::ValidationFailure> for PipelineError {
    /// A model that failed validation: a transform's result
    /// (`ErrorFreeDocument::validate_successor`) or a parsed source. An
    /// internal failure and incomplete provenance stay distinct from
    /// invalidity.
    fn from(failure: talkbank_model::validation::ValidationFailure) -> Self {
        match failure.into_internal_failure() {
            Ok(internal) => Self::InternalFailure(internal),
            Err(failure) if failure.has_incomplete_parse() => {
                Self::IncompleteValidation(Box::new(failure))
            }
            Err(failure) => Self::Validation(failure.into_diagnostics()),
        }
    }
}

impl From<crate::SpeakerRewriteError> for PipelineError {
    fn from(reason: crate::SpeakerRewriteError) -> Self {
        Self::SpeakerRewrite(reason)
    }
}
