//! Retained editor revisions and short, synchronous current-revision admission.

use std::sync::{Arc, OnceLock};
use tower_lsp::{jsonrpc, lsp_types::Url};

use crate::backend::diagnostics::{DocumentAnalysis, Superseded};
use crate::backend::state::{Backend, BackendInitError};
use crate::backend::utils::{LineIndex, SourceCoordinates};

/// Immutable editor input and its once-computed analysis. URI, source and version
/// cannot change after construction, so completion always belongs to this input.
pub(crate) struct OpenDocument {
    uri: Url,
    source: Arc<SourceCoordinates>,
    version: i32,
    analysis: OnceLock<Arc<DocumentAnalysis>>,
}

impl OpenDocument {
    pub(crate) fn new(uri: Url, source: Arc<str>, version: i32) -> Self {
        Self {
            uri,
            source: SourceCoordinates::new(source),
            version,
            analysis: OnceLock::new(),
        }
    }

    pub(crate) fn source(&self) -> &str {
        self.source.source()
    }

    pub(crate) fn version(&self) -> i32 {
        self.version
    }
}

/// One retained open-document identity; it is not necessarily still current.
#[derive(Clone)]
pub(crate) struct DocumentRevision {
    document: Arc<OpenDocument>,
}

/// Issued only while the document-map read guard pins the retained revision.
pub(crate) struct CurrentDocumentRevision<'a> {
    _current: &'a Arc<OpenDocument>,
}

/// A feature response kept private until its producing revision is current.
pub(crate) struct RevisionResponse<T> {
    revision: DocumentRevision,
    response: jsonrpc::Result<T>,
}

impl<T> RevisionResponse<T> {
    pub(crate) fn prepare(
        backend: &Backend,
        uri: &Url,
        project: impl FnOnce(&DocumentRevision) -> jsonrpc::Result<T>,
    ) -> jsonrpc::Result<Option<Self>> {
        let Some(revision) = DocumentRevision::capture(backend, uri)? else {
            return Ok(None);
        };
        let response = project(&revision);
        Ok(Some(Self { revision, response }))
    }

    pub(crate) fn finish(self, backend: &Backend) -> jsonrpc::Result<T> {
        let Self { revision, response } = self;
        revision
            .with_current(backend, |_| response)
            .unwrap_or_else(|| Err(content_modified()))
    }
}

impl DocumentRevision {
    pub(crate) fn retained(document: Arc<OpenDocument>) -> Self {
        Self { document }
    }

    /// Read-only features withhold missing and unsynchronized sessions.
    pub(crate) fn available(backend: &Backend, uri: &Url) -> Option<Self> {
        backend
            .documents
            .get(uri)?
            .current()
            .cloned()
            .map(Self::retained)
    }

    pub(crate) fn capture(backend: &Backend, uri: &Url) -> jsonrpc::Result<Option<Self>> {
        backend
            .documents
            .get(uri)
            .map(|entry| {
                entry
                    .current()
                    .map(|document| Self::retained(Arc::clone(document)))
                    .ok_or_else(content_modified)
            })
            .transpose()
    }

    pub(crate) fn uri(&self) -> &Url {
        &self.document.uri
    }
    pub(crate) fn source(&self) -> &str {
        self.document.source()
    }
    pub(crate) fn version(&self) -> i32 {
        self.document.version()
    }

    /// Coordinate access needs the retained source, independently of model admission.
    pub(crate) fn line_index(&self) -> LineIndex<'_> {
        self.document.source.index()
    }

    /// Complete this exact immutable revision once. Parser initialization failure
    /// leaves the cell uninitialized. Concurrent callers share the winning parse,
    /// validation, source and model. No document-map guard reaches the parser.
    pub(crate) fn analysis(
        &self,
        backend: &Backend,
    ) -> Result<Arc<DocumentAnalysis>, BackendInitError> {
        if let Some(analysis) = self.document.analysis.get() {
            return Ok(Arc::clone(analysis));
        }
        let previous = backend
            .analyses
            .get(self.uri())
            .map(|entry| Arc::clone(entry.value()));
        backend.language_services.with_parser(|parser| {
            Arc::clone(self.document.analysis.get_or_init(|| {
                if let Some(previous) = previous
                    .as_ref()
                    .filter(|old| old.reusable_for(self.source()).is_some())
                {
                    Arc::clone(previous)
                } else {
                    // Only the current revision takes an earlier analysis's
                    // tree: an analysis computed late, for a revision that is
                    // no longer current, must not take the current one's.
                    let superseded = previous
                        .as_deref()
                        .filter(|_| self.with_current(backend, |_| ()).is_some())
                        .map(Superseded::new);
                    Arc::new(DocumentAnalysis::parse(
                        parser,
                        self.uri(),
                        Arc::clone(&self.document.source),
                        superseded,
                    ))
                }
            }))
        })
    }

    /// No parse or await in the callback. Equal text/version after reopen is
    /// deliberately insufficient: the open-document Arc must be identical.
    pub(crate) fn with_current<T>(
        &self,
        backend: &Backend,
        project: impl FnOnce(CurrentDocumentRevision<'_>) -> T,
    ) -> Option<T> {
        let current = backend.documents.get(self.uri())?;
        let current = current.current()?;
        Arc::ptr_eq(current, &self.document)
            .then(|| project(CurrentDocumentRevision { _current: current }))
    }
}

pub(crate) fn content_modified() -> jsonrpc::Error {
    jsonrpc::Error::new(jsonrpc::ErrorCode::ContentModified)
}
