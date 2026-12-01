//! Publish a coherent analysis only while its document revision remains current.

use super::super::documents::{
    CurrentDocumentRevision, DocumentRevision, OpenDocument, content_modified,
};
use super::super::state::{Backend, BackendInitError};
use super::{CatalogFinding, DocumentAnalysis};
use std::sync::Arc;
use tower_lsp::lsp_types::*;

/// Analyze one revision. No DashMap guard crosses an await or parser callback.
pub(crate) async fn validate_and_publish(backend: &Backend, document: Arc<OpenDocument>) {
    let revision = DocumentRevision::retained(document);
    if let Some(analysis) = analyze_revision(backend, &revision) {
        let diagnostics = analysis_diagnostics(analysis);
        backend
            .client
            .publish_diagnostics(
                revision.uri().clone(),
                diagnostics,
                Some(revision.version()),
            )
            .await;
    }
}

/// Source, URI, version and diagnostics from one admitted editor revision.
pub(crate) struct RevisionDiagnostics {
    revision: DocumentRevision,
    findings: RevisionFindings,
}

enum RevisionFindings {
    Analyzed(Arc<DocumentAnalysis>),
    Unavailable(Box<Diagnostic>),
}

impl RevisionFindings {
    fn from_result(analysis: Result<Arc<DocumentAnalysis>, BackendInitError>) -> Self {
        match analysis {
            Ok(analysis) => Self::Analyzed(analysis),
            Err(error) => Self::Unavailable(Box::new(initialization_diagnostic(&error))),
        }
    }

    fn into_items(self) -> Vec<Diagnostic> {
        match self {
            Self::Analyzed(analysis) => analysis.diagnostics_for_client(),
            Self::Unavailable(diagnostic) => vec![*diagnostic],
        }
    }
}

/// A CST admitted from the same completed producer as these diagnostics.
pub(crate) struct SyntaxRevisionDiagnostics<'a> {
    snapshot: &'a RevisionDiagnostics,
    syntax: super::analysis::SyntaxAnalysis<'a>,
}

impl<'a> SyntaxRevisionDiagnostics<'a> {
    pub(crate) fn snapshot(&self) -> &'a RevisionDiagnostics {
        self.snapshot
    }
    pub(crate) fn view(&self) -> &super::analysis::SyntaxAnalysis<'_> {
        &self.syntax
    }
}

impl RevisionDiagnostics {
    pub(crate) fn uri(&self) -> &Url {
        self.revision.uri()
    }

    pub(crate) fn version(&self) -> i32 {
        self.revision.version()
    }

    pub(crate) fn source(&self) -> &str {
        self.revision.source()
    }

    pub(crate) fn line_index(&self) -> crate::backend::utils::LineIndex<'_> {
        self.revision.line_index()
    }

    pub(crate) fn quick_fixes(&self) -> impl Iterator<Item = CatalogFinding<'_>> {
        let analysis = match &self.findings {
            RevisionFindings::Analyzed(analysis) => Some(analysis.as_ref()),
            RevisionFindings::Unavailable(_) => None,
        };
        analysis.into_iter().flat_map(DocumentAnalysis::quick_fixes)
    }

    pub(crate) fn into_items(self) -> Vec<Diagnostic> {
        self.findings.into_items()
    }

    pub(crate) fn syntax(&self) -> Option<SyntaxRevisionDiagnostics<'_>> {
        match &self.findings {
            RevisionFindings::Analyzed(analysis) => Some(SyntaxRevisionDiagnostics {
                snapshot: self,
                syntax: analysis.syntax()?,
            }),
            RevisionFindings::Unavailable(_) => None,
        }
    }

    /// No parse or await in the callback: the read guard pins this open revision.
    pub(crate) fn with_current<T>(
        &self,
        backend: &Backend,
        project: impl FnOnce(CurrentDocumentRevision<'_>) -> T,
    ) -> Option<T> {
        self.revision.with_current(backend, project)
    }
}

