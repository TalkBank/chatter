//! Word Parsing Tests
//!
//! Tests for specific word parsing scenarios
//!
//! Native parser controls check parsing behavior is consistent.

use super::*;

/// Verifies overlap markers can appear inside lexical tokens.
/// CHAT principle: contiguous non-whitespace is one word. Adjacent overlap
/// markers (⌈⌉⌊⌋) are part of the word in both full-file and fragment parsing.
/// The typed lexical projection excludes structural overlap markers while
/// raw_text() preserves the authored token.
/// Guards: Interior overlap markers preserve raw spelling and cleaned lexical text.
/// Kind: contract
/// Not a type: Native word admission retains structured lexical content before raw and cleaned text
///   are derived from that same model. The exact hel-U2308-lo source must admit through the native
///   word entry and retain hello as its cleaned text while keeping the original overlap glyph.
/// State: One locally owned native parser observes an immutable standalone word encoding. No
///   external resources are used.
/// Concurrency: The test owns its parser and model.
#[test]
fn overlap_in_word() -> Result<(), TestError> {
    let [parser] = parser_suite()?;
    let result = parser.parse_word("hel⌈lo");
    let word = result.map_err(|err| {
        TestError::Failure(format!(
            "[{}] Should parse word with overlap point: {}",
            parser.name(),
            err
        ))
    })?;
    // Overlap markers are structural metadata and are removed from cleaned_text
    if word.cleaned_text() != "hello" {
        return Err(TestError::Failure(format!(
            "[{}] cleaned_text mismatch",
            parser.name()
        )));
    }
    if word.raw_text() != "hel⌈lo" {
        return Err(TestError::Failure(format!(
            "[{}] raw_text mismatch",
            parser.name()
        )));
    }
    Ok(())
}
