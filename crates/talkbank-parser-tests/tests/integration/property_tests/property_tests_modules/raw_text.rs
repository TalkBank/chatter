#![allow(unused_imports)]

//! Property 8: Raw Text Is Always Preserved
//!
//! Native parser controls check raw_text preservation is consistent.

use super::*;
use proptest::prelude::*;

proptest! {
    #![proptest_config(slow_test_config())]

    /// Verifies `raw_text()` preserves the original lexical token.
    /// Guards: Admitted arbitrary word spellings retain their complete original source.
    /// Kind: contract
    /// Not a type: FragmentObservation retains the exact raw source with the model admitted by the
    ///   native word parser. Positive cases must pass that edge before observations. Lexical
    ///   classification and output spelling remain actual grammar policy. Generated mixed letters
    ///   digits markers brackets parentheses and colon tokens may reject but each successful native
    ///   parse must reproduce its own retained source bytes.
    /// State: [proptest-local-cases]
    /// Concurrency: [proptest-case-isolation]
    #[test]
    fn raw_text_matches_input(
        s in "[a-zA-Z0-9@&\\-\\(\\)\\[\\]:]{1,50}"
    ) {
        // NOTE: Space removed from pattern - "a b" is two words, not one word
        // parse_word parses ONE word, so input must not contain spaces
        let [parser] = parser_suite_for_proptest()?;
        if let Ok(observed) = parser.observe_word(&s) {
            let word = observed.model();
            // Property: raw_text should equal original input (trimmed, since words don't include trailing whitespace)
            // In CHAT format, whitespace is a separator between words, not part of the word itself
            prop_assert_eq!(
                word.raw_text(),
                observed.source(),
                "[{}] raw_text doesn't match input for '{}'",
                parser.name(),
                s
            );
        }
    }
}
