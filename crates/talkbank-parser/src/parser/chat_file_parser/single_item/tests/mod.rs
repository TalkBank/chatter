//! Test module for mod in `talkbank-chat`.
//!
//! These tests document expected behavior and regressions.

use crate::parser::TreeSitterParser;

mod utterance;
mod word;

// Helper functions for tests - made pub so test submodules can use them
/// Parses word.
pub fn parse_word(input: &str) -> crate::error::ParseResult<crate::model::Word> {
    let parser = TreeSitterParser::new().expect("Tree-sitter language initializes");
    crate::api::fragment_result(|errors| {
        talkbank_model::ChatParser::parse_word(&parser, input, 0, errors)
    })
}

/// Parses utterance.
pub fn parse_utterance(input: &str) -> crate::error::ParseResult<crate::model::Utterance> {
    let parser = TreeSitterParser::new().expect("Tree-sitter language initializes");
    crate::api::fragment_result(|errors| {
        talkbank_model::ChatParser::parse_utterance(&parser, input, 0, errors)
    })
}

/// Parses main tier.
pub fn parse_main_tier(input: &str) -> crate::error::ParseResult<crate::model::MainTier> {
    let parser = TreeSitterParser::new().expect("Tree-sitter language initializes");
    crate::api::fragment_result(|errors| {
        talkbank_model::ChatParser::parse_main_tier(&parser, input, 0, errors)
    })
}

/// Executes a test closure with local snapshot path/settings overrides.
pub fn with_snapshot_settings<F: FnOnce()>(f: F) {
    let mut settings = insta::Settings::new();
    settings.set_snapshot_path("tests/snapshots");
    settings.set_prepend_module_to_snapshot(false);
    let _guard = settings.bind_to_scope();
    f();
}
