//! Model JSON: the serialization of a valid transcript, and the schema it
//! follows.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
//!
//! # Valid files only
//!
//! [`to_json`] is the one model-JSON writer, and it takes a
//! [`ValidChatFile`]: the proof that the transcript passed validation. A
//! recovered, parse-only or rejected model has no route to it, so public
//! model JSON always describes a valid file. A transcript that is not valid
//! is described by its diagnostics instead
//! ([`crate::diagnostics_wire`]).
//!
//! # Schema
//!
//! The schema is embedded from this crate's `schema/chat-file.schema.json`.
//! `just schema-gen` produces it and the workspace schema from the same
//! model. [`validate_json_string`] (in `schema`, a library check for
//! callers holding JSON text) checks a JSON string against it; the
//! writer does not, because it serializes only a validated model, and the
//! reference-corpus tests check that what it writes conforms.

use talkbank_model::validation::ValidChatFile;
use thiserror::Error;

mod schema;
pub use schema::{is_schema_validation_available, schema_load_error, validate_json_string};

/// The CHAT JSON Schema, embedded at compile time.
pub const SCHEMA_JSON: &str = include_str!("../schema/chat-file.schema.json");

/// Errors that can occur during JSON serialization or validation.
#[derive(Debug, Error)]
pub enum JsonError {
    /// JSON serialization failed
    #[error("JSON serialization failed: {0}")]
    SerializationError(#[from] serde_json::Error),

    /// Schema validation failed
    #[error("JSON schema validation failed: {message}")]
    SchemaValidationError {
        /// Detailed error message describing schema validation failures.
        message: String,
    },

    /// Schema could not be loaded
    #[error("Failed to load JSON schema: {0}")]
    SchemaLoadError(String),
}

/// Result type for JSON operations.
pub type JsonResult<T> = Result<T, JsonError>;

/// How serialized JSON is laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JsonLayout {
    /// Indented, one field per line (the CLI's default).
    Pretty,
    /// Minified on one line (`--compact`).
    Compact,
}

/// Serialize a valid transcript to model JSON.
///
/// The only model-JSON writer. It takes the validity proof, so nothing that
/// failed validation, or was never validated, can be written as JSON.
///
/// # Errors
///
/// Returns an error only if serde serialization fails.
pub fn to_json(file: &ValidChatFile, layout: JsonLayout) -> JsonResult<String> {
    Ok(match layout {
        JsonLayout::Pretty => serde_json::to_string_pretty(file)?,
        JsonLayout::Compact => serde_json::to_string(file)?,
    })
}
