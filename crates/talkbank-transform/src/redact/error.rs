//! Domain error type for sanitization failures.

use thiserror::Error;

/// Errors that can arise while sanitizing a [`ChatFile`](talkbank_model::ChatFile).
///
/// Raw unparsed morphology cannot be safely sanitized as parsed lexical data.
#[derive(Debug, Error)]
pub enum RedactError {
    /// A replacement comment must remain plain text without structural bytes.
    #[error("invalid comment replacement: {0}")]
    CommentReplacement(#[from] talkbank_model::InvalidBulletText),
    /// The replacement text must satisfy the event-description grammar.
    #[error("invalid event replacement: {0}")]
    EventReplacement(#[from] talkbank_model::InvalidEventType),
    /// Recovery has no admitted freecode payload to sanitize safely.
    #[error("cannot sanitize an unparsed freecode; repair its syntax first")]
    UnparsedFreecode,
    /// Recovery has no admitted postcode payload to preserve safely.
    #[error("cannot sanitize an unparsed postcode; repair its syntax first")]
    UnparsedPostcode,
    /// A line no parser could admit has no content to sanitize safely.
    #[error("cannot sanitize a line that could not be read; repair its syntax first")]
    UnreadableLine,
    /// Unattached annotation source has no safely admitted payload.
    #[error("cannot sanitize an annotation without a host; repair its syntax first")]
    OrphanAnnotation,
    /// A main-tier stretch no parser could read may hold a name, and has no
    /// word boundaries to redact by.
    #[error("cannot sanitize unreadable main-tier content; repair its syntax first")]
    UnreadableContent,
    /// Rejected ID syntax has no safely accessible demographic fields.
    #[error("cannot sanitize an unparsed ID header; repair its syntax first")]
    UnparsedID,
    /// Rejected participant syntax may contain names with no safe field boundaries.
    #[error("cannot sanitize an unparsed participant header; repair its syntax first")]
    UnparsedParticipants,
    /// Morphology could not be parsed, so its lexical fields are unknown.
    #[error("cannot sanitize unparsed morphology; repair or regenerate the MOR tier first")]
    UnparsedMorphology,
    /// Grammar recovery contains raw text whose lexical fields are unknown.
    #[error("cannot sanitize unparsed grammar; repair or regenerate the GRA tier first")]
    UnparsedGrammar,
}

/// Refusal before source-bound sanitization can produce output.
#[derive(Debug, Error)]
pub enum SourceSanitizationError {
    /// A producer fault is distinct from malformed CHAT.
    #[error(transparent)]
    Internal(#[from] talkbank_model::InternalFailure),
    /// The source has parse errors (an unbuildable parse included); they are
    /// forwarded to the caller's sink. A sanitized copy is written only from
    /// an error-free source.
    #[error("the source has parse errors and must be fixed first")]
    ParseErrors,
    /// The parser kept a line it could not read without reporting an error.
    #[error("the parser kept a line it could not read without an error: {0}")]
    UnreportedRecovery(talkbank_model::RecoveredContent),
    /// The unedited serialization lost or reordered source content.
    #[error("cannot sanitize a partial source model: {0}")]
    DroppedContent(#[from] crate::DroppedContent),
    /// Source survived, but its lexical fields cannot be safely redacted.
    #[error(transparent)]
    Redaction(#[from] RedactError),
    /// The source is not a valid transcript: a sanitized copy is a
    /// transcript, so it is made only from a valid one. Its diagnostics were
    /// reported to the caller's sink.
    #[error("the source is not a valid transcript: {0}")]
    Invalid(Box<talkbank_model::validation::ValidationFailure>),
    /// Redaction produced a model that does not validate, so there is
    /// nothing to write. Its diagnostics were reported to the caller's sink.
    #[error("the sanitized transcript is not valid: {0}")]
    InvalidResult(Box<talkbank_model::validation::ValidationFailure>),
}
