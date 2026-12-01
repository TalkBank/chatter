//! Build a mutable CHAT file from a structured transcript description.
//!
//! Given participants, optional media, and utterances as pre-formatted CHAT
//! main-tier text (a [`TranscriptDescription`]), assemble a [`ChatFile`] AST:
//! synthesize the header block, parse each utterance through the tree-sitter
//! parser (so the result is real, parsed model structure, never hand-built
//! scaffolding), and close with `@End`.
//!
//! This is the general CHAT-generation entry point for any converter (the
//! MICASE/SBCSAE converters, external tools). It has NO ML, audio, network, or
//! fleet dependency. The batchalign ASR path (timed word tokens, retrace runs,
//! `%wor`, and the JSON/PyO3 bridge) is a downstream layer on top of this and
//! is not part of the general builder.

mod headers;
mod parser;
mod schema;
mod utterances;

#[cfg(test)]
mod tests;

use talkbank_model::model::{ChatFile, Header, Line};

pub use schema::{ParticipantDesc, StatedCorpus, TranscriptDescription, UtteranceDesc};

use headers::build_header_lines;
use parser::BuildChatContext;
use utterances::build_utterance_lines;

/// Failure assembling a CHAT file from a [`TranscriptDescription`].
#[derive(Debug, thiserror::Error)]
pub enum BuildChatError {
    /// A downstream step (parser creation, the `@Media` type, a per-utterance
    /// language or parse, the participant join) failed.
    #[error("failed to build CHAT: {0}")]
    Build(String),
    /// The supplied media name cannot be written to an `@Media` header and
    /// read back unchanged.
    #[error("invalid @Media filename: {0}")]
    MediaFilename(#[from] talkbank_model::model::MediaFilenameError),
}

/// Build a mutable CHAT model from a typed transcript description.
/// Run `validate_construction` to obtain validation evidence.
///
/// Returns [`BuildChatError`] if an utterance or header value cannot be
/// parsed into the model.
pub fn build_chat(desc: &TranscriptDescription) -> Result<ChatFile, BuildChatError> {
    let context = BuildChatContext::new(desc)?;
    let mut lines = build_header_lines(&context);
    lines.extend(build_utterance_lines(&context).map_err(BuildChatError::Build)?);
    lines.push(Line::header(
        talkbank_model::Location::Unlocated,
        Header::End,
    ));

    // An inconsistent declaration/ID join is a fault in the description.
    // Report it before returning the assembled mutable model.
    let join_errors = talkbank_model::errors::ErrorCollector::new();
    talkbank_model::model::participant::join::report_participant_diagnostics(&lines, &join_errors);
    if join_errors.has_errors() {
        return Err(BuildChatError::Build(
            join_errors
                .to_vec()
                .iter()
                .map(|e| format!("{} {}", e.code.as_str(), e.message))
                .collect::<Vec<_>>()
                .join("; "),
        ));
    }

    Ok(ChatFile::new(lines))
}
