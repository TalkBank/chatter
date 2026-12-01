//! Regenerate the canonical CHAT JSON Schema from
//! `talkbank_model::validation::ValidChatFile`.
//!
//! Public model JSON describes valid transcripts only, so the schema is
//! generated from the validity proof; recovery-only variants are omitted.
//! `schema_for!(ValidChatFile)` produces the Draft 2020-12 schema. Only top-level
//! metadata is added before the result is written to the workspace
//! `schema/chat-file.schema.json` and the packaged schema artifact.
//! Run with `--nocapture` to see both destinations.

mod io;
mod metadata;

use schemars::schema_for;
use talkbank_model::validation::ValidChatFile;

/// Enum variants for TestError.
#[derive(Debug, thiserror::Error)]
enum TestError {
    #[error("Metadata error: {source}")]
    Metadata { source: metadata::MetadataError },
    #[error("IO error: {source}")]
    Io { source: io::IoError },
}

/// Build the canonical schema JSON string from the live `ValidChatFile` model.
///
/// Single source of truth for both the regenerator (`generate_chat_file_schema`)
/// and the staleness guard (`committed_schema_matches_model`), so the two can
/// never drift apart.
fn build_canonical_schema_json() -> Result<String, TestError> {
    let schema = schema_for!(ValidChatFile);
    let mut schema_value =
        metadata::schema_to_value(schema).map_err(|source| TestError::Metadata { source })?;

    metadata::add_schema_metadata(
        &mut schema_value,
        "https://talkbank.org/schemas/v0.2/chat-file.json",
        "JSON Schema for valid TalkBank CHAT transcripts. \
         This schema defines the structure of a valid CHAT file serialized to JSON; \
         an invalid file has no model JSON (its diagnostics are reported instead).",
        "modify the Rust model and run `just schema-gen`",
    );

    metadata::to_pretty_json(&schema_value).map_err(|source| TestError::Metadata { source })
}

// Test concurrency generate-schema-generate-isolation: artifact paths come from the admitted
// repository root. Regeneration stays ignored during normal tests so no concurrent artifact writer
// is introduced.

// Test state generate-schema-generate-state: the normal drift control reads the selected committed
// artifact files. The explicitly ignored regeneration command writes those exact repository
// artifacts only when deliberately requested.

/// Generates the chat-file JSON schema and writes the canonical file.
/// Guards: The explicitly requested regenerator writes the same canonical schema to both artifact
///   locations.
/// Kind: contract
/// Not a type: One canonical schema builder derives the model schema and metadata. Typed Rust
///   construction cannot establish equality with independently committed JSON artifacts or the
///   behavior of an external JSON Schema validator over raw values. Actual selected artifact paths
///   must receive the current derived JSON bytes when this ignored writer is deliberately invoked.
/// State: [generate-schema-generate-state]
/// Concurrency: [generate-schema-generate-isolation]
#[test]
#[ignore = "writes the canonical schema; run just schema-gen explicitly"]
fn generate_chat_file_schema() -> Result<(), TestError> {
    let schema_json = build_canonical_schema_json()?;
    for path in io::schema_paths() {
        io::write_schema_file(&path, &schema_json).map_err(|source| TestError::Io { source })?;
        io::print_summary(&path, schema_json.len());
    }

    Ok(())
}

/// Guard against forgetting to regenerate the schema after a model change.
///
/// The committed crate-local `schema/chat-file.schema.json` is embedded as
/// `talkbank_transform::SCHEMA_JSON` (and `chatter to-json` validates its own
/// output against it). If a model type's shape/fields/serde/doc comments change
/// without regenerating, the freshly-built schema diverges from the embedded
/// one. This test fails in that case with a clear instruction, so the staleness
/// can never ship silently.
/// Guards: Both committed schema artifacts equal the current derived model schema.
/// Kind: contract
/// Not a type: One canonical schema builder derives the model schema and metadata. Typed Rust
///   construction cannot establish equality with independently committed JSON artifacts or the
///   behavior of an external JSON Schema validator over raw values. The actual tracked files and
///   embedded SCHEMA_JSON must equal the independently generated canonical bytes. Currency
///   refusal reports the actual artifact identity and regeneration command with bounded output.
/// State: [generate-schema-generate-state]
/// Concurrency: [generate-schema-generate-isolation]
#[test]
fn committed_schema_matches_model() -> Result<(), TestError> {
    let generated = build_canonical_schema_json()?;
    for path in io::schema_paths() {
        let artifact = io::read_schema_file(&path).map_err(|source| TestError::Io { source })?;
        assert!(
            generated == artifact,
            "{} is stale; run just schema-gen",
            path.display()
        );
    }
    let committed = talkbank_transform::SCHEMA_JSON;
    assert!(
        generated == committed,
        "schema/chat-file.schema.json is stale relative to the talkbank-model types. \
         Run `just schema-gen` and rebuild, \
         then commit the regenerated schema."
    );
    Ok(())
}

