//! Shared read capabilities preserve the owning parse and validation states.

use super::{ErrorFreeChatFile, ErrorFreeUtterance, SharedParsedChatFile};
use crate::model::{HeaderLine, TranscriptName};
use crate::validation::{
    AcceptedValidation, DeferredTimingChatRef, ValidChatFile, ValidationFailure,
};
use crate::{ChatFile, ErrorSink, Line, RuleSelection, WriteChat};
use std::ops::Range;

mod sealed {
    pub trait Sealed {}
}

/// A line borrowed from a structurally admitted document.
#[derive(Clone, Copy, Debug)]
pub enum ErrorFreeLine<'file> {
    /// An admitted header at its original source position.
    Header(&'file HeaderLine),
    /// An utterance with the source document's structural admission.
    Utterance(ErrorFreeUtterance<'file>),
}

/// Ordered lines of a document that has passed structural admission.
#[derive(Clone, Copy)]
pub struct ErrorFreeLines<'file>(&'file [Line]);

impl<'file> ErrorFreeLines<'file> {
    /// Borrow a range of the same admitted lines without walking its prefix.
    #[must_use]
    pub fn get(self, range: Range<usize>) -> Option<Self> {
        self.0.get(range).map(Self)
    }

    /// Yield admitted headers and utterances in their original order.
    pub fn iter(self) -> impl Iterator<Item = ErrorFreeLine<'file>> {
        self.0.iter().filter_map(|line| match line {
            Line::Header(header) => Some(ErrorFreeLine::Header(header)),
            Line::Utterance(utterance) => {
                Some(ErrorFreeLine::Utterance(ErrorFreeUtterance(utterance)))
            }
            // Both variants are refused before this view can be borrowed.
            Line::Unreadable(_) | Line::Record(_) => None,
        })
    }
}

impl<'file> DeferredTimingChatRef<'file> {
    /// Borrow lines with their structural admission. Timeline obligations
    /// remain with this document and can still require repair.
    #[must_use]
    pub fn error_free_lines(self) -> ErrorFreeLines<'file> {
        ErrorFreeLines(self.document().lines().as_slice())
    }
}

/// Read capability issued only by an owner that holds a [`ValidChatFile`].
///
/// The transforms whose result is a transcript (merge, speaker relabeling,
/// rediarization, `talkbank-transform`'s loss-checked `Rewrite`) read their
/// input through this sealed capability. Every implementor carries a
/// completed validation, so a parse-only owner, a rejected owner or a
/// borrowed model of unknown standing cannot reach them: the writer and model
/// JSON belong to valid transcripts alone, and a transform's input is held to
/// the same bar. A parse-only owner validates first
/// (`ErrorFreeChatFile::align` then `validated`), and a constructed model
/// passes `ChatFile::validate_construction`.
///
/// Its [`WriteChat`] supertrait is the canonical writer, so every reader of
/// this capability can also write the transcript it holds. A transform that
/// builds a new transcript from it writes nothing until
/// [`validate_successor`](Self::validate_successor) admits the result under
/// the same rules and name.
///
/// ```compile_fail,E0277
/// fn reader(_: &impl talkbank_model::ErrorFreeDocument) {}
/// fn parse_only(file: &talkbank_model::ErrorFreeChatFile) {
///     reader(file);
/// }
/// ```
pub trait ErrorFreeDocument: sealed::Sealed + WriteChat {
    /// Borrow the same admitted model without editing authority.
    fn document(&self) -> &ChatFile;

    /// The rules the document was validated under.
    fn rules(&self) -> RuleSelection;

    /// The name the document was validated under.
    fn name(&self) -> TranscriptName<'_>;

    /// Lend the capability while its owning state remains borrowed.
    fn error_free_ref(&self) -> ErrorFreeChatRef<'_> {
        ErrorFreeChatRef {
            document: self.document(),
            rules: self.rules(),
            name: self.name(),
        }
    }

    /// Validate a transcript derived from this one (a relabeling, a merge, a
    /// redaction) under the same rules and name: the one route from a
    /// transform's new model to something that may be written.
    ///
    /// # Errors
    /// The derived model failed validation; nothing about it may be written.
    fn validate_successor(
        &self,
        successor: ChatFile,
        errors: &impl ErrorSink,
    ) -> Result<ValidChatFile, ValidationFailure> {
        successor.validate_construction(self.rules(), errors, self.name())
    }
}

