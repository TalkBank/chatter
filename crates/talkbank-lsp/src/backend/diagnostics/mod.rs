//! LSP diagnostic generation and publishing.
//!
//! Converts parse errors and validation errors to LSP Diagnostic messages with
//! context-aware related information, caching, and incremental validation support.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

mod analysis;
mod validation_orchestrator;

// Re-export public API
pub(crate) use validation_orchestrator::{
    RevisionDiagnostics, SyntaxRevisionDiagnostics, analyze_revision, document_diagnostics,
    validate_and_publish,
};

pub(crate) use analysis::{
    CatalogAction, CatalogFinding, DocumentAnalysis, LoweredRevision, Superseded, SyntaxAnalysis,
    WriterSource,
};
