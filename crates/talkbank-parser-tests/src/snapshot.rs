//! Snapshot testing infrastructure for parser golden tests.
//!
//! Provides utilities for parsing CHAT inputs and generating insta snapshots
//! for regression testing.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use crate::test_error::TestError;
use talkbank_model::ChatParser;
use talkbank_model::ErrorCollector;
use talkbank_model::ParseOutcome;
use talkbank_parser::TreeSitterParser;

/// Parse a word and return a snapshot value.
pub fn parse_word_snapshot(
    parser: &TreeSitterParser,
    input: &str,
) -> Result<serde_json::Value, TestError> {
    let errors = ErrorCollector::new();
    let outcome = parser.parse_word(input, 0, &errors);
    let completed =
        talkbank_model::CompletedDiagnostics::admit(errors.into_vec()).map_err(|failure| {
            TestError::Failure(format!("word snapshot producer failed: {failure:?}"))
        })?;
    let _warnings =
        talkbank_model::ParseWarnings::from_completed(completed).map_err(|failure| {
            TestError::Failure(format!("word snapshot input refused: {failure:?}"))
        })?;
    match outcome {
        ParseOutcome::Parsed(word) => Ok(serde_json::to_value(&word)?),
        ParseOutcome::Rejected => Err(TestError::Failure(format!(
            "Parser failed to parse word '{}'",
            input
        ))),
    }
}

/// Test helper: parse a word and snapshot the result.
///
/// # Example
/// ```ignore
/// #[test]
/// fn spec_word_basic_hello() {
///     spec_word_test("hello");
/// }
/// ```
pub fn spec_word_test(input: &str) -> Result<(), TestError> {
    let parser = TreeSitterParser::new().map_err(|err| TestError::ParserInit(err.to_string()))?;
    let snapshot = parse_word_snapshot(&parser, input)?;
    insta::assert_json_snapshot!(snapshot);
    Ok(())
}

/// Test helper: parse a reference corpus file and snapshot the result.
///
/// # Example
/// ```ignore
/// #[test]
/// fn reference_corpus_abc_001() {
///     reference_file_test("corpus/reference/ABC_001.cha");
/// }
/// ```
pub fn reference_file_test(path: &str) -> Result<(), TestError> {
    let full_path = talkbank_repo::RepoRoot::discover()?.join(path);

    let corpus = crate::chat_corpus::ChatCorpus::reference()?;
    let fixture = corpus.fixture(&full_path)?;
    let filename = std::path::Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| {
            TestError::Failure(format!("reference snapshot has no UTF-8 stem: {path}"))
        })?;
    let parser = TreeSitterParser::new().map_err(|err| TestError::ParserInit(err.to_string()))?;
    let parsed = fixture.parsed_tree_sitter(&parser).map_err(|failure| {
        TestError::Failure(format!("canonical snapshot admission: {failure}"))
    })?;
    let snapshot = serde_json::to_value(parsed.document())?;

    insta::assert_json_snapshot!(filename, snapshot);
    Ok(())
}
