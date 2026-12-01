#![allow(unused_imports)]

//! Property 2: Category Prefixes Are Always Detected
//!
//! Native category admission is mandatory for every generated positive case.

use super::*;
use proptest::prelude::*;
use talkbank_model::model::WordCategory;

proptest! {
    #![proptest_config(slow_test_config())]

    // Test state proptest-local-cases: each property owns its parser and generated source;
    // proptest draws and shrinks cases locally under the twenty-case configuration and may persist
    // minimized failures through its default regression-file policy.

    // Test concurrency proptest-case-isolation: each case owns its parser state, proptest alone
    // manages failure persistence, and dictionary and source data are only borrowed.

    /// Verifies the filler category prefix is detected.
    /// Guards: Generated filler prefixes decode to the exact filler category.
    /// Kind: policy
    /// Not a type: FragmentObservation retains the exact raw source with the model admitted by the
    ///   native word parser. Positive cases must pass that edge before observations. Lexical
    ///   classification and output spelling remain actual grammar policy. Nonempty lowercase bodies
    ///   with literal ampersand-minus must admit and retain WordCategory Filler.
    /// State: [proptest-local-cases]
    /// Concurrency: [proptest-case-isolation]
    #[test]
    fn category_filler_always_detected(text in "[a-z]+") {
        let input = format!("&-{}", text);
        let [parser] = parser_suite_for_proptest()?;
        let observed_word = parser.observe_word(&input)?;
        let word = observed_word.model();
        prop_assert_eq!(
            word.category(),
            Some(&WordCategory::Filler),
            "[{}] failed to detect filler category in '{}'",
            parser.name(),
            input
        );
    }

    /// Verifies the omission category prefix is detected.
    /// Guards: Generated omission prefixes decode to the exact omission category.
    /// Kind: policy
    /// Not a type: FragmentObservation retains the exact raw source with the model admitted by the
    ///   native word parser. Positive cases must pass that edge before observations. Lexical
    ///   classification and output spelling remain actual grammar policy. Nonempty lowercase bodies
    ///   with literal zero prefix must admit and retain WordCategory Omission.
    /// State: [proptest-local-cases]
    /// Concurrency: [proptest-case-isolation]
    #[test]
    fn category_omission_always_detected(text in "[a-z]+") {
        // 0 prefix = omitted word (per CHAT/JFlex spec)
        let input = format!("0{}", text);
        let [parser] = parser_suite_for_proptest()?;
        let observed_word = parser.observe_word(&input)?;
        let word = observed_word.model();
        prop_assert_eq!(
            word.category(),
            Some(&WordCategory::Omission),
            "[{}] failed to detect omission category in '{}'",
            parser.name(),
            input
        );
    }

    /// Verifies the nonword category prefix is detected.
    /// Guards: Generated nonword prefixes decode to the exact nonword category.
    /// Kind: policy
    /// Not a type: FragmentObservation retains the exact raw source with the model admitted by the
    ///   native word parser. Positive cases must pass that edge before observations. Lexical
    ///   classification and output spelling remain actual grammar policy. Nonempty lowercase bodies
    ///   with literal ampersand-tilde must admit and retain WordCategory Nonword.
    /// State: [proptest-local-cases]
    /// Concurrency: [proptest-case-isolation]
    #[test]
    fn category_nonword_always_detected(text in "[a-z]+") {
        // &~ prefix = nonword/babbling (per CHAT/JFlex spec)
        let input = format!("&~{}", text);
        let [parser] = parser_suite_for_proptest()?;
        let observed_word = parser.observe_word(&input)?;
        let word = observed_word.model();
        prop_assert_eq!(
            word.category(),
            Some(&WordCategory::Nonword),
            "[{}] failed to detect nonword category in '{}'",
            parser.name(),
            input
        );
    }

    /// Verifies the phonological-fragment category prefix is detected.
    /// Guards: Generated fragment prefixes decode to the exact fragment category.
    /// Kind: policy
    /// Not a type: FragmentObservation retains the exact raw source with the model admitted by the
    ///   native word parser. Positive cases must pass that edge before observations. Lexical
    ///   classification and output spelling remain actual grammar policy. Nonempty lowercase bodies
    ///   with literal ampersand-plus must admit and retain WordCategory PhonologicalFragment.
    /// State: [proptest-local-cases]
    /// Concurrency: [proptest-case-isolation]
    #[test]
    fn category_phonological_fragment_always_detected(
        text in "[a-z]+"
    ) {
        // &+ prefix = phonological fragment (per CHAT/JFlex spec)
        let input = format!("&+{}", text);
        let [parser] = parser_suite_for_proptest()?;
        let observed_word = parser.observe_word(&input)?;
        let word = observed_word.model();
        prop_assert_eq!(
            word.category(),
            Some(&WordCategory::PhonologicalFragment),
            "[{}] failed to detect phonological fragment category in '{}'",
            parser.name(),
            input
        );
    }
}