/// Pull current analysis, including during the push debounce interval.
pub(crate) fn document_diagnostics(
    backend: &Backend,
    uri: &Url,
) -> tower_lsp::jsonrpc::Result<Option<RevisionDiagnostics>> {
    let Some(revision) = DocumentRevision::capture(backend, uri)? else {
        return Ok(None);
    };
    let findings = RevisionFindings::from_result(
        analyze_revision(backend, &revision).ok_or_else(content_modified)?,
    );
    Ok(Some(RevisionDiagnostics { revision, findings }))
}

pub(crate) fn analyze_revision(
    backend: &Backend,
    revision: &DocumentRevision,
) -> Option<Result<Arc<DocumentAnalysis>, BackendInitError>> {
    let uri = revision.uri();
    let analysis = revision.analysis(backend);
    revision.with_current(backend, |_| match analysis {
        Ok(analysis) => {
            backend.analyses.insert(uri.clone(), Arc::clone(&analysis));
            Ok(analysis)
        }
        Err(error) => {
            backend.analyses.remove(uri);
            Err(error)
        }
    })
}

fn analysis_diagnostics(
    analysis: Result<Arc<DocumentAnalysis>, BackendInitError>,
) -> Vec<Diagnostic> {
    match analysis {
        Ok(analysis) => analysis.diagnostics_for_client(),
        Err(error) => vec![initialization_diagnostic(&error)],
    }
}

/// Convert a backend service initialization failure into a single LSP diagnostic.
fn initialization_diagnostic(error: &BackendInitError) -> Diagnostic {
    Diagnostic {
        range: Range::new(Position::new(0, 0), Position::new(0, 0)),
        severity: Some(DiagnosticSeverity::ERROR),
        code: None,
        code_description: None,
        source: Some("talkbank-lsp".to_string()),
        message: error.to_string(),
        related_information: None,
        tags: None,
        data: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards: Revision projection rejects removal, reopening and desynchronization before publishing diagnostics.
    /// Kind: boundary
    /// Not a type: The editor may replace a live session after a revision capability was captured.
    /// State: A local backend, immutable public CHAT fixture and explicitly replaced document sessions.
    /// Concurrency: No shared files or processes, session changes are driven synchronously in one backend.
    #[test]
    fn revision_projection_refuses_replacement_even_with_equal_source_and_version() {
        let (service, _socket) = tower_lsp::LspService::new(Backend::new);
        let backend = service.inner();
        let uri = Url::parse("file:///revision-admission.cha").unwrap();
        let source: Arc<str> = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../corpus/reference/core/basic-conversation.cha"
        ))
        .into();
        backend.documents.insert(
            uri.clone(),
            crate::backend::documents::DocumentSession::Synchronized(Arc::new(OpenDocument::new(
                uri.clone(),
                Arc::clone(&source),
                1,
            ))),
        );
        let original = document_diagnostics(backend, &uri).unwrap().unwrap();
        assert_eq!(
            original.with_current(backend, |_| original.version()),
            Some(1)
        );
        backend.documents.remove(&uri);
        assert!(original.with_current(backend, |_| ()).is_none());
        backend.documents.insert(
            uri.clone(),
            crate::backend::documents::DocumentSession::Synchronized(Arc::new(OpenDocument::new(
                uri.clone(),
                Arc::clone(&source),
                1,
            ))),
        );
        assert!(
            original.with_current(backend, |_| ()).is_none(),
            "reopen is not the old revision"
        );
        let reopened = document_diagnostics(backend, &uri).unwrap().unwrap();
        assert_eq!(
            reopened.with_current(backend, |_| reopened.version()),
            Some(1)
        );
        backend.documents.insert(
            uri.clone(),
            crate::backend::documents::DocumentSession::Synchronized(Arc::new(OpenDocument::new(
                uri.clone(),
                source,
                2,
            ))),
        );
        assert!(reopened.with_current(backend, |_| ()).is_none());
        let updated = document_diagnostics(backend, &uri).unwrap().unwrap();
        assert_eq!(
            updated.with_current(backend, |_| updated.version()),
            Some(2)
        );
        backend.documents.insert(
            uri.clone(),
            crate::backend::documents::DocumentSession::AwaitingReplacement { version: 3 },
        );
        assert!(updated.with_current(backend, |_| ()).is_none());
        assert!(analyze_revision(backend, &updated.revision).is_none());
        assert!(document_diagnostics(backend, &uri).is_err());
    }
}
