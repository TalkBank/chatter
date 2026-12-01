//! Test module for helpers in `talkbank-chat`.
//!
//! These tests document expected behavior and regressions.

use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::test_error::TestError;

/// Construct the native parser used by these direct fragment contracts.
pub fn parser() -> Result<TreeSitterParser, TestError> {
    TreeSitterParser::new().map_err(|err| TestError::ParserInit(err.to_string()))
}
