//! Owned, validated editor snapshots for downstream analysis integrations.

use talkbank_model::validation::SharedValidChatFile;
use tower_lsp::{jsonrpc, lsp_types::Url};

use crate::backend::Backend;
use crate::backend::documents::{DocumentRevision, content_modified};

/// An open editor revision with a parsed model and error-free validation.
///
/// This owner retains source, session identity and the cached model together.
/// A consumer borrows the model during work and consumes the snapshot at
/// response admission, including after edits or a close/reopen cycle.
pub struct DocumentSnapshot {
    revision: DocumentRevision,
    file: SharedValidChatFile,
}

impl DocumentSnapshot {
    /// Obtain the selected editor revision, reusing its shared analysis.
    ///
    /// An unopened URI returns `None`, allowing a downstream file loader to
    /// select disk input explicitly. Desynchronized and invalid open buffers
    /// are errors. Pending debounce analysis is computed through the existing
    /// producer and retained for subsequent core and downstream requests.
    pub fn capture(backend: &Backend, uri: &Url) -> jsonrpc::Result<Option<Self>> {
        let Some(revision) = DocumentRevision::capture(backend, uri)? else {
            return Ok(None);
        };
        let analysis = crate::backend::diagnostics::analyze_revision(backend, &revision)
            .ok_or_else(content_modified)?
            .map_err(|error| jsonrpc::Error::invalid_params(error.to_string()))?;
        let file = analysis.accepted().ok_or_else(|| {
            jsonrpc::Error::invalid_params("Analysis requires an error-free editor document")
        })?;
        Ok(Some(Self { revision, file }))
    }

    /// Immutable model admission belonging to this snapshot's exact source.
    pub fn file(&self) -> SharedValidChatFile {
        self.file.clone()
    }

    /// Exact editor source, including unsaved changes and original line endings.
    pub fn source(&self) -> &str {
        self.revision.source()
    }

    /// Client document version associated with this snapshot.
    pub fn version(&self) -> i32 {
        self.revision.version()
    }

    /// URI associated with this snapshot.
    pub fn uri(&self) -> &Url {
        self.revision.uri()
    }

    /// Consume completion evidence while admitting this same open session.
    pub fn finish(self, backend: &Backend) -> jsonrpc::Result<()> {
        self.revision
            .with_current(backend, |_| ())
            .ok_or_else(content_modified)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::documents::{DocumentSession, OpenDocument};
    use std::sync::Arc;
    use talkbank_model::model::ChatFileRef;

    /// The address of the model `file` borrows, for identity checks: two
    /// readers share one model exactly when they borrow the same address.
    fn model_address(file: ChatFileRef<'_>) -> *const () {
        match file {
            ChatFileRef::Editable(file) => std::ptr::from_ref(file).cast(),
            ChatFileRef::Parse(view) => std::ptr::from_ref(view).cast(),
        }
    }

    /// Guards: concurrent feature misses, typed readers, cached dependency graphs, writer admission and downstream snapshots share one revision analysis, retain exact source and withhold responses when the session reopens during projection.
    /// Kind: boundary
    /// Not a type: the immutable analysis owns each prepared graph outcome and writer source geometry. Equal-text editor sessions can own different text allocations and still share admitted analysis. Native MOR/GRA input, competing request threads and editor replacement still establish that all adapters select the same completion and that current-session admission withholds a graph after reopen.
    /// State: a local backend and embedded MOR/GRA reference exercise native CST extent, source/model and graph identity, and validation shared by reader and snapshot adapters.
    /// Concurrency: three scoped feature threads meet at a barrier against one immutable editor revision, then deterministic replacement exercises session admission. All workers join before teardown.
    #[test]
    fn snapshot_binds_source_and_reopen_identity() {
        let (service, _socket) = tower_lsp::LspService::new(Backend::new);
        let backend = service.inner();
        let uri = Url::parse("file:///snapshot.cha").unwrap();
        let source: Arc<str> = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../corpus/reference/tiers/mor-gra.cha"
        ))
        .into();
        backend.documents.insert(
            uri.clone(),
            DocumentSession::Synchronized(Arc::new(OpenDocument::new(
                uri.clone(),
                Arc::clone(&source),
                1,
            ))),
        );
        let line = source
            .lines()
            .position(|line| line.starts_with('*'))
            .unwrap();
        let position = tower_lsp::lsp_types::Position::new(u32::try_from(line).unwrap(), 0);
        let start = std::sync::Barrier::new(3);
        let requested = std::thread::scope(|scope| {
            let workers: [_; 3] = std::array::from_fn(|_| {
                scope.spawn(|| {
                    start.wait();
                    crate::backend::chat_file_cache::with_current_analysis(
                        backend,
                        &uri,
                        |analysis| {
                            let graph_identity = analysis
                                .with_dependency_graph(position, |response| {
                                    assert!(matches!(
                                        response,
                                        crate::graph::DependencyGraphResponse::Dot { .. }
                                    ));
                                    std::ptr::from_ref(response).addr()
                                })
                                .unwrap();
                            (analysis.file(), graph_identity)
                        },
                    )
                    .unwrap()
                    .unwrap()
                })
            });
            workers.map(|worker| worker.join().expect("feature worker completes"))
        });
        let graph_identities = requested.each_ref().map(|(_, identity)| *identity);
        assert_eq!(graph_identities[0], graph_identities[1]);
        assert_eq!(graph_identities[0], graph_identities[2]);
        let requested = requested.map(|(file, _)| file);
        assert!(std::ptr::eq(
            model_address(requested[0].file()),
            model_address(requested[1].file())
        ));
        assert!(std::ptr::eq(
            model_address(requested[0].file()),
            model_address(requested[2].file())
        ));
        let reader = crate::backend::documents::AnalyzedRevision::resolve(backend, &uri)
            .unwrap()
            .unwrap()
            .with_syntax()
            .expect("native CST admitted");
        assert!(std::ptr::eq(
            model_address(requested[0].file()),
            model_address(reader.file())
        ));
        let writer = crate::backend::chat_file_cache::ErrorFreeRevision::resolve(backend, &uri)
            .expect("same-source writer admission");
        assert!(std::ptr::eq(
            model_address(requested[0].file()),
            model_address(ChatFileRef::from(writer.file().document()))
        ));
        assert_eq!(writer.source(), source.as_ref());

