//! Parser snapshot tests.
//!
//! Captures insta snapshots of parser output for representative inputs
//! to detect unexpected changes in AST structure for tree-sitter.

use insta::assert_snapshot;
use serde::Serialize;
use serde_json::to_string_pretty;
use talkbank_model::ChatParser;
use talkbank_parser_tests::golden::golden_words;
use talkbank_parser_tests::test_error::TestError;

use super::observation::{
    CleanFragment, GoldenInputs, MOR_TIER_INPUT, SAMPLE_WORD_COUNT, UTTERANCE_INPUT,
};
use talkbank_parser::TreeSitterParser;

/// Formats snapshot entry.
fn format_snapshot_entry<T: Serialize>(
    parser_name: &str,
    label: &str,
    value: &T,
) -> Result<String, TestError> {
    Ok(format!(
        "[{parser_name}] {label}\n{}",
        to_string_pretty(value)?
    ))
}

// Test concurrency parser-suite-snapshot-tests-isolation: every snapshot has a unique test-derived
// artifact name; parser and serialization buffers are locally owned. Automatic snapshot acceptance
// is disabled.

// Test state parser-suite-snapshot-tests-state: actual read-only insta snapshot artifacts. Native
// parsing and serde run in process; insta compares the reviewed artifacts and may create a
// distinct failure artifact.

/// Captures parser snapshots for representative word inputs.
/// Guards: Word source examples retain reviewed JSON snapshot structure
/// Kind: wire
/// Not a type: CleanFragment privately retains the exact operation input and a read-only model
///   after intrinsic completion and zero-finding admission. GoldenInputs admits a nonempty
///   population; the old singleton parser wrapper and alias are removed. The first three actual
///   golden spellings must produce exactly the recorded JSON field values for their actual source bytes.
/// State: [parser-suite-snapshot-tests-state]
/// Concurrency: [parser-suite-snapshot-tests-isolation]
#[test]
fn parser_word_snapshot() -> Result<(), TestError> {
    let words = GoldenInputs::admit(golden_words().into_iter().take(SAMPLE_WORD_COUNT).collect())?;
    let mut rows = Vec::new();

    let parser = TreeSitterParser::new()?;

    for word in words.entries() {
        let parsed =
            CleanFragment::observe(word, |source, errors| parser.parse_word(source, 0, errors))?;

        let label = format!("word `{word}`");
        rows.push(format_snapshot_entry(
            "tree-sitter",
            &label,
            parsed.value(),
        )?);
    }

    assert_snapshot!(rows.join("\n\n"));
    Ok(())
}

/// Captures parser snapshots for representative `%mor` tier inputs.
/// Guards: MOR source bytes retain reviewed JSON snapshot structure
/// Kind: wire
/// Not a type: CleanFragment privately retains the exact operation input and a read-only model
///   after intrinsic completion and zero-finding admission. GoldenInputs admits a nonempty
///   population; the old singleton parser wrapper and alias are removed. The literal pro-I, want,
///   plural-cookie and terminator morphology must retain its exact recorded serialized model
///   fields.
/// State: [parser-suite-snapshot-tests-state]
/// Concurrency: [parser-suite-snapshot-tests-isolation]
#[test]
fn parser_mor_snapshot() -> Result<(), TestError> {
    let mut rows = Vec::new();

    let parser = TreeSitterParser::new()?;

    let mor = CleanFragment::observe(MOR_TIER_INPUT, |source, errors| {
        parser.parse_mor_tier(source, 0, errors)
    })?;

    rows.push(format_snapshot_entry(
        "tree-sitter",
        "%mor tier",
        mor.value(),
    )?);

    assert_snapshot!(rows.join("\n\n"));
    Ok(())
}

/// Captures parser snapshots for representative utterance inputs.
/// Guards: Utterance source bytes retain reviewed JSON snapshot structure
/// Kind: wire
/// Not a type: CleanFragment privately retains the exact operation input and a read-only model
///   after intrinsic completion and zero-finding admission. GoldenInputs admits a nonempty
///   population; the old singleton parser wrapper and alias are removed. The authored I-want-cookie
///   main tier and MOR text must retain their exact recorded nested JSON values.
/// State: [parser-suite-snapshot-tests-state]
/// Concurrency: [parser-suite-snapshot-tests-isolation]
#[test]
fn parser_utterance_snapshot() -> Result<(), TestError> {
    let mut rows = Vec::new();

    let parser = TreeSitterParser::new()?;

    let utterance = CleanFragment::observe(UTTERANCE_INPUT, |source, errors| {
        parser.parse_utterance(source, 0, errors)
    })?;

    rows.push(format_snapshot_entry(
        "tree-sitter",
        "utterance",
        utterance.value(),
    )?);

    assert_snapshot!(rows.join("\n\n"));
    Ok(())
}
