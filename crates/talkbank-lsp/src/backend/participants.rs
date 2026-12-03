//! Participant data handlers for the LSP.
//!
//! Provides `talkbank/getParticipants` and `talkbank/formatIdLine` execute-command
//! handlers. These delegate CHAT parsing and serialization to the Rust model so the
//! TypeScript side remains a thin UI layer.

use serde::Serialize;
use serde_json::Value;
use talkbank_model::model::{IDHeader, IdFieldsRead, LanguageCode, LanguageCodes, Line};

use super::LspBackendError;
use super::execute_commands::{DocumentUriRequest, IdLineFieldsRequest, ParticipantCommandRequest};
use super::state::Backend;

/// Feature-oriented execute-command service for participant commands.
pub(crate) struct ParticipantCommandService;

impl ParticipantCommandService {
    /// Dispatch one participant-family execute-command request.
    pub(crate) fn dispatch(
        &self,
        backend: &Backend,
        request: ParticipantCommandRequest,
    ) -> Result<Value, LspBackendError> {
        match request {
            ParticipantCommandRequest::GetParticipants(request) => {
                handle_get_participants(backend, &request)
            }
            ParticipantCommandRequest::FormatIdLine(request) => handle_format_id_line(&request),
        }
    }
}

/// JSON-serializable participant entry returned by `talkbank/getParticipants`.
#[derive(Serialize)]
struct ParticipantEntry {
    /// 0-based line number of the `@ID` header in the document.
    line: usize,
    /// The ten pipe-delimited `@ID` fields as plain strings.
    fields: ParticipantFields,
}

/// The ten fields of an `@ID` line, all as plain strings for the webview.
#[derive(Serialize)]
struct ParticipantFields {
    /// Language code field.
    language: String,
    /// Corpus name field.
    corpus: String,
    /// Speaker code field.
    speaker: String,
    /// Age field.
    age: String,
    /// Sex field.
    sex: String,
    /// Group field.
    group: String,
    /// SES field.
    ses: String,
    /// Role field.
    role: String,
    /// Education field.
    education: String,
    /// Custom field.
    custom: String,
}

/// Handle `talkbank/getParticipants`, extract participant `@ID` data from a parsed document.
///
/// Returns: JSON array of `ParticipantEntry`.
pub(crate) fn handle_get_participants(
    backend: &Backend,
    request: &DocumentUriRequest,
) -> Result<Value, LspBackendError> {
    crate::backend::chat_file_cache::with_required_analysis(backend, &request.uri, |document| {
        let entries = extract_participant_entries(document)?;
        serde_json::to_value(entries).map_err(Into::into)
    })
}

/// Handle `talkbank/formatIdLine`, construct a canonical `@ID` line from field values.
///
/// Returns: JSON string containing the formatted `@ID` line.
pub(crate) fn handle_format_id_line(
    request: &IdLineFieldsRequest,
) -> Result<Value, LspBackendError> {
    let id_header = build_id_header(request)?;
    let formatted = id_header.to_string();

    Ok(Value::String(formatted))
}

/// Build an `IDHeader` from user-provided plain string fields.
///
/// # Errors
///
/// Returns [`LspBackendError::ArgumentInvalid`] when the `language` field is
/// empty: `LanguageCode` construction is fallible on empty input, and the
/// language here is a user-typed webview field, so the failure surfaces as a
/// normal command-argument validation error instead of tearing down the
/// server (the previous panicking constructor crashed here on an empty
/// language field).
fn build_id_header(input: &IdLineFieldsRequest) -> Result<IDHeader, LspBackendError> {
    let language =
        LanguageCode::new(&input.language).map_err(|error| LspBackendError::ArgumentInvalid {
            label: "language",
            reason: error.to_string(),
        })?;
    // The fields arrive as the text a person typed, which is what a parser
    // reads too, so the header is built by the parsers' one builder: an
    // empty speaker, role or corpus is a blank required field, an empty
    // optional field is absent, and a role outside CHAT's vocabulary is
    // kept for validation to flag.
    Ok(IDHeader::from_read(IdFieldsRead {
        language: LanguageCodes::new(vec![language]).into(),
        corpus: Some(&input.corpus),
        speaker: &input.speaker,
        age: Some(&input.age),
        sex: Some(&input.sex),
        group: Some(&input.group),
        ses: Some(&input.ses),
        role: &input.role,
        education: Some(&input.education),
        custom: Some(&input.custom),
    }))
}

/// Extract participant entries with line numbers from the parsed `ChatFile`.
fn extract_participant_entries(
    document: &super::documents::AnalyzedRevision,
) -> Result<Vec<ParticipantEntry>, LspBackendError> {
    let chat_file = document.file();
    let line_index = document.line_index();

    chat_file
        .lines()
        .iter()
        .enumerate()
        .filter_map(|(index, line)| {
            let Line::Header(header) = line else {
                return None;
            };
            let location = header.location();
            let id = header.header().as_id()?;
            Some(
                location
                    .span()
                    .ok_or(LspBackendError::UnlocatedModelLine { index })
                    .map(|span| ParticipantEntry {
                        line: line_index.byte_to_line(span.start()),
                        fields: id_header_to_fields(id),
                    }),
            )
        })
        .collect()
}

/// Convert an `IDHeader` to plain string fields for the webview.
fn id_header_to_fields(id: &IDHeader) -> ParticipantFields {
    ParticipantFields {
        language: id
            .language
            .iter()
            .map(|c| c.as_str())
            .collect::<Vec<_>>()
            .join(", "),
        corpus: id.corpus.as_written().to_string(),
        speaker: id.speaker.as_written().to_string(),
        age: id
            .age
            .as_ref()
            .map_or(String::new(), |a| a.as_str().to_string()),
        sex: id
            .sex
            .as_ref()
            .map_or(String::new(), |s| s.as_str().to_string()),
        group: id
            .group
            .as_ref()
            .map_or(String::new(), |g| g.as_str().to_string()),
        ses: id.ses.as_ref().map_or(String::new(), |s| s.as_str()),
        role: id.role.as_written().to_string(),
        education: id
            .education
            .as_ref()
            .map_or(String::new(), |e| e.as_str().to_string()),
        custom: id
            .custom_field
            .as_ref()
            .map_or(String::new(), |c| c.as_str().to_string()),
    }
}
