//! JSON-serialization smoke tests for utterance model types.
//!
//! The goal is to keep serde contracts stable for downstream tools that ingest
//! utterance and diagnostic payloads as structured JSON.

use super::*;
use crate::model::{MainTier, ReplacedWord, Replacement, Terminator, UtteranceContent, Word};
use crate::{DiagnosticLocation, ErrorCode, ErrorContext, ParseError};

/// Utterance JSON serialization includes speaker and replacement payload fields.
///
/// This is a smoke test for serde coverage on a nested replaced-word structure.
/// Guards: Nested replaced-word serialization includes the speaker and both lexical values.
/// Kind: wire
/// Not a type: Owned utterance and diagnostic structures carry typed nested content before JSON
///   serialization. Serde must emit CHI hello world and the replacement discriminant from
///   constructed model ownership.
/// State: none
/// Concurrency: none
#[test]
fn demo_utterance_json_serialization() -> Result<(), String> {
    let word = Word::new(
        crate::Location::Unlocated,
        crate::WordText::from(crate::word_text!("hello")),
    );
    let replacement = Replacement::from_word(Word::new(
        crate::Location::Unlocated,
        crate::WordText::from(crate::word_text!("world")),
    ));
    let replaced_word = ReplacedWord::new(crate::Location::Unlocated, word, replacement);

    let main = MainTier::new(
        crate::MainTierLocations::UNLOCATED,
        "CHI",
        vec![UtteranceContent::ReplacedWord(Box::new(replaced_word))],
        Terminator::Period {
            location: crate::Location::Unlocated,
        },
    );

    let utterance = Utterance::new(main);
    let json = serde_json::to_string_pretty(&utterance)
        .map_err(|err| format!("Failed to serialize utterance: {err}"))?;

    assert!(json.contains("CHI"));
    assert!(json.contains("hello"));
    assert!(json.contains("world"));
    assert!(json.contains("replaced_word") || json.contains("replacement"));
    Ok(())
}

/// Parse errors serialize with code, severity, and suggestion metadata.
///
/// Keeping this stable is important for downstream tooling that consumes diagnostics as JSON.
/// Guards: Diagnostic JSON retains a warning's severity and its suggestion.
/// Kind: wire
/// Not a type: Owned utterance and diagnostic structures carry typed nested content before JSON
///   serialization. Wire serialization must expose the chosen diagnostic code severity and
///   suggestion metadata.
/// State: none
/// Concurrency: none
#[test]
fn demo_error_json_serialization() -> Result<(), String> {
    let error = ParseError::new(
        ErrorCode::MediaFilenameCaseDiffers,
        DiagnosticLocation::from_offsets(1, 3),
        ErrorContext::new("*MO: how are you ?", crate::Span::new(1, 3), "MO"),
        "Speaker 'MO' not found in @Participants header",
    )
    .with_suggestion("Did you mean 'MOT' (Mother)?");

    let json = serde_json::to_string_pretty(&error)
        .map_err(|err| format!("Failed to serialize error: {err}"))?;

    assert!(json.contains("W110"));
    assert!(json.contains("warning"));
    assert!(json.contains("suggestion"));
    Ok(())
}

/// Guards: an utterance's recovery record read back from JSON is held by the main tier, the
///   one tier every rebuild carries: a recovery the writer held on a dependent tier is not
///   dropped when that tier is removed after the read, and the read-back utterance equals the
///   one written. Before, the read copied the record onto every tier of its domain, guessing.
/// Kind: wire
/// Not a type: the wire holds the join of the tiers' records, one list with no tier per entry;
///   where the read keeps it is the read's own policy, which only a round trip shows.
/// State: one utterance built in memory, with an unsupported dependent tier read from its wire
///   form and a record placed on it directly.
/// Concurrency: none
#[test]
fn a_read_back_record_is_held_by_the_main_tier() -> Result<(), Box<dyn std::error::Error>> {
    let tier: crate::DependentTier = serde_json::from_value(serde_json::json!({
        "type": "Unsupported",
        "data": { "label": "bogus", "content": null }
    }))?;
    let main = MainTier::new(
        crate::MainTierLocations::UNLOCATED,
        "CHI",
        vec![],
        Terminator::Period {
            location: crate::Location::Unlocated,
        },
    );
    let mut written = Utterance::new(main).add_dependent_tier(tier);
    written.edit_tiers().dependent_tiers[0].record(crate::model::RecoveryRecord::undomained());

    let mut read: Utterance = serde_json::from_str(&serde_json::to_string(&written)?)?;
    assert_eq!(read, written);
    assert!(read.dependent_tiers[0].recovery().is_none());
    assert_eq!(read.main.recovery(), written.dependent_tiers[0].recovery());
    read.edit_tiers().dependent_tiers.clear();
    assert!(read.records_parser_recovery());
    Ok(())
}
