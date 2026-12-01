#![allow(unused_imports)]

//! Property 5: Shortening Expansion
//!
//! Native parser controls check shortening expansion is consistent.

use super::*;
use proptest::prelude::*;

proptest! {
    #![proptest_config(slow_test_config())]

    /// Verifies shortening payload text is preserved in cleaned text.
    /// Guards: Generated shortening spellings retain their expanded lexical text.
    /// Kind: policy
    /// Not a type: FragmentObservation retains the exact raw source with the model admitted by the
    ///   native word parser. Positive cases must pass that edge before observations. Lexical
    ///   classification and output spelling remain actual grammar policy. One-to-three-letter
    ///   prefix and parenthesized shortening with optional suffix must admit and clean to the exact
    ///   concatenated components.
    /// State: [proptest-local-cases]
    /// Concurrency: [proptest-case-isolation]
    #[test]
    fn shortening_always_expands(
        prefix in "[a-z]{1,3}",
        shortening in "[a-z]{1,3}",
        suffix in "[a-z]{0,3}"
    ) {
        let input = format!("{}({}){}",  prefix, shortening, suffix);
        let [parser] = parser_suite_for_proptest()?;
        let observed_word = parser.observe_word(&input)?;
        let word = observed_word.model();
        // Property: cleaned text includes shortening content
        let expected = format!("{}{}{}", prefix, shortening, suffix);
        prop_assert_eq!(
            word.cleaned_text(),
            expected,
            "[{}] shortening expansion failed for '{}'",
            parser.name(),
            input
        );
    }
}
