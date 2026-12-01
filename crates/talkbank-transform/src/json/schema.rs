//! Checking JSON text against the embedded CHAT schema: a library check for
//! callers that hold model JSON from elsewhere. `chatter to-json` does not
//! run it, since its writer serializes only a validated model.

use std::sync::LazyLock;

use super::{JsonError, JsonResult, SCHEMA_JSON};

/// Compiled JSON schema validator (loaded once, reused for all validations).
static SCHEMA_VALIDATOR: LazyLock<Result<jsonschema::Validator, String>> =
    LazyLock::new(load_schema_validator);

/// Load and compile the JSON schema validator from the embedded schema.
fn load_schema_validator() -> Result<jsonschema::Validator, String> {
    let schema_value: serde_json::Value = serde_json::from_str(SCHEMA_JSON)
        .map_err(|e| format!("Failed to parse schema JSON: {e}"))?;
    jsonschema::validator_for(&schema_value).map_err(|e| format!("Failed to compile schema: {e}"))
}

/// Validate a JSON string against the schema.
///
/// This is useful when you already have a JSON string and want to validate it.
pub fn validate_json_string(json_string: &str) -> JsonResult<()> {
    let validator = SCHEMA_VALIDATOR
        .as_ref()
        .map_err(|e| JsonError::SchemaLoadError(e.clone()))?;

    let json_value: serde_json::Value = serde_json::from_str(json_string)?;

    // Use iter_errors to get all validation errors
    let error_messages: Vec<String> = validator
        .iter_errors(&json_value)
        .map(|e| format!("  - {}: {}", e.instance_path(), e))
        .collect();

    if !error_messages.is_empty() {
        return Err(JsonError::SchemaValidationError {
            message: format!(
                "JSON does not conform to schema:\n{}",
                error_messages.join("\n")
            ),
        });
    }

    Ok(())
}

/// Check if schema validation is available.
///
/// Returns `true` if the schema was loaded successfully and validation can be performed.
/// Returns `false` if the schema couldn't be loaded (validation will fail).
pub fn is_schema_validation_available() -> bool {
    SCHEMA_VALIDATOR.is_ok()
}

/// Get the schema load error, if any.
///
/// Returns `None` if schema loaded successfully, or `Some(error_message)` if it failed.
pub fn schema_load_error() -> Option<&'static str> {
    SCHEMA_VALIDATOR.as_ref().err().map(|s| s.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Test concurrency talkbank-transform-json-isolation: parallel calls share only thread-safe
    // immutable schema initialization and borrow their own JSON strings.

    // Test state talkbank-transform-json-state: the schema OnceLock safely shares the immutable
    // compiled validator across callers.

    /// Guards: The embedded artifact requires lines and refuses a parallel header collection.
    /// Kind: wire
    /// Not a type: The decoded model has a closed envelope. The compiled schema is a separate
    ///   consumer of untyped bytes, including an object with no lines and a producer supplying the
    ///   obsolete headers key beside otherwise shaped lines.
    /// State: [talkbank-transform-json-state]
    /// Concurrency: [talkbank-transform-json-isolation]
    #[test]
    fn schema_refuses_missing_lines_and_redundant_headers() {
        for wire in [r#"{}"#, r#"{"lines":[],"headers":[]}"#] {
            assert!(matches!(
                validate_json_string(wire),
                Err(JsonError::SchemaValidationError { .. })
            ));
        }
    }
}
