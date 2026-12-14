//! Text/document request-family routing for the LSP backend.
//!
//! This module groups the remaining text/document request handlers behind a
//! small service composition root so request routing shares context-resolution
//! helpers instead of open-coding document, CST, and `ChatFile` lookup in
//! separate thin wrapper modules.

use tower_lsp::jsonrpc::Result;
use tower_lsp::lsp_types::*;

use crate::backend::diagnostics::SyntaxAnalysis;
use crate::backend::documents::{AnalyzedRevision, DocumentRevision, RevisionResponse};
use crate::backend::features;
use crate::backend::state::Backend;

use super::goto_definition;

/// Composition root for text/document request-family services.
struct TextDocumentServices {
    document_features: DocumentFeatureService,
    interaction_features: InteractionFeatureService,
    navigation: NavigationRequestService,
}

impl TextDocumentServices {
    /// Create the stateless request-family services.
    fn new() -> Self {
        Self {
            document_features: DocumentFeatureService,
            interaction_features: InteractionFeatureService,
            navigation: NavigationRequestService,
        }
    }
}

/// Service for text/document features that depend on document text or parsed models.
struct DocumentFeatureService;

impl DocumentFeatureService {
    fn handle_code_action(
        &self,
        backend: &Backend,
        params: CodeActionParams,
    ) -> Result<Option<CodeActionResponse>> {
        let Some(support) = backend.versioned_edits.get().and_then(Option::as_ref) else {
            return Ok(None);
        };
        let Some(revision) =
            crate::backend::diagnostics::document_diagnostics(backend, &params.text_document.uri)?
        else {
            return Ok(None);
        };

        let Some(scope) =
            features::QuickFixScope::admit(&revision, params.range, params.context.only.as_deref())
        else {
            return Ok(None);
        };

        backend
            .language_services
            .with_parser(|parser| {
                let prepared = features::prepare_code_actions(scope, parser);
                prepared.finish(backend, support)
            })
            .map_err(|error| tower_lsp::jsonrpc::Error::invalid_params(error.to_string()))?
    }

    fn handle_inlay_hint(
        &self,
        backend: &Backend,
        params: InlayHintParams,
    ) -> Result<Option<Vec<InlayHint>>> {
        let Some(context) = AnalyzedRevision::resolve(backend, &params.text_document.uri)
            .map_err(|error| tower_lsp::jsonrpc::Error::invalid_params(error.to_string()))?
        else {
            return Ok(None);
        };

        let Some(hints) = context.project(backend, |current| {
            features::generate_alignment_hints(current.analysis(), params.range)
        }) else {
            return Ok(None);
        };
        if hints.is_empty() {
            Ok(None)
        } else {
            Ok(Some(hints))
        }
    }

    fn handle_selection_range(
        &self,
        backend: &Backend,
        params: SelectionRangeParams,
    ) -> Result<Option<Vec<SelectionRange>>> {
        let Some(revision) = DocumentRevision::available(backend, &params.text_document.uri) else {
            return Ok(None);
        };

        Ok(revision.with_current(backend, |_| {
            features::selection_range(&revision.line_index(), &params.positions)
        }))
    }

    fn handle_on_type_formatting(
        &self,
        backend: &Backend,
        params: DocumentOnTypeFormattingParams,
    ) -> Result<Option<Vec<TextEdit>>> {
        let position = params.text_document_position.position;
        let ch = params.ch;
        let uri = params.text_document_position.text_document.uri;
        let Some(response) = RevisionResponse::prepare(backend, &uri, |revision| {
            Ok(features::on_type_formatting(
                &revision.line_index(),
                position,
                &ch,
            ))
        })?
        else {
            return Ok(None);
        };

        response.finish(backend)
    }

    fn handle_document_link(
        &self,
        backend: &Backend,
        params: DocumentLinkParams,
    ) -> Result<Option<Vec<DocumentLink>>> {
        let uri = params.text_document.uri;
        let Some(links) =
            crate::backend::chat_file_cache::with_current_analysis(backend, &uri, |analysis| {
                features::document_links(&uri, analysis)
            })
            .map_err(|error| tower_lsp::jsonrpc::Error::invalid_params(error.to_string()))?
        else {
            return Ok(None);
        };
        if links.is_empty() {
            Ok(None)
        } else {
            Ok(Some(links))
        }
    }
}

/// Service for interactive text/document features that depend on the current cursor position.
struct InteractionFeatureService;

