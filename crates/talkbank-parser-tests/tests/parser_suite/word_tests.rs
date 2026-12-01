//! Golden word roundtrip tests.
//!
//! Verifies that every word in the golden corpus round-trips through
//! `parse_word` -> `WriteChat` for the tree-sitter parser.

use talkbank_model::ChatParser;
use talkbank_model::model::WriteChat;
use talkbank_parser_tests::golden::golden_words;
use talkbank_parser_tests::test_error::TestError;

use super::observation::{CleanFragment, GoldenInputs};
use talkbank_parser::TreeSitterParser;

/// Verifies golden words round-trip for the tree-sitter parser.
/// Guards: Golden word source bytes retain exact CHAT serialization
/// Kind: contract
/// Not a type: CleanFragment privately retains the exact operation input and a read-only model
///   after intrinsic completion and zero-finding admission. GoldenInputs admits a nonempty
///   population; the old singleton parser wrapper and alias are removed. The complete actual golden
///   spellings must survive native lowering and WriteChat byte-for-byte after the explicit
///   known-bug policy is applied.
/// State: Compiled golden text and a local in-process native parser; the committed word spellings
///   are the contract input. No external resource is required.
/// Concurrency: Each test owns its parser and result buffers; all compiled inputs are immutable.
#[test]
fn golden_word_roundtrip_for_every_parser() -> Result<(), TestError> {
    let inputs = GoldenInputs::admit(golden_words())?;
    let words = inputs.entries();

    let parser = TreeSitterParser::new()?;

    for word in words {
        let parsed =
            CleanFragment::observe(word, |source, errors| parser.parse_word(source, 0, errors))?;

        // Roundtrip test
        let mut serialized = String::new();
        parsed.value().write_chat(&mut serialized)?;
        assert_eq!(
            serialized,
            parsed.source(),
            "[{}] word roundtrip changed representation",
            "tree-sitter"
        );
    }

    Ok(())
}
