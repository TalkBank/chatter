//! Utterance metadata queries for `talkbank/getUtterances`.

use serde::Serialize;
use talkbank_model::model::{DependentTier, Line};

use crate::backend::documents::AnalyzedRevision;
use crate::backend::execute_commands::DocumentUriRequest;
use crate::backend::state::Backend;

use crate::backend::chat_file_cache::with_required_analysis;

/// Minimal utterance information returned to coder mode.
#[derive(Serialize)]
struct UtteranceInfo<'source> {
    /// Zero-based line number for the main tier.
    line: usize,
    /// Speaker code for the utterance.
    speaker: &'source str,
    /// Whether the utterance already has a `%cod` tier.
    has_cod: bool,
}

/// Handle `talkbank/getUtterances`.
pub(crate) fn handle_get_utterances(
    backend: &Backend,
    request: &DocumentUriRequest,
) -> Result<serde_json::Value, crate::backend::LspBackendError> {
    with_required_analysis(backend, &request.uri, |document| {
        let utterances = extract_utterances(document)?;
        serde_json::to_value(&utterances).map_err(Into::into)
    })
}

/// Extract zero-based line, speaker, and `%cod` presence for each utterance.
fn extract_utterances(
    document: &AnalyzedRevision,
) -> Result<Vec<UtteranceInfo<'_>>, crate::backend::LspBackendError> {
    let chat_file = document.file();
    let line_index = document.line_index();
    chat_file
        .lines()
        .iter()
        .enumerate()
        .filter_map(|(index, line)| {
            if let Line::Utterance(utterance) = line {
                let location = utterance
                    .main
                    .location
                    .span()
                    .ok_or(crate::backend::LspBackendError::UnlocatedModelLine { index });

                let has_cod = utterance
                    .dependent_tiers
                    .iter()
                    .any(|dt| matches!(&dt.tier, DependentTier::Cod(_)));

                Some(location.map(|span| UtteranceInfo {
                    line: line_index.byte_to_line(span.start()),
                    speaker: utterance.main.speaker.as_str(),
                    has_cod,
                }))
            } else {
                None
            }
        })
        .collect()
}
