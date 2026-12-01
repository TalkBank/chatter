//! Golden tier roundtrip tests: %wor and %com.
//!
//! Each test verifies that every line in the golden tier corpus
//! round-trips through parse -> serialize for the tree-sitter parser.

use talkbank_model::ChatParser;
use talkbank_model::model::{ComTier, WorTier, WriteChat};
use talkbank_parser_tests::test_error::TestError;

use talkbank_parser::TreeSitterParser;

// =============================================================================
// Golden %wor Tier Roundtrip
// =============================================================================

/// Serialize %wor tier content only (without %wor:\t prefix).
///
/// Uses WriteChat to serialize the full tier, then strips the prefix.
fn wor_tier_to_content(tier: &WorTier) -> String {
    let full = tier.to_chat_string();
    full.strip_prefix("%wor:\t")
        .expect("WOR serializer prefix")
        .to_owned()
}

/// Verifies golden `%wor` tier inputs round-trip for the tree-sitter parser.
/// Guards: Golden word tiers retain exact content byte serialization
/// Kind: contract
/// Not a type: CleanFragment privately retains the exact operation input and a read-only model
///   after intrinsic completion and zero-finding admission. GoldenInputs admits a nonempty
///   population; the old singleton parser wrapper and alias are removed. The real golden word-tier
///   tokens and timing text must survive native parsing and the mandatory WOR writer prefix.
/// State: none
/// Concurrency: none
#[test]
fn golden_wor_tier_roundtrip_for_every_parser() -> Result<(), TestError> {
    let parser = TreeSitterParser::new()?;
    let inputs =
        super::observation::GoldenInputs::admit(talkbank_parser_tests::golden::golden_wor_tiers())?;
    super::observation::roundtrip(
        inputs,
        |source, errors| parser.parse_wor_tier(source, 0, errors),
        wor_tier_to_content,
    )
}

// =============================================================================
// Golden %com Tier Roundtrip
// =============================================================================

/// Serialize %com tier content only (without %com:\t prefix).
///
/// Uses WriteChat to serialize the full tier, then strips the prefix.
fn com_tier_to_content(tier: &ComTier) -> String {
    let full = tier.to_chat_string();
    full.strip_prefix("%com:\t")
        .expect("COM serializer prefix")
        .to_owned()
}

/// Verifies golden `%com` tier inputs round-trip for the tree-sitter parser.
/// Guards: Golden comments retain exact content byte serialization
/// Kind: contract
/// Not a type: CleanFragment privately retains the exact operation input and a read-only model
///   after intrinsic completion and zero-finding admission. GoldenInputs admits a nonempty
///   population; the old singleton parser wrapper and alias are removed. The actual comment payload
///   spellings must survive native parsing and the mandatory COM writer prefix.
/// State: none
/// Concurrency: none
#[test]
fn golden_com_tier_roundtrip_for_every_parser() -> Result<(), TestError> {
    let parser = TreeSitterParser::new()?;
    let inputs =
        super::observation::GoldenInputs::admit(talkbank_parser_tests::golden::golden_com_tiers())?;
    super::observation::roundtrip(
        inputs,
        |source, errors| parser.parse_com_tier(source, 0, errors),
        com_tier_to_content,
    )
}
