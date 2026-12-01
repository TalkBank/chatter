#![allow(unused_imports)]

//! Property 6: Error Messages Are Helpful
//!
//! Arbitrary native word rejection retains nonempty diagnostic messages.

use super::*;
use proptest::prelude::*;

proptest! {
    #![proptest_config(slow_test_config())]

    /// Verifies parser-emitted diagnostics always contain non-empty messages.
    /// Guards: Native word refusal retains nonempty diagnostic wording.
    /// Kind: contract
    /// Not a type: The native parser owns the actual diagnostic batch for each raw word refusal. No
    ///   admitted word is fabricated from rejected source. Arbitrary generated non-control source
    ///   may admit or reject while every emitted rejection diagnostic must retain a nonempty
    ///   message.
    /// State: [proptest-local-cases]
    /// Concurrency: [proptest-case-isolation]
    #[test]
    fn errors_have_non_empty_messages(s in "\\PC*") {
        let [parser] = parser_suite_for_proptest()?;
        if let Err(errors) = parser.parse_word(&s) {
            for error in &errors.errors {
                // Property: error messages should be non-empty
                prop_assert!(
                    !error.message.is_empty(),
                    "[{}] produced empty error message for '{}'",
                    parser.name(),
                    s
                );
            }
        }
    }
}

// Regular test (not property-based)
