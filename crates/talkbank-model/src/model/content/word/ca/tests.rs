//! Tests for word-internal CA element and paired delimiter tokens.
//!
//! What is NOT here any more: the enum-to-glyph mapping. It is generated from
//! `spec/symbols/symbol_registry.json`, so a test asserting `PitchUp` renders as
//! `↑` only restates the record it was generated from. Two further tests, which
//! asserted the enums and the generated character arrays held the same set,
//! went with it: with one owner there is no second representation to compare.
//!
//! What survives is what a type cannot hold: that `write_chat` and the symbol
//! table agree, which is a roundtrip between two functions, and that the
//! generated symbols actually PARSE, which lives at the parser boundary in
//! talkbank-parser.

use super::*;
use crate::model::WriteChat;

/// Serializes CA elements to their CHAT glyph form.
/// Guards: A typed pitch-up element writes its registry glyph.
/// Kind: wire
/// Not a type: Distinct generated CA element and delimiter types own their glyph kind. The
///   `WriteChat` adapter must emit the Unicode up-arrow for the selected generated CA kind.
/// State: none
/// Concurrency: none
#[test]
fn test_ca_element_write_chat() -> Result<(), Box<dyn std::error::Error>> {
    let elem = CAElement::new(crate::Location::Unlocated, CAElementType::PitchUp);
    let mut output = String::new();
    elem.write_chat(&mut output)
        .map_err(|error| format!("accepting destination: {error:?}"))?;
    assert_eq!(output, "↑");
    Ok(())
}

/// Serializes CA delimiters to their CHAT glyph form.
/// Guards: A typed faster delimiter writes its registry glyph.
/// Kind: wire
/// Not a type: Distinct generated CA element and delimiter types own their glyph kind. The
///   `WriteChat` adapter must emit the Unicode delta delimiter through the CA serializer.
/// State: none
/// Concurrency: none
#[test]
fn test_ca_delimiter_write_chat() -> Result<(), Box<dyn std::error::Error>> {
    let delim = CADelimiter::new(crate::Location::Unlocated, CADelimiterType::Faster);
    let mut output = String::new();
    delim
        .write_chat(&mut output)
        .map_err(|error| format!("accepting destination: {error:?}"))?;
    assert_eq!(output, "∆");
    Ok(())
}
