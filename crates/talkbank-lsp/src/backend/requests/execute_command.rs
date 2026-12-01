//! Execute-command request dispatch for the LSP backend.

use crate::backend::LspBackendError;
use serde_json::Value;
use tower_lsp::jsonrpc::{Error, ErrorCode, Result as RpcResult};
use tower_lsp::lsp_types::ExecuteCommandParams;

use crate::backend::execute_commands::{
    DocumentCommandRequest, DocumentPositionRequest, DocumentUriRequest, ExecuteCommandName,
    ExecuteCommandRequest,
};
use crate::backend::state::Backend;
use crate::backend::{chat_ops::ChatOpsCommandService, participants::ParticipantCommandService};

use super::alignment_sidecar;
use crate::backend::chat_file_cache::with_required_analysis;

/// Composition root for execute-command feature services.
struct ExecuteCommandServices {
    documents: DocumentCommandService,
    participants: ParticipantCommandService,
    chat_ops: ChatOpsCommandService,
}

impl ExecuteCommandServices {
    /// Create the stateless service set used to route execute-command requests.
    fn new() -> Self {
        Self {
            documents: DocumentCommandService,
            participants: ParticipantCommandService,
            chat_ops: ChatOpsCommandService,
        }
    }

    /// Route one typed execute-command request to its feature service.
    fn dispatch(
        &self,
        backend: &Backend,
        request: ExecuteCommandRequest,
    ) -> Result<Value, LspBackendError> {
        match request {
            ExecuteCommandRequest::Documents(request) => self.documents.dispatch(backend, request),
            ExecuteCommandRequest::Participants(request) => {
                self.participants.dispatch(backend, request)
            }
            ExecuteCommandRequest::ChatOps(request) => self.chat_ops.dispatch(backend, request),
        }
    }
}

/// Service object for document-local graph and alignment commands.
struct DocumentCommandService;

impl DocumentCommandService {
    /// Dispatch one document-command request.
    fn dispatch(
        &self,
        backend: &Backend,
        request: DocumentCommandRequest,
    ) -> Result<Value, LspBackendError> {
        match request {
            DocumentCommandRequest::ShowDependencyGraph(request) => {
                self.handle_dependency_graph_command(backend, &request)
            }
            DocumentCommandRequest::GetAlignmentSidecar(request) => {
                self.handle_alignment_sidecar_command(backend, &request)
            }
        }
    }

    /// Resolve an alignment-sidecar request against one open document.
    fn handle_alignment_sidecar_command(
        &self,
        backend: &Backend,
        request: &DocumentUriRequest,
    ) -> Result<Value, LspBackendError> {
        with_required_analysis(backend, &request.uri, |document| {
            let sidecar = alignment_sidecar::build_alignment_sidecar(document);
            serde_json::to_value(sidecar).map_err(Into::into)
        })
    }

    /// Resolve a dependency-graph request at one cursor position.
    fn handle_dependency_graph_command(
        &self,
        backend: &Backend,
        request: &DocumentPositionRequest,
    ) -> Result<Value, LspBackendError> {
        with_required_analysis(backend, &request.uri, |document| {
            document
                .analysis()
                .with_dependency_graph(request.position, |response| serde_json::to_value(response))?
                .map_err(Into::into)
        })
    }
}

/// Admission, supersession and execution failures have distinct protocol meanings.
/// None can be serialized as a successful command payload by a feature service.
enum CommandFailure {
    Admission(LspBackendError),
    SupersededRevision,
    Execution {
        command: ExecuteCommandName,
        source: LspBackendError,
    },
}

impl CommandFailure {
    /// Classify a dispatched command's failure. A document refused because it
    /// has parse errors is refused at admission (-32602), like a malformed
    /// request. Superseded revisions require ContentModified response admission.
    /// Remaining failures happened while the command ran.
    fn of_dispatch(command: ExecuteCommandName, source: LspBackendError) -> Self {
        use LspBackendError as E;
        match source {
            E::DocumentHasParseErrors { .. } => Self::Admission(source),
            E::DocumentNoLongerCurrent => Self::SupersededRevision,
            E::UnrepresentableSearchMatch { .. }
            | E::InvalidSourceSpan { .. }
            | E::ParticipantDeclaration(_)
            | E::MissingTier { .. }
            | E::AlignmentMetadataMissing
            | E::TierAlignmentMissing { .. }
            | E::Graph(_)
            | E::HighlightFailed { .. }
            | E::ParseFailure { .. }
            | E::UnreportedRecovery(_)
            | E::UnlocatedModelLine { .. }
            | E::LanguageServicesUnavailable(_)
            | E::DocumentNotFound
            | E::NoUtteranceAtPosition
            | E::InvalidRegex { .. }
            | E::JsonSerializeFailed { .. }
            | E::InvalidUriParse { .. }
            | E::UriNotFilePath { .. }
            | E::ExternalServiceFailed { .. }
            | E::UnknownCommand { .. }
            | E::ArgumentMissing { .. }
            | E::ArgumentInvalid { .. } => Self::Execution { command, source },
        }
    }

    fn into_rpc(self) -> Error {
        match self {
            Self::Admission(source) => Error::invalid_params(source.to_string()),
            Self::SupersededRevision => Error::new(ErrorCode::ContentModified),
            Self::Execution { command, source } => {
                let context = match command {
                    ExecuteCommandName::ShowDependencyGraph => "Dependency graph error",
                    ExecuteCommandName::GetAlignmentSidecar => "Sidecar error",
                    ExecuteCommandName::GetParticipants => "Participant error",
                    ExecuteCommandName::FormatIdLine | ExecuteCommandName::FormatBulletLine => {
                        "Format error"
                    }
                    ExecuteCommandName::GetSpeakers => "Speaker error",
                    ExecuteCommandName::FilterDocument => "Filter error",
                    ExecuteCommandName::GetUtterances => "Utterance error",
                    ExecuteCommandName::ScopedFind => "Search error",
                };
                Error {
                    code: ErrorCode::ServerError(-32001),
                    message: format!("{context}: {source}").into(),
                    data: None,
                }
            }
        }
    }
}

/// Decode and dispatch one `workspace/executeCommand` request. This is the only
/// wire projection: feature services return typed domain results all the way here.
pub(super) async fn handle_execute_command(
    backend: &Backend,
    params: ExecuteCommandParams,
) -> RpcResult<Option<Value>> {
    let request = ExecuteCommandRequest::parse(params)
        .map_err(|source| CommandFailure::Admission(source).into_rpc())?;
    let command = request.name();
    ExecuteCommandServices::new()
        .dispatch(backend, request)
        .map(Some)
        .map_err(|source| CommandFailure::of_dispatch(command, source).into_rpc())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards: a superseded custom command serializes the ContentModified JSON-RPC error code -32801.
    /// Kind: wire
    /// Not a type: the closed failure enum isolates supersession, while serde and the protocol library establish the external numeric representation.
    /// State: none, the completed native refusal is projected through the same command error adapter using pure values.
    /// Concurrency: none, no document, parser or transport effect is required for this numeric wire contract.
    #[test]
    fn superseded_command_uses_content_modified() {
        let failure = CommandFailure::of_dispatch(
            ExecuteCommandName::FilterDocument,
            LspBackendError::DocumentNoLongerCurrent,
        );
        let wire = serde_json::to_value(failure.into_rpc()).unwrap();
        assert_eq!(wire["code"], -32801);
    }
}
