//! Source-bound readers and parse-admitted writer input for editor requests.

use talkbank_model::SharedParsedValidation;
use tower_lsp::lsp_types::Url;

use crate::backend::LspBackendError;
use crate::backend::documents;
use crate::backend::state::Backend;

/// Project a required open-document analysis without releasing its source owner.
pub(crate) fn with_required_analysis<T>(
    backend: &Backend,
    uri: &Url,
    project: impl FnOnce(&documents::AnalyzedRevision) -> Result<T, LspBackendError>,
) -> Result<T, LspBackendError> {
    let analysis = documents::AnalyzedRevision::resolve(backend, uri)?
        .ok_or(LspBackendError::DocumentNotFound)?;
    analysis
        .project(backend, project)
        .ok_or(LspBackendError::DocumentNoLongerCurrent)?
}

/// A parsed writer input retaining the exact editor source that admitted it.
/// Analysis admission issues the source/model pair. This owner adds editor identity.
pub(crate) struct ErrorFreeRevision {
    revision: documents::DocumentRevision,
    input: crate::backend::diagnostics::WriterSource,
}

impl ErrorFreeRevision {
    pub(crate) fn from_revision(
        backend: &Backend,
        revision: documents::DocumentRevision,
    ) -> Result<Self, LspBackendError> {
        let input = revision.analysis(backend)?.writer()?;
        Ok(Self { revision, input })
    }

    pub(crate) fn resolve(backend: &Backend, uri: &Url) -> Result<Self, LspBackendError> {
        let revision = documents::DocumentRevision::available(backend, uri)
            .ok_or(LspBackendError::DocumentNotFound)?;
        Self::from_revision(backend, revision)
    }

    pub(crate) fn source(&self) -> &str {
        self.input.source()
    }

    pub(crate) fn line_index(&self) -> crate::backend::utils::LineIndex<'_> {
        self.input.line_index()
    }

    pub(crate) fn file(&self) -> &SharedParsedValidation {
        self.input.file()
    }

    pub(crate) fn project<T>(
        self,
        backend: &Backend,
        project: impl FnOnce(&Self) -> Result<T, LspBackendError>,
    ) -> Result<T, LspBackendError> {
        let response = project(&self);
        self.revision
            .with_current(backend, |_| response)
            .ok_or(LspBackendError::DocumentNoLongerCurrent)?
    }
}

/// Missing, desynchronized or superseded revisions withhold read-only features.
pub(crate) fn with_current_analysis<T>(
    backend: &Backend,
    uri: &Url,
    feature: impl FnOnce(&crate::backend::diagnostics::DocumentAnalysis) -> T,
) -> Result<Option<T>, LspBackendError> {
    let Some(analysis) = documents::AnalyzedRevision::resolve(backend, uri)? else {
        return Ok(None);
    };
    Ok(analysis.project(backend, |current| feature(current.analysis())))
}
