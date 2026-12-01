//! Golden tier roundtrip tests: %pho and %sin.
//!
//! Each test verifies that every line in the golden tier corpus
//! round-trips through parse -> serialize for the tree-sitter parser.

use talkbank_model::ChatParser;
use talkbank_model::model::{PhoTier, SinTier, WriteChat};
use talkbank_parser_tests::test_error::TestError;

use talkbank_parser::TreeSitterParser;

// =============================================================================
// Golden %pho Tier Roundtrip
// =============================================================================

/// Serialize %pho tier content only (without %pho:\t prefix).
fn pho_tier_to_content(tier: &PhoTier) -> String {
    tier.to_content()
}

/// Verifies golden `%pho` tier inputs round-trip for the tree-sitter parser.
/// Guards: Golden phonology retains exact content byte serialization
/// Kind: contract
/// Not a type: CleanFragment privately retains the exact operation input and a read-only model
///   after intrinsic completion and zero-finding admission. GoldenInputs admits a nonempty
///   population; the old singleton parser wrapper and alias are removed. The actual golden IPA,
///   grouping and phonological marker spellings must survive native lowering and content rendering
///   unchanged.
/// State: none
/// Concurrency: none
#[test]
fn golden_pho_tier_roundtrip_for_every_parser() -> Result<(), TestError> {
    let parser = TreeSitterParser::new()?;
    let inputs =
        super::observation::GoldenInputs::admit(talkbank_parser_tests::golden::golden_pho_tiers())?;
    super::observation::roundtrip(
        inputs,
        |source, errors| parser.parse_pho_tier(source, 0, errors),
        pho_tier_to_content,
    )
}

// =============================================================================
// Golden %sin Tier Roundtrip
// =============================================================================

/// Serialize %sin tier content only (without %sin:\t prefix).
///
/// Writes each SinItem space-separated via WriteChat.
fn sin_tier_to_content(tier: &SinTier) -> String {
    let mut content = String::new();
    for (i, item) in tier.items.iter().enumerate() {
        if i > 0 {
            content.push(' ');
        }
        content.push_str(&item.to_chat_string());
    }
    content
}

/// Verifies golden `%sin` tier inputs round-trip for the tree-sitter parser.
/// Guards: Golden sign tiers retain exact item serialization
/// Kind: contract
/// Not a type: CleanFragment privately retains the exact operation input and a read-only model
///   after intrinsic completion and zero-finding admission. GoldenInputs admits a nonempty
///   population; the old singleton parser wrapper and alias are removed. The concrete golden
///   sign-item sequence must retain its exact CHAT item spelling and spacing through native parsing
///   and rendering.
/// State: none
/// Concurrency: none
#[test]
fn golden_sin_tier_roundtrip_for_every_parser() -> Result<(), TestError> {
    let parser = TreeSitterParser::new()?;
    let inputs =
        super::observation::GoldenInputs::admit(talkbank_parser_tests::golden::golden_sin_tiers())?;
    super::observation::roundtrip(
        inputs,
        |source, errors| parser.parse_sin_tier(source, 0, errors),
        sin_tier_to_content,
    )
}
