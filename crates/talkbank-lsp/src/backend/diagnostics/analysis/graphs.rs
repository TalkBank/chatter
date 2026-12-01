//! Sparse, once-computed graph projections owned by one immutable analysis.

use dashmap::DashMap;
use std::sync::{Arc, OnceLock};
use talkbank_model::model::Utterance;
use tower_lsp::lsp_types::Position;

use super::DocumentAnalysis;
use crate::backend::{LspBackendError, ParseState};
use crate::graph::{DependencyGraphResponse, build_dependency_graph_response};

/// Local identity of an utterance inside this analysis's immutable model.
/// Its address serves solely as a private cache key. The model stays alive
/// until the owning analysis and cache are both retired.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
struct UtteranceIdentity(usize);

#[derive(Default)]
pub(super) struct GraphCache {
    entries: DashMap<UtteranceIdentity, Arc<OnceLock<DependencyGraphResponse>>>,
}

impl DocumentAnalysis {
    /// Select from this analysis's model, retain the complete graph outcome,
    /// then project without holding a cache-map guard. Current-session response
    /// admission remains with AnalyzedRevision after this projection returns.
    pub(crate) fn with_dependency_graph<T>(
        &self,
        position: Position,
        project: impl FnOnce(&DependencyGraphResponse) -> T,
    ) -> Result<T, LspBackendError> {
        let utterance = self
            .utterance_at_position(position)
            .ok_or(LspBackendError::NoUtteranceAtPosition)?;
        let key = UtteranceIdentity(std::ptr::from_ref::<Utterance>(utterance).addr());
        let cache = self.graphs.get_or_init(|| Box::new(GraphCache::default()));
        let pending = {
            let entry = cache.entries.entry(key).or_default();
            Arc::clone(entry.value())
        };
        let response = pending.get_or_init(|| {
            let state = if self.is_parsed() {
                ParseState::Clean
            } else {
                ParseState::PendingOrRecovered
            };
            build_dependency_graph_response(utterance, state)
        });
        Ok(project(response))
    }
}
