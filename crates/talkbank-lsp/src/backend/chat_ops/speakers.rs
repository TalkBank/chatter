//! Speaker extraction for `talkbank/getSpeakers`.

use serde::Serialize;
use talkbank_model::model::ParticipantDeclarationError;
use talkbank_model::model::ReadChatFile;

use crate::backend::state::Backend;

use crate::backend::chat_file_cache::with_required_analysis;
use crate::backend::execute_commands::DocumentUriRequest;

/// One speaker entry returned to the VS Code extension.
#[derive(Serialize)]
struct SpeakerInfo {
    /// CHAT speaker code.
    code: String,
    /// Participant display name.
    name: Option<String>,
    /// Participant role label.
    role: Option<String>,
}

/// Handle `talkbank/getSpeakers`.
pub(crate) fn handle_get_speakers(
    backend: &Backend,
    request: &DocumentUriRequest,
) -> Result<serde_json::Value, crate::backend::LspBackendError> {
    with_required_analysis(backend, &request.uri, |document| {
        let speakers = extract_speakers(document)?;
        serde_json::to_value(speakers).map_err(Into::into)
    })
}

/// Extract speakers only from one admitted shared-model declaration.
fn extract_speakers(
    document: &crate::backend::documents::AnalyzedRevision,
) -> Result<Vec<SpeakerInfo>, ParticipantDeclarationError> {
    Ok(document
        .file()
        .participant_declaration()?
        .iter()
        .map(|participant| SpeakerInfo {
            code: participant.speaker_code.as_str().to_owned(),
            name: participant.name().map(|name| name.as_str().to_owned()),
            role: participant.role().map(|role| role.as_str().to_owned()),
        })
        .collect())
}