impl InteractionFeatureService {
    fn handle_hover(&self, backend: &Backend, params: HoverParams) -> Result<Option<Hover>> {
        let position = params.text_document_position_params.position;
        let uri = params.text_document_position_params.text_document.uri;
        let Some(context) = AnalyzedRevision::resolve(backend, &uri)
            .map_err(|error| tower_lsp::jsonrpc::Error::invalid_params(error.to_string()))?
            .and_then(AnalyzedRevision::with_syntax)
        else {
            return Ok(None);
        };

        Ok(context
            .project(backend, |current| {
                features::hover(
                    &SyntaxAnalysis::from_revision(current),
                    position,
                    current.parse_state(),
                )
            })
            .flatten())
    }

    fn handle_completion(
        &self,
        backend: &Backend,
        params: CompletionParams,
    ) -> Result<Option<CompletionResponse>> {
        let position = params.text_document_position.position;
        let uri = params.text_document_position.text_document.uri;
        let Some(response) = RevisionResponse::prepare(backend, &uri, |revision| {
            let context = AnalyzedRevision::from_revision(revision.clone(), backend)
                .map_err(|error| tower_lsp::jsonrpc::Error::invalid_params(error.to_string()))?;
            let Some(syntax) = context.analysis().syntax() else {
                return Ok(None);
            };
            Ok(features::completion(&syntax, position))
        })?
        else {
            return Ok(None);
        };
        response.finish(backend)
    }

    fn handle_document_highlight(
        &self,
        backend: &Backend,
        params: DocumentHighlightParams,
    ) -> Result<Option<Vec<DocumentHighlight>>> {
        let position = params.text_document_position_params.position;
        let Some(context) = AnalyzedRevision::resolve(
            backend,
            &params.text_document_position_params.text_document.uri,
        )
        .map_err(|error| tower_lsp::jsonrpc::Error::invalid_params(error.to_string()))?
        .and_then(AnalyzedRevision::with_syntax) else {
            return Ok(None);
        };

        Ok(context
            .project(backend, |current| {
                features::document_highlights(&SyntaxAnalysis::from_revision(current), position)
            })
            .flatten())
    }

    fn handle_linked_editing_range(
        &self,
        backend: &Backend,
        params: LinkedEditingRangeParams,
    ) -> Result<Option<LinkedEditingRanges>> {
        let position = params.text_document_position_params.position;
        let uri = params.text_document_position_params.text_document.uri;
        let Some(response) = RevisionResponse::prepare(backend, &uri, |revision| {
            let Some(context) = AnalyzedRevision::from_revision(revision.clone(), backend)
                .map_err(|error| tower_lsp::jsonrpc::Error::invalid_params(error.to_string()))?
                .with_syntax()
            else {
                return Ok(None);
            };
            Ok(features::linked_editing_ranges(
                &crate::backend::diagnostics::SyntaxAnalysis::from_revision(&context),
                position,
            ))
        })?
        else {
            return Ok(None);
        };
        response.finish(backend)
    }
}

/// Service for navigation and rename features over one text document.
struct NavigationRequestService;

impl NavigationRequestService {
    fn handle_references(
        &self,
        backend: &Backend,
        params: ReferenceParams,
    ) -> Result<Option<Vec<Location>>> {
        let position = params.text_document_position.position;
        let include_declaration = params.context.include_declaration;
        let Some(context) =
            AnalyzedRevision::resolve(backend, &params.text_document_position.text_document.uri)
                .map_err(|error| tower_lsp::jsonrpc::Error::invalid_params(error.to_string()))?
                .and_then(AnalyzedRevision::with_syntax)
        else {
            return Ok(None);
        };

        Ok(context
            .project(backend, |current| {
                features::references::references(
                    &crate::backend::diagnostics::SyntaxAnalysis::from_revision(current),
                    current.uri(),
                    position,
                    include_declaration,
                )
            })
            .flatten())
    }

    fn handle_prepare_rename(
        &self,
        backend: &Backend,
        params: TextDocumentPositionParams,
    ) -> Result<Option<PrepareRenameResponse>> {
        if backend
            .versioned_edits
            .get()
            .and_then(Option::as_ref)
            .is_none()
        {
            return Ok(None);
        }
        let Some(revision) =
            crate::backend::diagnostics::document_diagnostics(backend, &params.text_document.uri)?
        else {
            return Ok(None);
        };
        let Some(syntax) = revision.syntax() else {
            return Ok(None);
        };
        let prepared = features::rename::prepare_rename(syntax.view(), params.position);
        revision.with_current(backend, |_| prepared).ok_or_else(|| {
            tower_lsp::jsonrpc::Error::new(tower_lsp::jsonrpc::ErrorCode::ContentModified)
        })
    }

