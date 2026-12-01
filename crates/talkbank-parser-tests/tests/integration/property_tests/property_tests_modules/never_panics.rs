#![allow(unused_imports)]

//! Property 1: Parser Never Panics
//!
//! The parser should gracefully handle ANY input, even garbage.
//! It may return Err, but should never panic.
//!
//! Native parser controls check both are robust.

use super::*;
use proptest::prelude::*;

proptest! {
    #![proptest_config(slow_test_config())]

    /// Parses word never panics.
    /// Guards: Native word admission returns normally for generated non-control input.
    /// Kind: contract
    /// Not a type: Native parsing receives arbitrary well-formed UTF8 bytes before any syntax or
    ///   model admission exists. Arbitrary generated non-control UTF8 strings may admit or reject
    ///   but must not panic inside native word parsing.
    /// State: [proptest-local-cases]
    /// Concurrency: [proptest-case-isolation]
    #[test]
    fn parse_word_never_panics(s in "\\PC*") {
        // Property: parse_word accepts any string and doesn't panic
        // Test BOTH parsers to ensure both are robust
        let [parser] = parser_suite_for_proptest()?;
        let _ = parser.parse_word(&s);  // May be Ok or Err, but shouldn't panic
    }

    /// Parses word handles unicode.
    /// Guards: Native word admission returns normally for generated Unicode scalars.
    /// Kind: contract
    /// Not a type: Native parsing receives arbitrary well-formed UTF8 bytes before any syntax or
    ///   model admission exists. Generated zero-to-fifty-scalar strings include arbitrary control
    ///   and multibyte input whose native parser execution must complete.
    /// State: [proptest-local-cases]
    /// Concurrency: [proptest-case-isolation]
    #[test]
    fn parse_word_handles_unicode(s in "[\\p{Any}]{0,50}") {
        // Property: parse_word handles unicode characters gracefully
        // Test BOTH parsers to ensure both handle unicode correctly
        let [parser] = parser_suite_for_proptest()?;
        let _ = parser.parse_word(&s);
    }

    /// `parse_chat_file` handles any unicode input without panicking.
    /// Covers the 2026-04-22 fuzz crash where error-analysis sliced a
    /// header name by byte index, cutting inside a multi-byte UTF-8
    /// character ("end byte index 7 is not a char boundary; it is
    /// inside '˻'"). The fix migrated to `str::strip_prefix`; this
    /// property keeps similar char-boundary bugs from reappearing in
    /// any other header / text path.
    /// Guards: Native document admission returns normally for generated Unicode source.
    /// Kind: contract
    /// Not a type: Native parsing receives arbitrary well-formed UTF8 bytes before any syntax or
    ///   model admission exists. Generated zero-to-eighty-scalar whole-document input exercises
    ///   native document classification and recovery without requiring a successful model.
    /// State: [proptest-local-cases]
    /// Concurrency: [proptest-case-isolation]
    #[test]
    fn parse_chat_file_never_panics_on_unicode(s in "[\\p{Any}]{0,80}") {
        use talkbank_model::ChatParser;
        let parser = talkbank_parser::TreeSitterParser::new().unwrap();
        let _ = parser.parse_chat_file(&s);
    }
}

/// Specific regression for the 2026-04-22 fuzz-found crash. The input
/// is the exact 10-byte sequence libFuzzer minimized
/// (`@%\x00A\x00*˻V*`); kept here alongside the proptest so bisection
/// is obvious if it ever regresses.
/// Guards: Native header-prefix recovery preserves UTF8 character boundaries.
/// Kind: contract
/// Not a type: Native parsing receives arbitrary well-formed UTF8 bytes before any syntax or model
///   admission exists. The exact ten-byte at-percent-null sequence containing the multibyte U02FB
///   scalar must complete document parsing without a slicing panic.
/// State: [proptest-local-cases]
/// Concurrency: [proptest-case-isolation]
#[test]
fn regression_char_boundary_in_header_prefix_check() {
    use talkbank_model::ChatParser;
    let bytes: &[u8] = &[64, 37, 0, 65, 0, 42, 203, 187, 86, 42];
    let s = std::str::from_utf8(bytes).expect("input is valid UTF-8");
    let parser = talkbank_parser::TreeSitterParser::new().unwrap();
    let _ = parser.parse_chat_file(s);
}
