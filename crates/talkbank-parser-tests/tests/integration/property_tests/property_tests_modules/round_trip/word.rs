//! Test module for word in `talkbank-chat`.
//!
//! These tests document expected behavior and regressions.

use rstest::rstest;
use talkbank_model::ChatParser;
use talkbank_model::ErrorCollector;
use talkbank_parser_tests::test_error::TestError;

use super::helpers::parser;

/// Verifies representative word forms round-trip across the TreeSitterParser backend.
/// Guards: Word fragment roundtrips preserve ten declared lexical encodings.
/// Kind: contract
/// Not a type: The native parser admits raw fragment extents and retains lexical alternatives
///   before typed models are serialized. Word construction alone cannot certify actual grammar or
///   exact writer output. Raw form markers shortening filler nonword omission fragment pitch and CA
///   delimiter tokens must reserialize byte-identically without findings.
/// State: [rstest-case-owns-native-state]
/// Concurrency: [cases-own-independent-parser-isolation]
#[rstest]
#[case::simple("hello")]
#[case::with_form_type_b("hello@b")]
#[case::with_form_type_fp("hello@fp")]
#[case::with_shortening("te(le)phone")]
#[case::filler("&-um")]
#[case::nonword("&~gaga")]
#[case::omission("0is")]
#[case::phonological_fragment("&+fr")]
#[case::ca_pitch_up("pitch↑")]
#[case::ca_delimiter("∆faster∆")]
fn word_round_trip(#[case] input: &str) -> Result<(), TestError> {
    let parser = parser()?;
    let errors = ErrorCollector::new();
    let word = parser
        .parse_word(input, 0, &errors)
        .ok_or_else(|| TestError::Failure(format!("Failed to parse {input:?}")))?;
    if !errors.is_empty() {
        return Err(TestError::Failure(format!(
            "Parse findings for {input:?}: {:?}",
            errors.into_vec()
        )));
    }
    let output = word.to_chat();
    if output != input {
        return Err(TestError::Failure(format!(
            "Round-trip failed: {input:?} -> {output:?}"
        )));
    }
    Ok(())
}
