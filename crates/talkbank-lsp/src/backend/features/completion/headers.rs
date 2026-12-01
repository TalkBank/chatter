//! Header suggestions admitted as nonempty literals during compilation.

use super::{HeaderCompletionSite, header_name};
use tower_lsp::lsp_types::*;

/// Only this module constructs a template. Every literal enters through the
/// constant admission below before a protocol item can use its required fields.
struct HeaderTemplate {
    label: &'static str,
    detail: &'static str,
}

macro_rules! header {
    ($label:literal, $detail:literal) => {{
        const TEMPLATE: HeaderTemplate = {
            assert!(
                !$label.is_empty(),
                "header completion label must be nonempty"
            );
            assert!(
                !$detail.is_empty(),
                "header completion detail must be nonempty"
            );
            HeaderTemplate {
                label: $label,
                detail: $detail,
            }
        };
        TEMPLATE
    }};
}

const HEADERS: &[HeaderTemplate] = &[
    header!("@Begin", "Start of transcript"),
    header!("@End", "End of transcript"),
    header!("@UTF8", "UTF-8 encoding declaration"),
    header!("@Languages:\t", "Language(s) of the transcript"),
    header!("@Participants:\t", "Participant declarations"),
    header!(
        "@ID:\t",
        "Participant identification (language|corpus|code|age|sex|||role|||)"
    ),
    header!("@Media:\t", "Associated media file"),
    header!("@Date:\t", "Recording date (DD-MMM-YYYY)"),
    header!("@Location:\t", "Recording location"),
    header!("@Situation:\t", "Recording situation description"),
    header!("@Comment:\t", "General comment"),
    header!("@Transcriber:\t", "Transcriber name"),
    header!("@Coder:\t", "Coder name"),
    header!("@Activities:\t", "Activities in the session"),
    header!("@Options:\t", "Transcript options (CA, multi)"),
    header!("@Bg:\t", "Begin gem (activity section)"),
    header!("@Eg:\t", "End gem (activity section)"),
    header!("@Birth of ", "Birth date for participant"),
    header!("@Birthplace of ", "Birthplace for participant"),
    header!("@L1 of ", "First language of participant"),
    header!("@Number:\t", "Number of participants in transcript"),
    header!("@Recording Quality:\t", "Quality of the recording"),
    header!("@Room Layout:\t", "Layout of the recording room"),
    header!("@Tape Location:\t", "Location on tape"),
    header!("@Time Duration:\t", "Duration of the session"),
    header!("@Time Start:\t", "Start time of the session"),
    header!("@Transcription:\t", "Transcription status (full, partial)"),
    header!("@Warning:\t", "Warning note"),
];

pub(super) fn matches_prefix(prefix: &str) -> bool {
    HEADERS
        .iter()
        .any(|template| template.label.starts_with(prefix))
}

pub(super) fn matches_name(name: &str) -> bool {
    HEADERS
        .iter()
        .any(|template| header_name(template.label) == name)
}

/// Complete header names after `@`.
pub(super) fn complete_header(site: HeaderCompletionSite) -> Vec<CompletionItem> {
    HEADERS
        .iter()
        .map(|template| CompletionItem {
            label: template.label.to_owned(),
            kind: Some(CompletionItemKind::KEYWORD),
            detail: Some(template.detail.to_owned()),
            text_edit: Some(CompletionTextEdit::Edit(match site {
                HeaderCompletionSite::Name(range) => TextEdit {
                    range,
                    new_text: header_name(template.label).to_owned(),
                },
                HeaderCompletionSite::Draft(range) => TextEdit {
                    range,
                    new_text: template.label.to_owned(),
                },
            })),
            ..Default::default()
        })
        .collect()
}
