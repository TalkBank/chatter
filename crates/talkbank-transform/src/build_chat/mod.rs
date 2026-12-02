//! Build a mutable CHAT file from a structured transcript description.
//!
//! Given participants, optional media, and a body of utterances and comments
//! (a [`TranscriptDescription`]), assemble a [`ChatFile`] AST: synthesize the
//! header block, build each body item in order, and close with `@End`. An
//! utterance's main tier is CHAT text, read by the tree-sitter fragment
//! parser, or model nodes ([`TypedMainTier`]), which a converter builds with
//! the model's admitting constructors so that no CHAT text exists before the
//! writer serializes the model. Either way the result is a mutable model that
//! `validate_construction` admits by the same full validation as parsed
//! input.
//!
//! This is the general CHAT-generation entry point for any converter or
//! external tool. It has NO ML, audio, network, or fleet dependency. An ASR
//! path (timed word tokens, retrace runs, `%wor`) is a downstream layer on
//! top of this and is not part of the general builder.

mod headers;
mod parser;
mod schema;
mod utterances;

#[cfg(test)]
mod tests;

use talkbank_model::model::{ChatFile, Header, LanguageCode, Line};
use talkbank_model::validation::MainTierSpeaker;

pub use schema::{
    BodyItem, MainTierInput, ParticipantDesc, StatedCorpus, TranscriptDescription, TypedMainTier,
    UtteranceDesc,
};

use headers::build_header_lines;
use parser::BuildChatContext;
use utterances::build_body_lines;

/// Failure assembling a CHAT file from a [`TranscriptDescription`].
#[derive(Debug, thiserror::Error)]
pub enum BuildChatError {
    /// A file-level step (parser creation, the `@Media` type, the
    /// participant join) failed.
    #[error("failed to build CHAT: {0}")]
    Build(String),
    /// The supplied media name cannot be written to an `@Media` header and
    /// read back unchanged.
    #[error("invalid @Media filename: {0}")]
    MediaFilename(#[from] talkbank_model::model::MediaFilenameError),
    /// One utterance of the body could not be built.
    #[error("utterance at body position {position} (speaker {}): {error}", speaker.as_code())]
    Utterance {
        /// Where the utterance is in [`TranscriptDescription::body`].
        position: BodyPosition,
        /// Its speaker, as described.
        speaker: MainTierSpeaker,
        /// Why it could not be built.
        error: UtteranceBuildError,
    },
}

/// An item's place in [`TranscriptDescription::body`], counting from 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BodyPosition(pub(crate) usize);

impl BodyPosition {
    /// The position as an index into the body.
    #[must_use]
    pub const fn get(self) -> usize {
        self.0
    }
}

impl std::fmt::Display for BodyPosition {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// A fact an [`UtteranceDesc`] states beside its main tier that main-tier
/// text can state too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UtteranceFact {
    /// The `[- code]` precode ([`UtteranceDesc::language`]).
    Language,
    /// The terminal bullet ([`UtteranceDesc::timing`]).
    Timing,
}

impl std::fmt::Display for UtteranceFact {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Language => "the language precode",
            Self::Timing => "the timing",
        })
    }
}

/// Why one utterance of a description could not be built.
#[derive(Debug, thiserror::Error)]
pub enum UtteranceBuildError {
    /// The fragment parser refused the main-tier text.
    #[error("the main-tier text did not parse: {diagnostics:?}")]
    TextRefused {
        /// The parser's diagnostics.
        diagnostics: Vec<talkbank_model::ParseError>,
    },
    /// The main-tier text is blank: there is no utterance to build. A
    /// caller with nothing to say omits the body item instead.
    #[error("the main-tier text is blank")]
    BlankText,
    /// The main-tier text already states a fact the description states
    /// again (a `[- code]` precode, a terminal bullet). Neither is chosen.
    #[error("{0} is stated both in the main-tier text and in the description")]
    StatedTwice(UtteranceFact),
    /// [`UtteranceDesc::language`] names the transcript's primary language
    /// (the first of [`TranscriptDescription::langs`]). The utterance is in
    /// that language already, and a marker repeating the language in force
    /// is not written.
    #[error("the language precode names the primary language {language}")]
    PrimaryLanguage {
        /// The language stated.
        language: LanguageCode,
    },
    /// [`UtteranceDesc::language`] names a language
    /// [`TranscriptDescription::langs`] does not declare; the file's
    /// `@Languages` header would not declare it either.
    #[error("the language precode names {language}, which @Languages does not declare")]
    UndeclaredLanguage {
        /// The language stated.
        language: LanguageCode,
    },
    /// A typed main tier holds a parenthesized omission, which reads as one
    /// only in a CA transcript (`@Options: CA`), and the description is not
    /// CA. The fragment parser refuses the same text in the same context.
    #[error("a parenthesized omission needs @Options: CA (at {location:?})")]
    NeedsCaOption {
        /// Where the omission is (unlocated for built nodes).
        location: talkbank_model::Location,
    },
}

/// Build a mutable CHAT model from a typed transcript description.
/// Run `validate_construction` to obtain validation evidence.
///
/// Consumes the description: its body's model nodes, comments and `%com`
/// tiers move into the built file rather than being copied. A caller that
/// builds the same description again clones it first.
///
/// Returns [`BuildChatError`] if an utterance or header value cannot be
/// parsed into the model.
pub fn build_chat(mut desc: TranscriptDescription) -> Result<ChatFile, BuildChatError> {
    // The body is moved out and consumed item by item; the header fields
    // stay in `desc` and are read by reference through the context.
    let body = std::mem::take(&mut desc.body);
    let context = BuildChatContext::new(&desc)?;
    let mut lines = build_header_lines(&context);
    lines.extend(build_body_lines(&context, body)?);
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
