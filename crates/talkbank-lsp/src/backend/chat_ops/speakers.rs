//! Speaker extraction for `talkbank/getSpeakers`.

use serde::Serialize;
use talkbank_model::model::ReadChatFile;

use crate::backend::state::Backend;

use crate::backend::chat_file_cache::with_required_analysis;
use crate::backend::execute_commands::DocumentUriRequest;

/// One speaker entry returned to the VS Code extension.
#[derive(Serialize)]
struct SpeakerInfo<'source> {
    /// CHAT speaker code.
    code: &'source str,
    /// Participant display name.
    name: Option<&'source str>,
    /// Participant role label.
    role: Option<&'source str>,
}

/// Handle `talkbank/getSpeakers`.
pub(crate) fn handle_get_speakers(
    backend: &Backend,
    request: &DocumentUriRequest,
) -> Result<serde_json::Value, crate::backend::LspBackendError> {
    with_required_analysis(backend, &request.uri, |document| {
        let file = document.file();
        let speakers: Vec<_> = file
            .participant_declaration()?
            .iter()
            .map(|participant| SpeakerInfo {
                code: participant.speaker_code.as_str(),
                name: participant.name().map(|name| name.as_str()),
                role: participant.role().map(|role| role.as_str()),
            })
            .collect();
        serde_json::to_value(speakers).map_err(Into::into)
    })
}