impl sealed::Sealed for ErrorFreeChatFile<ValidChatFile> {}

/// Parse admission together with a completed validation.
impl ErrorFreeDocument for ErrorFreeChatFile<ValidChatFile> {
    fn document(&self) -> &ChatFile {
        self.document()
    }
    fn rules(&self) -> RuleSelection {
        self.validation().rules()
    }
    fn name(&self) -> TranscriptName<'_> {
        self.validation().name()
    }
}

impl WriteChat for ErrorFreeChatFile<ValidChatFile> {
    fn write_chat<W: crate::model::ChatWriter>(&self, writer: &mut W) -> Result<(), W::Error> {
        self.validation().write_chat(writer)
    }
}

impl sealed::Sealed for ValidChatFile {}

/// A valid file is error-free a fortiori: validation refuses any recovery
/// node and any incomplete parse. This is how a transcript read from model
/// JSON (`ValidChatFile::from_json`), which has no parse, reaches the readers
/// and writers.
impl ErrorFreeDocument for ValidChatFile {
    fn document(&self) -> &ChatFile {
        self.document()
    }
    fn rules(&self) -> RuleSelection {
        Self::rules(self)
    }
    fn name(&self) -> TranscriptName<'_> {
        Self::name(self)
    }
}

/// Borrowed valid admission for readers that retain references to source models.
/// Only an [`ErrorFreeDocument`] (a valid-bearing owner) can lend it, and it
/// exposes immutable access.
#[derive(Clone, Copy, Debug)]
pub struct ErrorFreeChatRef<'file> {
    document: &'file ChatFile,
    rules: RuleSelection,
    name: TranscriptName<'file>,
}

impl<'file> ErrorFreeChatRef<'file> {
    /// Keep the original owner's model lifetime when selecting borrowed evidence.
    #[must_use]
    pub const fn document(self) -> &'file ChatFile {
        self.document
    }

    /// Lend each utterance with the parse admission of its retained owner.
    pub fn error_free_utterances(self) -> impl Iterator<Item = ErrorFreeUtterance<'file>> {
        self.document.utterances().map(ErrorFreeUtterance)
    }
}

impl sealed::Sealed for ErrorFreeChatRef<'_> {}

impl ErrorFreeDocument for ErrorFreeChatRef<'_> {
    fn document(&self) -> &ChatFile {
        self.document
    }
    fn rules(&self) -> RuleSelection {
        self.rules
    }
    fn name(&self) -> TranscriptName<'_> {
        self.name
    }
}

/// Lent only by a valid-bearing owner, so it writes what that owner would.
impl WriteChat for ErrorFreeChatRef<'_> {
    fn write_chat<W: crate::model::ChatWriter>(&self, writer: &mut W) -> Result<(), W::Error> {
        self.document.write_lines(writer)
    }
}

impl std::ops::Deref for ErrorFreeChatRef<'_> {
    type Target = ChatFile;
    fn deref(&self) -> &ChatFile {
        self.document
    }
}

impl sealed::Sealed for SharedParsedChatFile<AcceptedValidation> {}
/// A shared parse whose validation was accepted.
impl ErrorFreeDocument for SharedParsedChatFile<AcceptedValidation> {
    fn document(&self) -> &ChatFile {
        self.document()
    }
    fn rules(&self) -> RuleSelection {
        self.validation().rules()
    }
    fn name(&self) -> TranscriptName<'_> {
        self.validation().name()
    }
}

impl WriteChat for SharedParsedChatFile<AcceptedValidation> {
    fn write_chat<W: crate::model::ChatWriter>(&self, writer: &mut W) -> Result<(), W::Error> {
        self.document().write_lines(writer)
    }
}