        assert_eq!(reader.lowered().root_node().end_byte(), source.len());
        assert_eq!(reader.line_index().source(), source.as_ref());
        assert!(
            reader
                .project(backend, |view| std::ptr::eq(
                    model_address(requested[0].file()),
                    model_address(view.file())
                ))
                .unwrap()
        );
        let stale_reader = crate::backend::documents::AnalyzedRevision::resolve(backend, &uri)
            .unwrap()
            .unwrap()
            .with_syntax()
            .expect("same retained CST");
        let snapshot = DocumentSnapshot::capture(backend, &uri).unwrap().unwrap();
        let second = DocumentSnapshot::capture(backend, &uri).unwrap().unwrap();
        assert!(std::ptr::eq(
            model_address(requested[0].file()),
            model_address(ChatFileRef::from(
                snapshot.file().shared_document().as_ref()
            ))
        ));
        assert_eq!(snapshot.source(), source.as_ref());
        assert_eq!(snapshot.version(), 1);
        assert!(second.finish(backend).is_ok());
        // New editor identity and text allocation reuse the existing analysis.
        backend.documents.insert(
            uri.clone(),
            DocumentSession::Synchronized(Arc::new(OpenDocument::new(
                uri.clone(),
                Arc::from(source.as_ref()),
                1,
            ))),
        );
        let reused_writer =
            crate::backend::chat_file_cache::ErrorFreeRevision::resolve(backend, &uri)
                .expect("equal-source writer admission");
        assert_eq!(reused_writer.source().as_ptr(), writer.source().as_ptr());
        assert_eq!(
            reused_writer.line_index().source().as_ptr(),
            writer.line_index().source().as_ptr()
        );
        assert!(std::ptr::eq(
            model_address(ChatFileRef::from(reused_writer.file().document())),
            model_address(ChatFileRef::from(writer.file().document()))
        ));
        assert!(writer.project(backend, |_| Ok(())).is_err());
        assert!(reused_writer.project(backend, |_| Ok(())).is_ok());
        let interrupted = crate::backend::documents::AnalyzedRevision::resolve(backend, &uri)
            .unwrap()
            .unwrap();
        assert!(
            interrupted
                .project(backend, |view| {
                    view.analysis()
                        .with_dependency_graph(position, |response| {
                            backend.documents.insert(
                                uri.clone(),
                                DocumentSession::Synchronized(Arc::new(OpenDocument::new(
                                    uri, source, 1,
                                ))),
                            );
                            response.clone()
                        })
                        .unwrap()
                })
                .is_none()
        );
        assert!(snapshot.finish(backend).is_err());
        assert!(stale_reader.project(backend, |_| ()).is_none());
    }

    /// Guards: recovered or invalid editor inputs cannot be admitted to downstream analysis.
    /// Kind: boundary
    /// Not a type: The external editor supplies malformed CHAT bytes before validation can issue model admission.
    /// State: one local backend and embedded E503/E702 authored specimens exercise cached rejected and recovered models through read-only and snapshot adapters.
    /// Concurrency: none.
    #[test]
    fn snapshot_refuses_invalid_open_content() {
        let (service, _socket) = tower_lsp::LspService::new(Backend::new);
        let backend = service.inner();
        let uri = Url::parse("file:///snapshot-invalid.cha").unwrap();
        for source in [
            include_str!("../../../spec/rules/E503/no-utf8-header.cha"),
            include_str!("../../../spec/rules/E702/pos-with-no-lemma.cha"),
        ] {
            backend.documents.insert(
                uri.clone(),
                DocumentSession::Synchronized(Arc::new(OpenDocument::new(
                    uri.clone(),
                    source.into(),
                    1,
                ))),
            );
            let requested: [_; 2] = std::array::from_fn(|_| {
                crate::backend::chat_file_cache::with_current_analysis(backend, &uri, |analysis| {
                    analysis.file()
                })
                .unwrap()
                .unwrap()
            });
            assert!(std::ptr::eq(
                model_address(requested[0].file()),
                model_address(requested[1].file())
            ));
            assert!(DocumentSnapshot::capture(backend, &uri).is_err());
            backend.documents.remove(&uri);
            assert!(DocumentSnapshot::capture(backend, &uri).unwrap().is_none());
        }
    }
}
