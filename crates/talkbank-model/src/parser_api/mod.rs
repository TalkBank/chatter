//! Parser API types for CHAT format parsing.

mod chat_parser;
mod context;
mod document_lines;
mod error_free;
mod kind;
pub use kind::ParserKind;
mod outcome;
mod product;
mod single_utterance;
mod source_document;
mod source_view;

pub use chat_parser::{ChatParser, ParserBackend};
pub use context::FragmentSemanticContext;
pub use document_lines::DocumentLines;
pub(crate) use document_lines::DocumentOmissionContext;
pub(crate) use error_free::first_recovery;
pub use error_free::{
    AdmittedDocument, BuiltParseRefusal, ChatFileEdit, EditedChatFile, ErrorFreeChatFile,
    ErrorFreeChatRef, ErrorFreeDocument, ErrorFreeLine, ErrorFreeLines, ErrorFreeUtterance,
    InCrate, InternalRefusal, ModelPath, ParseDiagnosticRefusal, ParseErrorDiagnostics,
    ParseRefusal, ParseWarnings, ParsedChatFile, RecoveredContent, RefusedChatEdit, RefusedParse,
    SharedParsedChatFile, SharedParsedValidation, UnreportedParse, ValidationAttempt,
};
pub use outcome::ParseOutcome;
pub use product::ParseProduct;
pub use single_utterance::{SingleUtterance, UtteranceCardinalityError};
pub use source_document::{
    BuiltSourceParse, DocumentParser, SourceChatFile, SourceParseAttempt, SourceParseRefusal,
};
pub use source_view::{
    SourceBoundParse, SourceBoundReview, SourceDependentTier, SourceLine, SourceReviewError,
    SourceText, SourceTextError, SourceTranscript, SourceUtterance,
};
