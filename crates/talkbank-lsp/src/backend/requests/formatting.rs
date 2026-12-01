use tower_lsp::jsonrpc::Result;
use tower_lsp::lsp_types::*;

use crate::backend::documents::{DocumentRevision, RevisionResponse};
use crate::backend::state::Backend;

pub(super) async fn handle_formatting(
    backend: &Backend,
    params: DocumentFormattingParams,
) -> Result<Option<Vec<TextEdit>>> {
    let uri = params.text_document.uri;
    let Some(proposal) = prepare_formatting(backend, &uri)? else {
        return Ok(None);
    };
    proposal.finish(backend)
}

/// Formatting results cannot be exposed without re-admitting their producer.
/// The response stays private, including no-op and refusal results.
type FormattingProposal = RevisionResponse<Option<Vec<TextEdit>>>;

fn prepare_formatting(backend: &Backend, uri: &Url) -> Result<Option<FormattingProposal>> {
    RevisionResponse::prepare(backend, uri, |revision| {
        formatting_response(backend, revision)
    })
}

fn formatting_response(
    backend: &Backend,
    revision: &DocumentRevision,
) -> Result<Option<Vec<TextEdit>>> {
    // Formatting replaces the editor buffer with the canonical writer's
    // output, so it takes only a valid transcript: a document with parse or
    // validation errors is refused (its diagnostics are already published),
    // and the loss check still guards the valid rewrite.
    let input = crate::backend::chat_file_cache::ErrorFreeRevision::from_revision(
        backend,
        revision.clone(),
    )
    .map_err(|error| tower_lsp::jsonrpc::Error::invalid_params(error.to_string()))?;
    let doc = input.source();
    let valid = match input.file() {
        talkbank_model::SharedParsedValidation::Accepted(valid) => valid,
        talkbank_model::SharedParsedValidation::Rejected(_) => {
            return Err(tower_lsp::jsonrpc::Error::invalid_params(
                "formatting writes only a valid transcript; fix the reported errors first",
            ));
        }
    };
    let rewrite = talkbank_transform::Rewrite::of(valid, doc)
        .map_err(|error| tower_lsp::jsonrpc::Error::invalid_params(error.to_string()))?;
    let formatted = rewrite.text();
    if formatted == doc {
        return Ok(None);
    }

    Ok(Some(vec![TextEdit {
        range: Range {
            start: Position {
                line: 0,
                character: 0,
            },
            end: input.line_index().offset_to_position(doc.len()),
        },
        new_text: formatted.to_owned(),
    }]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::documents::{DocumentSession, OpenDocument};
    use std::sync::Arc;

    const SOURCE: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../corpus/reference/core/basic-conversation.cha"
    ));

    #[derive(Debug)]
    enum Replacement {
        Changed,
        Reopened,
        Closed,
        Unsynchronized,
    }

    /// Guards: formatting proposals preserve the canonical reference output and refuse changed, reopened, closed or desynchronized editor sessions.
    /// Kind: boundary
    /// Not a type: the proposal owns its source revision, while editor session replacement remains a later external observation at response admission.
    /// State: a local backend and whitespace-only derivative of the embedded reference exercise the real formatting adapter and retained proposal.
    /// Concurrency: deterministic session replacements occur synchronously, with no filesystem or subprocess resources.
    #[test]
    fn formatting_proposals_require_the_producing_open_revision() {
        let (service, _socket) = tower_lsp::LspService::new(Backend::new);
        let backend = service.inner();
        let uri = Url::parse("file:///formatting-revision.cha").unwrap();
        let source: Arc<str> = SOURCE.replacen("I want", "I  want", 1).into();
        for replacement in [
            Replacement::Changed,
            Replacement::Reopened,
            Replacement::Closed,
            Replacement::Unsynchronized,
        ] {
            backend.documents.insert(
                uri.clone(),
                DocumentSession::Synchronized(Arc::new(OpenDocument::new(
                    uri.clone(),
                    Arc::clone(&source),
                    1,
                ))),
            );
            let current = prepare_formatting(backend, &uri).unwrap().unwrap();
            let edits = current.finish(backend).unwrap().unwrap();
            assert_eq!(edits.len(), 1);
            assert_eq!(edits[0].new_text, SOURCE);
            let stale = prepare_formatting(backend, &uri).unwrap().unwrap();
            match replacement {
                Replacement::Changed => {
                    backend.documents.insert(
                        uri.clone(),
                        DocumentSession::Synchronized(Arc::new(OpenDocument::new(
                            uri.clone(),
                            Arc::from(SOURCE),
                            2,
                        ))),
                    );
                }
                Replacement::Reopened => {
                    backend.documents.remove(&uri);
                    backend.documents.insert(
                        uri.clone(),
                        DocumentSession::Synchronized(Arc::new(OpenDocument::new(
                            uri.clone(),
                            Arc::clone(&source),
                            1,
                        ))),
                    );
                }
                Replacement::Closed => {
                    backend.documents.remove(&uri);
                }
                Replacement::Unsynchronized => {
                    backend.documents.insert(
                        uri.clone(),
                        DocumentSession::AwaitingReplacement { version: 2 },
                    );
                }
            }
            assert_eq!(
                stale.finish(backend).unwrap_err().code,
                tower_lsp::jsonrpc::ErrorCode::ContentModified,
                "{replacement:?}"
            );
        }
    }
}
