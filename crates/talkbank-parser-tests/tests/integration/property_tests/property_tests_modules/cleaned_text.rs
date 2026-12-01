#![allow(unused_imports)]

//! Property 4: Cleaned Text Has Expected Properties
//!
//! Native admission precedes each retained cleaned-text observation.

use super::*;
use proptest::prelude::*;

proptest! {
    #![proptest_config(slow_test_config())]

    /// Verifies cleaned text removes category prefixes.
    /// Guards: Cleaned category words reparse without lexical category prefixes.
    /// Kind: policy
    /// Not a type: FragmentObservation retains the exact raw source with the model admitted by the
    ///   native word parser. Positive cases must pass that edge before observations. Lexical
    ///   classification and output spelling remain actual grammar policy. Four raw category
    ///   encodings over generated alphabetic bodies must yield clean text that admits as an
    ///   uncategorized word.
    /// State: [proptest-local-cases]
    /// Concurrency: [proptest-case-isolation]
    #[test]
    fn cleaned_text_no_category_prefix(
        prefix_idx in 0..4usize,
        text in "[a-z]+"
    ) {
        let prefixes = ["&-", "&~", "&+", "0"];
        let prefix = prefixes[prefix_idx];
        let input = format!("{}{}", prefix, text);
        let [parser] = parser_suite_for_proptest()?;
        let observed_word = parser.observe_word(&input)?;
        let word = observed_word.model();
        // Property: cleaned text should parse to a word without category markers
        match parser.parse_word(word.cleaned_text()) {
            Ok(cleaned_word) => {
                prop_assert!(
                    cleaned_word.category().is_none(),
                    "[{}] cleaned_text retains category for '{}'",
                    parser.name(),
                    input
                );
            }
            Err(_) => {
                prop_assert!(
                    false,
                    "[{}] cleaned_text did not parse for '{}'",
                    parser.name(),
                    input
                );
            }
        }
    }

    /// Verifies cleaned text removes form-type markers.
    /// Guards: Cleaned form words exclude their original form-marker byte.
    /// Kind: policy
    /// Not a type: FragmentObservation retains the exact raw source with the model admitted by the
    ///   native word parser. Positive cases must pass that edge before observations. Lexical
    ///   classification and output spelling remain actual grammar policy. Generated at-b word
    ///   spellings must admit and produce cleaned text containing no at-sign.
    /// State: [proptest-local-cases]
    /// Concurrency: [proptest-case-isolation]
    #[test]
    fn cleaned_text_no_form_marker(text in "[a-z]+") {
        let input = format!("{}@b", text);
        let [parser] = parser_suite_for_proptest()?;
        let observed_word = parser.observe_word(&input)?;
        let word = observed_word.model();
        // Property: cleaned text should not contain @marker
        prop_assert!(
            !word.cleaned_text().contains('@'),
            "[{}] cleaned_text contains '@' for '{}'",
            parser.name(),
            input
        );
    }

    // Replacement annotations belong to utterance structure, not the bare-word
    // parser. The canonical reference-word fragment workflow checks their
    // lexical projections with mandatory authored replacement witnesses.
}
