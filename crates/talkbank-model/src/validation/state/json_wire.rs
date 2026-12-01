//! The current transcript JSON envelope.

/// Import and export share this closed root. Only the payload differs:
/// admission owns decoded lines and export streams a validated document.
#[derive(serde::Deserialize, serde::Serialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "ChatFile")]
pub(super) struct ChatFileWire<Lines> {
    pub(super) lines: Lines,
}
