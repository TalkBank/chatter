#![allow(unused_imports)]

//! Property 3: Form Types Are Always Detected
//!
//! Native form admission is mandatory for every generated positive case.

use super::*;
use proptest::prelude::*;
use talkbank_model::model::FormType;

proptest! {
    #![proptest_config(slow_test_config())]

    /// Verifies `@b` form types are detected.
    /// Guards: Generated B form suffixes retain their exact classification.
    /// Kind: policy
    /// Not a type: FragmentObservation retains the exact raw source with the model admitted by the
    ///   native word parser. Positive cases must pass that edge before observations. Lexical
    ///   classification and output spelling remain actual grammar policy. Nonempty lowercase bodies
    ///   with literal at-b suffix must admit and retain FormType B.
    /// State: [proptest-local-cases]
    /// Concurrency: [proptest-case-isolation]
    #[test]
    fn form_type_b_always_detected(text in "[a-z]+") {
        let input = format!("{}@b", text);
        let [parser] = parser_suite_for_proptest()?;
        let observed_word = parser.observe_word(&input)?;
        let word = observed_word.model();
        prop_assert_eq!(
            word.form_type(),
            Some(&FormType::B),
            "[{}] failed to detect form type B in '{}'",
            parser.name(),
            input
        );
    }

    /// Verifies `@c` form types are detected.
    /// Guards: Generated C form suffixes retain their exact classification.
    /// Kind: policy
    /// Not a type: FragmentObservation retains the exact raw source with the model admitted by the
    ///   native word parser. Positive cases must pass that edge before observations. Lexical
    ///   classification and output spelling remain actual grammar policy. Nonempty lowercase bodies
    ///   with literal at-c suffix must admit and retain FormType C.
    /// State: [proptest-local-cases]
    /// Concurrency: [proptest-case-isolation]
    #[test]
    fn form_type_c_always_detected(text in "[a-z]+") {
        let input = format!("{}@c", text);
        let [parser] = parser_suite_for_proptest()?;
        let observed_word = parser.observe_word(&input)?;
        let word = observed_word.model();
        prop_assert_eq!(
            word.form_type(),
            Some(&FormType::C),
            "[{}] failed to detect form type C in '{}'",
            parser.name(),
            input
        );
    }

    /// Verifies `@d` form types are detected.
    /// Guards: Generated D form suffixes retain their exact classification.
    /// Kind: policy
    /// Not a type: FragmentObservation retains the exact raw source with the model admitted by the
    ///   native word parser. Positive cases must pass that edge before observations. Lexical
    ///   classification and output spelling remain actual grammar policy. Nonempty lowercase bodies
    ///   with literal at-d suffix must admit and retain FormType D.
    /// State: [proptest-local-cases]
    /// Concurrency: [proptest-case-isolation]
    #[test]
    fn form_type_d_always_detected(text in "[a-z]+") {
        let input = format!("{}@d", text);
        let [parser] = parser_suite_for_proptest()?;
        let observed_word = parser.observe_word(&input)?;
        let word = observed_word.model();
        prop_assert_eq!(
            word.form_type(),
            Some(&FormType::D),
            "[{}] failed to detect form type D in '{}'",
            parser.name(),
            input
        );
    }
}
