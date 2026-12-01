//! Semantic-token request handlers for the LSP backend.

use tower_lsp::jsonrpc::Result;
use tower_lsp::lsp_types::*;

use crate::backend::documents::DocumentRevision;
use crate::backend::state::Backend;

/// Handle full-document semantic-token requests.
pub(super) async fn handle_semantic_tokens_full(
    backend: &Backend,
    params: SemanticTokensParams,
) -> Result<Option<SemanticTokensResult>> {
    let uri = params.text_document.uri;
    let revision = match DocumentRevision::available(backend, &uri) {
        Some(revision) => revision,
        None => {
            backend
                .client
                .log_message(MessageType::WARNING, format!("Document not found: {}", uri))
                .await;
            return Ok(None);
        }
    };

    let tokens_result = backend
        .language_services
        .with_semantic_tokens_provider(|provider| {
            provider.semantic_tokens_full(&revision.line_index())
        });

    let response = match tokens_result {
        Ok(tokens) => Some(SemanticTokensResult::Tokens(SemanticTokens {
            result_id: None,
            data: tokens,
        })),
        Err(e) => {
            backend
                .client
                .log_message(MessageType::ERROR, format!("Semantic tokens error: {}", e))
                .await;
            None
        }
    };
    Ok(revision.with_current(backend, |_| response).flatten())
}

/// Handle range semantic-token requests.
pub(super) async fn handle_semantic_tokens_range(
    backend: &Backend,
    params: SemanticTokensRangeParams,
) -> Result<Option<SemanticTokensRangeResult>> {
    let uri = params.text_document.uri;
    let revision = match DocumentRevision::available(backend, &uri) {
        Some(revision) => revision,
        None => return Ok(None),
    };

    let index = revision.line_index();
    let start_offset = index.position_to_offset(params.range.start);
    let end_offset = index.position_to_offset(params.range.end);

    let tokens_result = backend
        .language_services
        .with_semantic_tokens_provider(|provider| {
            provider.semantic_tokens_range(&index, start_offset, end_offset)
        });

    let response = match tokens_result {
        Ok(tokens) => Some(SemanticTokensRangeResult::Tokens(SemanticTokens {
            result_id: None,
            data: tokens,
        })),
        Err(e) => {
            backend
                .client
                .log_message(
                    MessageType::ERROR,
                    format!("Semantic tokens range error: {}", e),
                )
                .await;
            None
        }
    };
    Ok(revision.with_current(backend, |_| response).flatten())
}