    fn handle_rename(
        &self,
        backend: &Backend,
        params: RenameParams,
    ) -> Result<Option<WorkspaceEdit>> {
        let Some(support) = backend.versioned_edits.get().and_then(Option::as_ref) else {
            return Ok(None);
        };
        let Some(revision) = crate::backend::diagnostics::document_diagnostics(
            backend,
            &params.text_document_position.text_document.uri,
        )?
        else {
            return Ok(None);
        };
        let Some(syntax) = revision.syntax() else {
            return Ok(None);
        };
        let prepared = features::rename::prepare_rename_edit(
            syntax,
            params.text_document_position.position,
            &params.new_name,
        );
        prepared.finish(backend, support)
    }

    fn handle_goto_definition(
        &self,
        backend: &Backend,
        params: GotoDefinitionParams,
    ) -> Result<Option<GotoDefinitionResponse>> {
        let position = params.text_document_position_params.position;
        let Some(context) = AnalyzedRevision::resolve(
            backend,
            &params.text_document_position_params.text_document.uri,
        )
        .map_err(|error| tower_lsp::jsonrpc::Error::invalid_params(error.to_string()))?
        .and_then(AnalyzedRevision::with_syntax) else {
            return Ok(None);
        };

        Ok(context
            .project(backend, |current| {
                goto_definition::goto_definition(
                    &SyntaxAnalysis::from_revision(current),
                    current.uri(),
                    position,
                )
            })
            .flatten())
    }
}

pub(super) async fn handle_hover(backend: &Backend, params: HoverParams) -> Result<Option<Hover>> {
    TextDocumentServices::new()
        .interaction_features
        .handle_hover(backend, params)
}

pub(super) async fn handle_code_action(
    backend: &Backend,
    params: CodeActionParams,
) -> Result<Option<CodeActionResponse>> {
    TextDocumentServices::new()
        .document_features
        .handle_code_action(backend, params)
}

pub(super) async fn handle_completion(
    backend: &Backend,
    params: CompletionParams,
) -> Result<Option<CompletionResponse>> {
    TextDocumentServices::new()
        .interaction_features
        .handle_completion(backend, params)
}

pub(super) async fn handle_inlay_hint(
    backend: &Backend,
    params: InlayHintParams,
) -> Result<Option<Vec<InlayHint>>> {
    TextDocumentServices::new()
        .document_features
        .handle_inlay_hint(backend, params)
}

pub(super) async fn handle_document_highlight(
    backend: &Backend,
    params: DocumentHighlightParams,
) -> Result<Option<Vec<DocumentHighlight>>> {
    TextDocumentServices::new()
        .interaction_features
        .handle_document_highlight(backend, params)
}

pub(super) async fn handle_references(
    backend: &Backend,
    params: ReferenceParams,
) -> Result<Option<Vec<Location>>> {
    TextDocumentServices::new()
        .navigation
        .handle_references(backend, params)
}

pub(super) async fn handle_prepare_rename(
    backend: &Backend,
    params: TextDocumentPositionParams,
) -> Result<Option<PrepareRenameResponse>> {
    TextDocumentServices::new()
        .navigation
        .handle_prepare_rename(backend, params)
}

pub(super) async fn handle_rename(
    backend: &Backend,
    params: RenameParams,
) -> Result<Option<WorkspaceEdit>> {
    TextDocumentServices::new()
        .navigation
        .handle_rename(backend, params)
}

pub(super) async fn handle_goto_definition(
    backend: &Backend,
    params: GotoDefinitionParams,
) -> Result<Option<GotoDefinitionResponse>> {
    TextDocumentServices::new()
        .navigation
        .handle_goto_definition(backend, params)
}

pub(super) async fn handle_selection_range(
    backend: &Backend,
    params: SelectionRangeParams,
) -> Result<Option<Vec<SelectionRange>>> {
    TextDocumentServices::new()
        .document_features
        .handle_selection_range(backend, params)
}

pub(super) async fn handle_linked_editing_range(
    backend: &Backend,
    params: LinkedEditingRangeParams,
) -> Result<Option<LinkedEditingRanges>> {
    TextDocumentServices::new()
        .interaction_features
        .handle_linked_editing_range(backend, params)
}

pub(super) async fn handle_on_type_formatting(
    backend: &Backend,
    params: DocumentOnTypeFormattingParams,
) -> Result<Option<Vec<TextEdit>>> {
    TextDocumentServices::new()
        .document_features
        .handle_on_type_formatting(backend, params)
}

pub(super) async fn handle_document_link(
    backend: &Backend,
    params: DocumentLinkParams,
) -> Result<Option<Vec<DocumentLink>>> {
    TextDocumentServices::new()
        .document_features
        .handle_document_link(backend, params)
}
