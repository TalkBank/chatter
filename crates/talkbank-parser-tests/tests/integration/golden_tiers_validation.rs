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

//! Validation tests for golden tier files.
//!
//! These tests ensure the golden tier files stay valid according to TreeSitterParser.
//!
//! If tests fail after grammar/parser changes, regenerate the golden files:
//! ```bash
//! cargo run --release -p talkbank-parser-tests --bin generate_golden_mor_tiers
//! cargo run --release -p talkbank-parser-tests --bin generate_golden_gra_tiers
//! cargo run --release -p talkbank-parser-tests --bin generate_golden_pho_tiers
//! ```

use talkbank_model::ErrorCollector;
use talkbank_model::ParseOutcome;
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::test_error::TestError;

/// Validates tiers.
fn validate_tiers<T>(
    parser: &TreeSitterParser,
    tiers: &[&str],
    tier_name: &str,
    parse: fn(&TreeSitterParser, &str, usize, &ErrorCollector) -> ParseOutcome<T>,
    regen_hint: &str,
) -> Result<(), TestError> {
    let mut invalid_count = 0;

    for tier in tiers {
        let errors = ErrorCollector::new();
        let result = parse(parser, tier, 0, &errors);

        if result.is_rejected() || !errors.is_empty() {
            invalid_count += 1;
            eprintln!("INVALID {} TIER: {:?}", tier_name, tier);
            for err in errors.to_vec() {
                eprintln!("  {}", err.message);
            }
        }
    }

    if invalid_count > 0 {
        return Err(TestError::Failure(format!(
            "{} out of {} golden {} tiers are invalid!\n\
             \n\
             This means the grammar/parser changed and the golden tiers are out of sync.\n\
             \n\
             To fix:\n\
             1. Verify the parser changes are intentional\n\
             2. Regenerate golden {} tiers:\n\
                {}\n\
             3. Review the diff to ensure it makes sense\n\
             4. Commit the updated golden tiers file\n\
             \n\
             See stderr for list of invalid tiers.",
            invalid_count,
            tiers.len(),
            tier_name,
            tier_name,
            regen_hint
        )));
    }

    Ok(())
}

// Test concurrency talkbank-parser-tests-golden-tiers-validation-isolation: shared immutable
// fixture slices only; each parse owns its diagnostics.

// Test state talkbank-parser-tests-golden-tiers-validation-state: immutable compiled-in golden
// text; parsers and sinks are local.

/// Test that ensures golden_mor_tiers.txt stays valid according to TreeSitterParser.
/// Guards: all committed MOR golden bytes parse without diagnostics
/// Kind: contract
/// Not a type: Golden fixture entries are statically retained immutable slices, and each parse has
///   an independent sink; no owned String copy is needed for the fixture population. The native
///   grammar must accept the exact checked-in fixture population.
/// State: [talkbank-parser-tests-golden-tiers-validation-state]
/// Concurrency: [talkbank-parser-tests-golden-tiers-validation-isolation]
#[test]
fn golden_mor_tiers_are_valid_for_tree_sitter() -> Result<(), TestError> {
    let parser = TreeSitterParser::new().map_err(|err| TestError::ParserInit(err.to_string()))?;
    let golden_tiers = talkbank_parser_tests::golden::golden_mor_tiers();
    validate_tiers(
        &parser,
        &golden_tiers,
        "%mor",
        <TreeSitterParser as talkbank_model::ChatParser>::parse_mor_tier,
        "cargo run --release -p talkbank-parser-tests --bin generate_golden_mor_tiers",
    )
}

/// Test that ensures golden_gra_tiers.txt stays valid according to TreeSitterParser.
/// Guards: all committed GRA golden bytes parse without diagnostics
/// Kind: contract
/// Not a type: Golden fixture entries are statically retained immutable slices, and each parse has
///   an independent sink; no owned String copy is needed for the fixture population. Actual
///   dependency syntax and diagnostic emission remain grammar behavior.
/// State: [talkbank-parser-tests-golden-tiers-validation-state]
/// Concurrency: [talkbank-parser-tests-golden-tiers-validation-isolation]
#[test]
fn golden_gra_tiers_are_valid_for_tree_sitter() -> Result<(), TestError> {
    let parser = TreeSitterParser::new().map_err(|err| TestError::ParserInit(err.to_string()))?;
    let golden_tiers = talkbank_parser_tests::golden::golden_gra_tiers();
    validate_tiers(
        &parser,
        &golden_tiers,
        "%gra",
        <TreeSitterParser as talkbank_model::ChatParser>::parse_gra_tier,
        "cargo run --release -p talkbank-parser-tests --bin generate_golden_gra_tiers",
    )
}

/// Test that ensures golden_pho_tiers.txt stays valid according to TreeSitterParser.
/// Guards: all committed PHO golden bytes parse without diagnostics
/// Kind: contract
/// Not a type: Golden fixture entries are statically retained immutable slices, and each parse has
///   an independent sink; no owned String copy is needed for the fixture population. Native IPA
///   grammar behavior must be checked against authored fixture bytes.
/// State: [talkbank-parser-tests-golden-tiers-validation-state]
/// Concurrency: [talkbank-parser-tests-golden-tiers-validation-isolation]
#[test]
fn golden_pho_tiers_are_valid_for_tree_sitter() -> Result<(), TestError> {
    let parser = TreeSitterParser::new().map_err(|err| TestError::ParserInit(err.to_string()))?;
    let golden_tiers = talkbank_parser_tests::golden::golden_pho_tiers();
    validate_tiers(
        &parser,
        &golden_tiers,
        "%pho",
        <TreeSitterParser as talkbank_model::ChatParser>::parse_pho_tier,
        "cargo run --release -p talkbank-parser-tests --bin generate_golden_pho_tiers",
    )
}
