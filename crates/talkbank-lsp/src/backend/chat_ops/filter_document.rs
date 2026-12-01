//! Speaker-based document filtering for `talkbank/filterDocument`.
//!
//! The command returns replacement transcript text, so it is a writer: it
//! takes only an error-free model (a document with parse errors is refused
//! as an admission failure), and every line it returns is copied from the
//! source, by one rule (see [`filter_by_speakers`]).

use std::collections::HashSet;

use crate::backend::chat_file_cache::ErrorFreeRevision;
use talkbank_model::model::Line;

use crate::backend::execute_commands::FilterDocumentRequest;
use crate::backend::state::Backend;

/// Handle `talkbank/filterDocument`.
pub(crate) fn handle_filter_document(
    backend: &Backend,
    request: &FilterDocumentRequest,
) -> Result<serde_json::Value, crate::backend::LspBackendError> {
    let input = ErrorFreeRevision::resolve(backend, &request.uri)?;
    input.project(backend, |input| {
        let selected: HashSet<&str> = request
            .speakers
            .iter()
            .map(|speaker| speaker.as_str())
            .collect();
        Ok(serde_json::Value::String(filter_by_speakers(
            input, &selected,
        )?))
    })
}

/// The last byte offset a model line's source occupies: a header's own span,
/// or an utterance's main tier and dependent tiers. `None` when the line has
/// no source location, which an admitted parse of `text` never produces.
fn source_end(line: &Line) -> Option<usize> {
    match line {
        Line::Header(header) => header.location().span().map(|span| span.end()),
        Line::Record(_) => None,
        Line::Unreadable(line) => line.location().span().map(|span| span.end()),
        Line::Utterance(utterance) => utterance
            .dependent_tiers
            .iter()
            .filter_map(|entry| entry.location().span())
            .chain(utterance.main.location.span())
            .map(|span| span.end())
            .max(),
    }
}

/// Render a filtered copy of the document containing only selected speakers.
///
/// One rule for every line: each model line owns the source lines from the
/// line after the previous model line through its own last source line, so
/// an utterance's block includes the headers that precede it (`@Comment`,
/// `@Bg`) exactly as written, along with its main and dependent tiers. A
/// header block is always kept; an utterance block is kept when its speaker
/// is selected. The kept source lines are joined with `\n`.
///
/// Spans come from parsing `text` itself, so they index it; a model line
/// without a location is a defect and is refused rather than skipped.
fn filter_by_speakers(
    input: &ErrorFreeRevision,
    selected: &HashSet<&str>,
) -> Result<String, crate::backend::LspBackendError> {
    let text = input.source();
    let chat_file = input.file().document();
    let line_index = input.line_index();
    let lines: Vec<&str> = crate::backend::utils::protocol_lines(text)
        .map(|line| line.text())
        .collect();
    let mut output: Vec<&str> = Vec::new();
    // The first source line not yet owned by a model line.
    let mut next_line = 0;

    for (index, model_line) in chat_file.lines().iter().enumerate() {
        let end = source_end(model_line)
            .ok_or(crate::backend::LspBackendError::UnlocatedModelLine { index })?;
        // A span's end is exclusive and usually just past a line ending, so
        // the line holding its last byte is the line it ends on.
        let last_line = line_index
            .byte_to_line(end.saturating_sub(1))
            .min(lines.len().saturating_sub(1));
        let keep = match model_line {
            // A refused line has no speaker to filter by; it is kept, so
            // the filtered view still shows what could not be read.
            Line::Header(_) | Line::Unreadable(_) | Line::Record(_) => true,
            Line::Utterance(utterance) => selected.contains(utterance.main.speaker.as_str()),
        };
        if keep && next_line <= last_line {
            output.extend(&lines[next_line..=last_line]);
        }
        next_line = next_line.max(last_line + 1);
    }

    Ok(output.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards: selected source blocks preserve doubled whitespace, preceding comments and dependent tiers, omit an unselected speaker's utterance, and withhold the projected result after session replacement.
    /// Kind: contract
    /// Not a type: the private writer owner binds source and parse admission, while the exact byte ownership and speaker-selection algorithm still require observation.
    /// State: one local backend admits the existing literal through the same open-document writer constructor as the command.
    /// Concurrency: one immutable local document, with no filesystem, timer or subprocess resource.
    #[test]
    fn every_kept_line_is_a_source_line() {
        let text = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child, MOT Mother\n@ID:\teng|corpus|CHI|||||Target_Child|||\n@ID:\teng|corpus|MOT|||||Mother|||\n@Comment:\tbefore  chi\n*CHI:\thello .\n%com:\tnote\n@Comment:\tbefore mot\n*MOT:\tbye .\n@End\n";
        let (service, _socket) = tower_lsp::LspService::new(Backend::new);
        let backend = service.inner();
        let uri = tower_lsp::lsp_types::Url::parse("file:///filter-source.cha").unwrap();
        backend.documents.insert(
            uri.clone(),
            crate::backend::documents::DocumentSession::Synchronized(std::sync::Arc::new(
                crate::backend::documents::OpenDocument::new(uri.clone(), text.into(), 1),
            )),
        );
        let input = ErrorFreeRevision::resolve(backend, &uri).unwrap();
        let chi = filter_by_speakers(&input, &HashSet::from(["CHI"])).expect("located");
        assert_eq!(
            chi,
            "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child, MOT Mother\n@ID:\teng|corpus|CHI|||||Target_Child|||\n@ID:\teng|corpus|MOT|||||Mother|||\n@Comment:\tbefore  chi\n*CHI:\thello .\n%com:\tnote\n@Comment:\tbefore mot\n@End"
        );
        assert!(matches!(
            input.project(backend, |_| {
                backend.documents.remove(&uri);
                Ok(())
            }),
            Err(crate::backend::LspBackendError::DocumentNoLongerCurrent)
        ));
    }
}
