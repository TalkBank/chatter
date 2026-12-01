// Test code: the panic-family clippy lints are relaxed by policy
// (assertions and fixture unwraps are the testing idiom); the
// workspace [lints] table holds production code to deny.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo,
    clippy::unimplemented
)]

//! Test module for golden words validation in `talkbank-chat`.
//!
//! These tests document expected behavior and regressions.\n
use talkbank_model::ChatParser;
use talkbank_parser::TreeSitterParser;
/// Test that ensures golden_words_minimal.txt stays valid according to TreeSitterParser.
///
/// This test fails if:
/// - Any word in golden_words_minimal.txt cannot be parsed by TreeSitterParser
/// - Any word produces parsing errors
///
/// If this test fails after grammar/parser changes, regenerate golden words:
/// ```bash
/// cargo run --release -p talkbank-parser-tests --bin audit_golden_words
/// ```
use talkbank_parser_tests::test_error::TestError;

/// Verifies all minimal golden words remain parse-valid for the TreeSitter parser.
/// Guards: Minimal golden word bytes retain standalone parser admission
/// Kind: contract
/// Not a type: The parser exposes a word only after its whole standalone fragment is admitted. The
///   duplicate zero-offset forwarding population has been removed. The actual compiled-in feature
///   representatives must still be accepted by the current generated grammar and lowering.
/// State: none
/// Concurrency: none
#[test]
fn golden_words_are_valid_for_tree_sitter() -> Result<(), TestError> {
    let parser = TreeSitterParser::new().map_err(|err| TestError::ParserInit(err.to_string()))?;
    let golden_words = talkbank_parser_tests::golden::golden_words_minimal();

    let mut invalid_count = 0;

    for word in &golden_words {
        let result = talkbank_parser_tests::test_error::fragment_result(|errors| {
            parser.parse_word(word, 0, errors)
        });

        match result {
            Ok(_) => {
                // Valid word
            }
            Err(parse_errors) => {
                invalid_count += 1;
                eprintln!("INVALID WORD: {:?}", word);
                for err in &parse_errors.errors {
                    eprintln!("  {}", err.message);
                }
            }
        }
    }

    if invalid_count > 0 {
        return Err(TestError::Failure(format!(
            "{} out of {} minimal golden words are invalid!\n\
             \n\
             This means the grammar/parser changed and golden_words_minimal.txt is out of sync.\n\
             \n\
             To fix:\n\
             1. Verify the parser changes are intentional\n\
             2. Regenerate minimal golden words:\n\
                cargo run --release -p talkbank-parser-tests --bin audit_golden_words\n\
             3. Review the diff to ensure it makes sense\n\
             4. Commit the updated golden_words_minimal.txt\n\
             \n\
             See stderr for list of invalid words.",
            invalid_count,
            golden_words.len()
        )));
    }

    Ok(())
}
