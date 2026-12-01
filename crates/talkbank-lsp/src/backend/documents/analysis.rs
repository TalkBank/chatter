//! Source-bound analysis readers and consuming CST admission.

use std::sync::Arc;
use talkbank_model::model::ChatFileRef;
use tower_lsp::lsp_types::Url;

use super::DocumentRevision;
use crate::backend::LspBackendError;
use crate::backend::diagnostics::{DocumentAnalysis, LoweredRevision};
use crate::backend::state::{Backend, BackendInitError, ParseState};

pub(crate) struct ModelView;
pub(crate) struct SyntaxView {
    /// A hold of the analysis's own text-and-tree owner.
    lowered: LoweredRevision,
}

/// All projections retain the exact revision and its completed producer.
/// Fields and construction remain private to this source-bound adapter.
pub(crate) struct AnalyzedRevision<View = ModelView> {
    revision: DocumentRevision,
    analysis: Arc<DocumentAnalysis>,
    view: View,
}

impl AnalyzedRevision {
    pub(crate) fn resolve(backend: &Backend, uri: &Url) -> Result<Option<Self>, LspBackendError> {
        DocumentRevision::available(backend, uri)
            .map(|revision| Self::from_revision(revision, backend).map_err(Into::into))
            .transpose()
    }

    pub(crate) fn from_revision(
        revision: DocumentRevision,
        backend: &Backend,
    ) -> Result<Self, BackendInitError> {
        let analysis = revision.analysis(backend)?;
        Ok(Self {
            revision,
            analysis,
            view: ModelView,
        })
    }

    pub(crate) fn with_syntax(self) -> Option<AnalyzedRevision<SyntaxView>> {
        let lowered = self.analysis.lowered_revision()?;
        Some(AnalyzedRevision {
            revision: self.revision,
            analysis: self.analysis,
            view: SyntaxView { lowered },
        })
    }
}

impl<View> AnalyzedRevision<View> {
    pub(crate) fn analysis(&self) -> &DocumentAnalysis {
        &self.analysis
    }

    pub(crate) fn line_index(&self) -> crate::backend::utils::LineIndex<'_> {
        self.analysis.line_index()
    }

    pub(crate) fn uri(&self) -> &Url {
        self.revision.uri()
    }

    pub(crate) fn file(&self) -> ChatFileRef<'_> {
        self.analysis.document()
    }

    pub(crate) fn parse_state(&self) -> ParseState {
        if self.analysis.is_parsed() {
            ParseState::Clean
        } else {
            ParseState::PendingOrRecovered
        }
    }

    /// Compute from immutable evidence, then consume current-session response admission.
    pub(crate) fn project<T>(
        self,
        backend: &Backend,
        project: impl FnOnce(&Self) -> T,
    ) -> Option<T> {
        let response = project(&self);
        self.revision.with_current(backend, |_| response)
    }
}

impl AnalyzedRevision<SyntaxView> {
    /// The hold of the analysis's tree, for a reader built from this view.
    pub(crate) fn lowered(&self) -> &LoweredRevision {
        &self.view.lowered
    }
}