/// Draft 2020-12 evaluates both a referenced payload and its sibling tag.
/// Guards: A schema reference retains both its sibling tag constraint and referenced payload
///   constraint.
/// Kind: wire
/// Not a type: The canonical schema retains the model serde tag/payload representation and raw
///   segment admission constraints. JSON Schema compilation admits that document before testing
///   supplied external JSON values. The supplied valid word must pass while unknown_tag and numeric
///   raw_text mutations must each fail the actual JSON Schema validator.
/// State: none
/// Concurrency: none
#[test]
fn generated_ref_siblings_enforce_tag_and_payload() -> Result<(), Box<dyn std::error::Error>> {
    let canonical: serde_json::Value = serde_json::from_str(&build_canonical_schema_json()?)?;
    let schema = serde_json::json!({
        "$schema": canonical["$schema"],
        "$defs": canonical["$defs"],
        "$ref": "#/$defs/BracketedItem",
    });
    let validator = jsonschema::validator_for(&schema)?;
    let mut word = serde_json::to_value(talkbank_model::Word::new(
        talkbank_model::Location::Unlocated,
        talkbank_model::WordText::from(talkbank_model::word_text!("hello")),
    ))?;
    word["type"] = serde_json::json!("word");
    assert!(validator.is_valid(&word));
    word["type"] = serde_json::json!("unknown_tag");
    assert!(
        !validator.is_valid(&word),
        "the sibling tag must be enforced"
    );
    word["type"] = serde_json::json!("word");
    word["raw_text"] = serde_json::json!(42);
    assert!(
        !validator.is_valid(&word),
        "the referenced payload must be enforced"
    );
    Ok(())
}

/// The published schema refuses the same structural-text and picture-field
/// escapes as model admission, including a trailing newline or media delimiter.
/// Explicit continuation, bullet and picture variants remain legal.
/// Guards: The generated bullet schema enforces the actual text/picture byte boundaries.
/// Kind: wire
/// Not a type: The canonical schema retains the model serde tag/payload representation and raw
///   segment admission constraints. JSON Schema compilation admits that document before testing
///   supplied external JSON values. The supplied raw JSON matrix must admit literal escaped text
///   continuation picture and bullet values while refusing actual newlines control markers
///   quoted/empty picture filenames.
/// State: none
/// Concurrency: none
#[test]
fn generated_bullet_schema_enforces_text_and_picture_admission()
-> Result<(), Box<dyn std::error::Error>> {
    enum Expectation {
        Accepted,
        Refused,
    }
    let canonical: serde_json::Value = serde_json::from_str(&build_canonical_schema_json()?)?;
    let schema = serde_json::json!({
        "$schema": canonical["$schema"],
        "$defs": canonical["$defs"],
        "$ref": "#/$defs/BulletContentSegment",
    });
    let validator = jsonschema::validator_for(&schema)?;
    for (wire, expected) in [
        (
            serde_json::json!({"type":"text", "text":"ordinary text"}),
            Expectation::Accepted,
        ),
        (
            serde_json::json!({"type":"text", "text":"literal\\ntext"}),
            Expectation::Accepted,
        ),
        (
            serde_json::json!({"type":"text", "text":"literal\\u0015text"}),
            Expectation::Accepted,
        ),
        (
            serde_json::json!({"type":"continuation"}),
            Expectation::Accepted,
        ),
        (
            serde_json::json!({"type":"picture", "filename":"images/frame-01.png"}),
            Expectation::Accepted,
        ),
        (
            serde_json::to_value(talkbank_model::BulletContentSegment::bullet(0, 10))?,
            Expectation::Accepted,
        ),
        (
            serde_json::json!({"type":"text", "text":"one\ntwo"}),
            Expectation::Refused,
        ),
        (
            serde_json::json!({"type":"text", "text":"one\rtwo"}),
            Expectation::Refused,
        ),
        (
            serde_json::json!({"type":"text", "text":"one\r\ntwo"}),
            Expectation::Refused,
        ),
        (
            serde_json::json!({"type":"text", "text":"one\n"}),
            Expectation::Refused,
        ),
        (
            serde_json::json!({"type":"text", "text":"note \u{15}0_10\u{15}"}),
            Expectation::Refused,
        ),
        (
            serde_json::json!({"type":"text", "text":"note \u{15}%pic:\"a.jpg\"\u{15}"}),
            Expectation::Refused,
        ),
        (
            serde_json::json!({"type":"text", "text":"note\u{15}"}),
            Expectation::Refused,
        ),
        (
            serde_json::json!({"type":"picture", "filename":"a.jpg\n"}),
            Expectation::Refused,
        ),
        (
            serde_json::json!({"type":"picture", "filename":"a\"b.jpg"}),
            Expectation::Refused,
        ),
        (
            serde_json::json!({"type":"picture", "filename":"a\u{15}b.jpg"}),
            Expectation::Refused,
        ),
        (
            serde_json::json!({"type":"picture", "filename":""}),
            Expectation::Refused,
        ),
    ] {
        assert_eq!(
            validator.is_valid(&wire),
            matches!(expected, Expectation::Accepted),
            "{wire}"
        );
    }
    Ok(())
}
