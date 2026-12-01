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

//! Single integration-test binary for this crate.
//!
//! Every module here was previously its own `tests/*.rs`, and so its own
//! executable. Cargo links and launches each test target separately, so
//! that shape made both link time and process-launch cost scale with the
//! NUMBER OF TEST FILES rather than with the amount of testing. One binary
//! per crate keeps `cargo test` cheap no matter how it is invoked, with no
//! flags to remember and no way to accidentally launch a hundred programs.
//!
//! Add a test file by dropping it in this directory and declaring it below.

mod action_suffix_admission;
mod bullet_admission;
mod ca_symbols;
mod chat_lines;
mod equivalence_tests;
mod error_parity;
mod fixture_utils;
mod interposed_words;
mod lexer_tests;
mod model_study;
mod mor_admission;
mod parser_fixtures;
mod postcode_admission;
mod snapshot_tests;
mod stress_overlap;
mod unmatched_bracket_tests;
mod unsupported_lines;

mod dependent_dispatch;

#[cfg(feature = "trait_tests")]
mod trait_contracts;

#[path = "../../support/survey/mod.rs"]
mod survey;

/// One main tier through re2c's public fragment entry, the route a library
/// consumer has: the parser's own conversion is crate-private, so no test
/// builds a main tier around the parser's recording of what it found.
fn re2c_main_tier(
    input: &str,
    errors: &impl talkbank_model::ErrorSink,
) -> talkbank_model::model::MainTier {
    use talkbank_model::ChatParser;
    match talkbank_parser_re2c::Re2cParser::new().parse_main_tier(input, 0, errors) {
        talkbank_model::ParseOutcome::Parsed(tier) => tier,
        talkbank_model::ParseOutcome::Rejected => panic!("re2c refuses the main tier {input:?}"),
    }
}
