//! CHAT to model JSON: what `chatter to-json` runs for a CHAT file.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use crate::json::{JsonLayout, to_json};
use talkbank_model::validation::{FailureVerdict, ValidationFailure};
use talkbank_model::{
    ErrorCollector, InternalFailure, ParseError, ParseRefusal, PositionedDiagnostics,
    RecoveredContent, RuleSelection,
};

use super::admission::{ValidatedParseError, parse_validated_with_parser};
use talkbank_model::model::TranscriptName;

/// Convert one transcript to model JSON: the only CHAT-to-JSON route.
///
/// The transcript is parsed, admitted, aligned and validated under every
/// rule, then serialized. Public model JSON describes valid files only, so a
/// transcript that is not valid produces no JSON: the [`JsonRefusal`] says
/// why and carries every diagnostic reported for it, parse and validation
/// alike, ready for the diagnostics wire
/// ([`crate::diagnostics_wire::FileRecord`]).
///
/// `name` decides whether the rules comparing the transcript with its own
/// file name run (E531 above all). Content read from a file passes the name
/// derived from that path; [`TranscriptName::Anonymous`] is an explicit
/// choice for text with no file.
///
/// # Example
///
/// ```no_run
/// use talkbank_model::model::TranscriptName;
/// use talkbank_transform::{JsonLayout, chat_to_json};
///
/// let content = "@UTF8\n@Begin\n@End\n";
/// match chat_to_json(content, TranscriptName::Anonymous, JsonLayout::Pretty) {
///     Ok(json) => println!("{json}"),
///     Err(refusal) => eprintln!("{refusal}: {} diagnostics", refusal.diagnostics().len()),
/// }
/// ```
///
/// # Errors
///
/// [`JsonRefusal::Invalid`] for a transcript that is not valid CHAT, and
/// [`JsonRefusal::InternalFailure`] when the tool failed on it.
pub fn chat_to_json(
    content: &str,
    name: TranscriptName<'_>,
    layout: JsonLayout,
) -> Result<String, JsonRefusal> {
    let parser =
        talkbank_parser::TreeSitterParser::new().map_err(|error| JsonRefusal::InternalFailure {
            cause: InternalCause::ParserCreation(error.to_string()),
            diagnostics: Vec::new(),
        })?;
    // Every diagnostic of the attempt, in the order it was reported: the
    // admission forwards the parse diagnostics first, then validation's.
    let collected = ErrorCollector::new();
    let file =
        match parse_validated_with_parser(&parser, content, RuleSelection::new(), name, &collected)
        {
            Ok(file) => file,
            Err(refused) => return Err(JsonRefusal::of(refused, collected.into_vec(), content)),
        };
    to_json(&file, layout).map_err(|error| JsonRefusal::InternalFailure {
        cause: InternalCause::Serialization(error.to_string()),
        diagnostics: collected.into_vec(),
    })
}

/// Why a transcript produced no JSON, or model JSON produced no transcript.
/// Made by [`chat_to_json`] and [`JsonRefusal::of_validation_failure`].
#[derive(Debug, thiserror::Error)]
pub enum JsonRefusal {
    /// The transcript is not valid CHAT: it has parse or validation errors,
    /// each placed in the text it was reported against.
    #[error("the transcript is not valid CHAT")]
    Invalid(PositionedDiagnostics),
    /// The tool failed on this transcript; its validity is undetermined.
    #[error("{cause}")]
    InternalFailure {
        /// What failed.
        cause: InternalCause,
        /// Every diagnostic reported before the failure.
        diagnostics: Vec<ParseError>,
    },
}

/// What failed inside the tool when a conversion stopped without a verdict.
#[derive(Debug, thiserror::Error)]
pub enum InternalCause {
    /// The parser could not be created.
    #[error("parser creation failed: {0}")]
    ParserCreation(String),
    /// The parser reported an internal failure.
    #[error("{0}")]
    Parse(InternalFailure),
    /// The parser kept a line it could not read without reporting an error:
    /// a parser defect.
    #[error("the parser kept a line it could not read without an error: {0}")]
    UnreportedRecovery(RecoveredContent),
    /// Validation could not reach a verdict: an internal failure, or an
    /// utterance without parse provenance. The failure says which.
    #[error("{0}")]
    Validation(Box<ValidationFailure>),
    /// The valid model could not be serialized.
    #[error("JSON serialization failed: {0}")]
    Serialization(String),
}

/// The actual evidence going into conversion diagnostics. Parsed CHAT
/// carries the delivered batches and their source. A detached rejected
/// model already owns its complete batch.
enum ConversionDiagnostics<'source> {
    Authored {
        text: &'source str,
        emitted: Vec<ParseError>,
    },
    Detached,
}

impl JsonRefusal {
    /// Classify a failed admission of the transcript `content`, keeping every
    /// diagnostic reported for it.
    fn of(refused: ValidatedParseError, diagnostics: Vec<ParseError>, content: &str) -> Self {
        let cause = match refused {
            ValidatedParseError::Refused(ParseRefusal::ParseErrors(_)) => {
                return Self::Invalid(PositionedDiagnostics::project(diagnostics, content));
            }
            ValidatedParseError::Validation(failure) => {
                return Self::of_failure(
                    failure,
                    ConversionDiagnostics::Authored {
                        text: content,
                        emitted: diagnostics,
                    },
                );
            }
            ValidatedParseError::Refused(ParseRefusal::Internal(refusal)) => {
                InternalCause::Parse(refusal.into_parts().1)
            }
            ValidatedParseError::Refused(ParseRefusal::UnreportedRecovery(refused)) => {
                InternalCause::UnreportedRecovery(refused.into_recovery())
            }
        };
        Self::InternalFailure { cause, diagnostics }
    }

    /// Classify a model that failed validation (model JSON refused by
    /// `ValidChatFile::from_json`, for one), keeping its diagnostics.
    pub fn of_validation_failure(failure: ValidationFailure) -> Self {
        Self::of_failure(failure, ConversionDiagnostics::Detached)
    }

    /// Preserve the failure's verdict and retain the batch from the producer
    /// that owns it. Detached invalidity moves the model's original findings
    /// into the wire record without cloning them.
    fn of_failure(failure: ValidationFailure, evidence: ConversionDiagnostics<'_>) -> Self {
        match failure.verdict() {
            FailureVerdict::Invalid { .. } => Self::Invalid(match evidence {
                ConversionDiagnostics::Authored { text, emitted } => {
                    PositionedDiagnostics::project(emitted, text)
                }
                ConversionDiagnostics::Detached => {
                    PositionedDiagnostics::without_lines(failure.into_diagnostics())
                }
            }),
            FailureVerdict::Undetermined => {
                let diagnostics = match evidence {
                    ConversionDiagnostics::Authored { emitted, .. } => emitted,
                    ConversionDiagnostics::Detached => failure.diagnostics().to_vec(),
                };
                Self::InternalFailure {
                    cause: InternalCause::Validation(Box::new(failure)),
                    diagnostics,
                }
            }
        }
    }

    /// Every diagnostic reported for the transcript, parse and validation,
    /// in the order they were reported.
    pub fn diagnostics(&self) -> &[ParseError] {
        match self {
            Self::Invalid(diagnostics) => diagnostics,
            Self::InternalFailure { diagnostics, .. } => diagnostics,
        }
    }
}
