//! Retained parse phase for the parse and validation pipeline.

use super::{ChatFileEdit, ErrorFreeChatFile, ErrorFreeUtterance};
use crate::ChatFile;
use crate::ParseError;
use crate::validation::ValidChatFile;

/// An error-free parse retaining the phase selected by optional validation.
/// Each variant owns the completed evidence for its phase.
#[derive(Debug, Clone)]
pub enum ParsedChatFile {
    /// Source-bound parse admission. Alignment retains the original EOF;
    /// editing consumes the evidence before modifying the model.
    Parsed(ErrorFreeChatFile<crate::SourceChatFile>),
    /// Parse admission together with policy, name, findings and computed results.
    Validated(ErrorFreeChatFile<ValidChatFile>),
}

impl ParsedChatFile {
    /// Inspect the admitted model while retaining its complete owning state.
    #[must_use]
    pub fn document(&self) -> &ChatFile {
        match self {
            Self::Parsed(file) => file.document(),
            Self::Validated(file) => file.document(),
        }
    }

    /// Retained warning diagnostics from parsing.
    #[must_use]
    pub fn warnings(&self) -> &[ParseError] {
        match self {
            Self::Parsed(file) => file.warnings(),
            Self::Validated(file) => file.warnings(),
        }
    }

    /// Complete model admission when validation was requested.
    #[must_use]
    pub const fn validation(&self) -> Option<&ValidChatFile> {
        match self {
            Self::Parsed(_) => None,
            Self::Validated(file) => Some(file.validation()),
        }
    }

    /// The document's utterances, retaining their owner's parse admission.
    pub fn error_free_utterances(&self) -> impl Iterator<Item = ErrorFreeUtterance<'_>> {
        self.document().utterances().map(ErrorFreeUtterance)
    }

    /// Copy the model and original parse warnings into an independent edit.
    #[must_use]
    pub fn edit_copy(&self) -> ChatFileEdit {
        match self {
            Self::Parsed(file) => file.edit_copy(),
            Self::Validated(file) => file.edit_copy(),
        }
    }

    /// Consume the retained phase before granting mutable parse-model access.
    #[must_use]
    pub fn into_editable(self) -> ChatFileEdit {
        match self {
            Self::Parsed(file) => file.into_editable(),
            Self::Validated(file) => file.into_editable(),
        }
    }

    /// Consume admission before releasing a raw mutable model.
    #[must_use]
    pub fn into_document(self) -> ChatFile {
        self.into_editable().into_document()
    }
}

impl std::ops::Deref for ParsedChatFile {
    type Target = ChatFile;
    fn deref(&self) -> &ChatFile {
        self.document()
    }
}
