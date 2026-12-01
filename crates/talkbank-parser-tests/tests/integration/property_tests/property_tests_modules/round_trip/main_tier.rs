//! Test module for main tier in `talkbank-chat`.
//!
//! These tests document expected behavior and regressions.

use rstest::rstest;
use talkbank_model::ChatParser;

use super::helpers::parser;
use talkbank_parser_tests::test_error::TestError;

// Test concurrency cases-own-independent-parser-isolation: cases own independent parser state. Input strings are
// immutable.

// Test state rstest-case-owns-native-state: each rstest case owns a native parser and collector over its declared
// immutable raw fragment bytes. No filesystem effects are required.

/// Verifies representative main tiers round-trip through parser and serializer.
/// Guards: Main-tier roundtrips preserve six declared source encodings.
/// Kind: contract
/// Not a type: The native parser admits raw fragment extents and retains lexical alternatives
///   before typed models are serialized. Word construction alone cannot certify actual grammar or
///   exact writer output. Raw speaker prefixes period question pause filler and timed-bullet
///   fragments must reserialize exactly through the actual native parser.
/// State: [rstest-case-owns-native-state]
/// Concurrency: [cases-own-independent-parser-isolation]
#[rstest]
#[case::simple("*CHI:\thello .")]
#[case::question("*MOT:\twhat ?")]
#[case::with_pause("*CHI:\tum (.) yes .")]
#[case::multiple_words("*CHI:\thello world .")]
#[case::with_filler("*MOT:\tyeah &-um ok .")]
#[case::with_media_bullet("*CHI:\thello . \u{0015}1000_2000\u{0015}")]
fn main_tier_round_trip(#[case] input: &str) -> Result<(), TestError> {
    let ts = parser()?;
    let tier = talkbank_parser_tests::test_error::fragment_result(|errors| {
        ts.parse_main_tier(input, 0, errors)
    })?;
    let output = tier.to_chat();
    if output != input {
        return Err(TestError::Failure(format!(
            "Round-trip failed:
  input:  '{}'
  output: '{}'",
            input, output
        )));
    }
    Ok(())
}
