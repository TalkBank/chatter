//! Structural roundtrip property tests for %mor tiers.
//!
//! Generates valid %mor content strings from components (POS, lemma, features,
//! clitics) and verifies parse → serialize → reparse stability through the native parser.

use proptest::prelude::*;
use talkbank_model::WriteChat;
use talkbank_parser::TreeSitterParser;

use super::{FragmentObservation, slow_test_config};

/// Strategy for POS categories (common UD tags).
fn pos_tag() -> impl Strategy<Value = &'static str> {
    prop_oneof![
        Just("noun"),
        Just("verb"),
        Just("pron"),
        Just("det"),
        Just("adj"),
        Just("adv"),
        Just("prep"),
        Just("conj"),
        Just("aux"),
        Just("n:prop"),
        Just("v:aux"),
    ]
}

/// Strategy for lemma strings.
fn lemma() -> impl Strategy<Value = String> {
    "[a-z]{1,8}"
}

/// Strategy for flat features (no key=value, just value).
fn flat_feature() -> impl Strategy<Value = &'static str> {
    prop_oneof![
        Just("Prs"),
        Just("Past"),
        Just("Fin"),
        Just("Ind"),
        Just("Pres"),
        Just("Nom"),
        Just("Acc"),
        Just("Plur"),
        Just("Sing"),
        Just("S1"),
        Just("S3"),
    ]
}

/// Strategy for a single mor word: `POS|lemma[-feature]*`
fn mor_word_str() -> impl Strategy<Value = String> {
    (
        pos_tag(),
        lemma(),
        prop::collection::vec(flat_feature(), 0..4),
    )
        .prop_map(|(pos, lem, features)| {
            let mut s = format!("{}|{}", pos, lem);
            for f in features {
                s.push('-');
                s.push_str(f);
            }
            s
        })
}

/// Strategy for a mor item (main word + optional clitic).
fn mor_item_str() -> impl Strategy<Value = String> {
    (mor_word_str(), prop::option::of(mor_word_str())).prop_map(|(main, clitic)| match clitic {
        Some(c) => format!("{}~{}", main, c),
        None => main,
    })
}

/// Complete MOR source carries its required terminator after one or more items.
fn mor_content() -> impl Strategy<Value = String> {
    (
        prop::collection::vec(mor_item_str(), 1..5),
        prop_oneof![Just("."), Just("?"), Just("!")],
    )
        .prop_map(|(items, term)| {
            let mut s = items.join(" ");
            s.push(' ');
            s.push_str(term);
            s
        })
}

proptest! {
    #![proptest_config(slow_test_config())]

    /// Single mor word roundtrips.
    /// Guards: Generated single morphology words preserve exact lexical serialization.
    /// Kind: contract
    /// Not a type: FragmentObservation carries the exact native source with its admitted model and
    ///   exposes shared read-only operations. Concrete constructors select the word main MOR or GRA
    ///   entry, and refusal or findings prevent a positive observation. Selected POS categories
    ///   alphabetic lemmas and feature sequences must admit through the actual MOR-word entry and
    ///   retain their source spelling.
    /// State: [proptest-samples-declared-syntactic-state]
    /// Concurrency: [native-state-fragment-observations-isolation]
    #[test]
    fn single_mor_word_roundtrip(word in mor_word_str()) {
        let parser = TreeSitterParser::new().map_err(|error| TestCaseError::fail(error.to_string()))?;
        let observed = FragmentObservation::parse_mor_word(&parser, &word)?;
        let output = observed.model().to_chat_string();
        prop_assert_eq!(output.as_str(), observed.source());
    }

    /// Mor word with clitic roundtrips.
    /// Guards: Generated clitic morphology items preserve complete tier content.
    /// Kind: contract
    /// Not a type: FragmentObservation carries the exact native source with its admitted model and
    ///   exposes shared read-only operations. Concrete constructors select the word main MOR or GRA
    ///   entry, and refusal or findings prevent a positive observation. An actual generated main
    ///   word with optional post-clitic and required period must admit without findings and retain
    ///   the full item encoding.
    /// State: [proptest-samples-declared-syntactic-state]
    /// Concurrency: [native-state-fragment-observations-isolation]
    #[test]
    fn mor_clitic_roundtrip(item in mor_item_str()) {
        let parser = TreeSitterParser::new().map_err(|error| TestCaseError::fail(error.to_string()))?;
        let content = format!("{item} .");
        let observed = FragmentObservation::parse_mor(&parser, &content)?;
        let output = observed.model().to_content();
        prop_assert_eq!(output.as_str(), observed.source());
    }

    /// Full mor tier content roundtrips.
    /// Guards: Generated morphology tier source preserves every item and required terminator.
    /// Kind: contract
    /// Not a type: FragmentObservation carries the exact native source with its admitted model and
    ///   exposes shared read-only operations. Concrete constructors select the word main MOR or GRA
    ///   entry, and refusal or findings prevent a positive observation. One-to-four generated
    ///   morphology items and a required selected terminator must admit and serialize exactly with
    ///   no findings.
    /// State: [proptest-samples-declared-syntactic-state]
    /// Concurrency: [native-state-fragment-observations-isolation]
    #[test]
    fn mor_tier_content_roundtrip(content in mor_content()) {
        let parser = TreeSitterParser::new().map_err(|error| TestCaseError::fail(error.to_string()))?;
        let observed = FragmentObservation::parse_mor(&parser, &content)?;
        let output = observed.model().to_content();
        prop_assert_eq!(output.as_str(), observed.source());
    }

    /// Double roundtrip is stable for mor tiers.
    /// Guards: Generated morphology serialization reaches a native fixed point.
    /// Kind: contract
    /// Not a type: FragmentObservation carries the exact native source with its admitted model and
    ///   exposes shared read-only operations. Concrete constructors select the word main MOR or GRA
    ///   entry, and refusal or findings prevent a positive observation. Complete generated
    ///   morphology content must admit without findings at both passes and preserve identical
    ///   second-pass writer content.
    /// State: [proptest-samples-declared-syntactic-state]
    /// Concurrency: [native-state-fragment-observations-isolation]
    #[test]
    fn mor_double_roundtrip_stable(content in mor_content()) {
        let parser = TreeSitterParser::new().map_err(|error| TestCaseError::fail(error.to_string()))?;
        let observed = FragmentObservation::parse_mor(&parser, &content)?;
        let output = observed.model().to_content();
        let second = FragmentObservation::parse_mor(&parser, &output)?;
        prop_assert_eq!(second.model().to_content(), output);
    }
}
