//! Structural roundtrip property tests for main tiers.
//!
//! Generates valid main tier lines from components (speaker, words, terminators,
//! pauses, fillers) and verifies parse → serialize → reparse stability.

use proptest::prelude::*;
use talkbank_parser::TreeSitterParser;

use super::{FragmentObservation, slow_test_config};

/// Strategy for speaker codes (3-letter uppercase).
fn speaker_code() -> impl Strategy<Value = &'static str> {
    prop_oneof![
        Just("CHI"),
        Just("MOT"),
        Just("FAT"),
        Just("INV"),
        Just("EXP"),
    ]
}

/// Strategy for a simple word.
fn word() -> impl Strategy<Value = String> {
    "[a-z]{1,8}"
}

/// Strategy for a terminator.
fn terminator() -> impl Strategy<Value = &'static str> {
    prop_oneof![Just("."), Just("?"), Just("!"),]
}

/// Strategy for a content element (word, filler, or pause).
fn content_element() -> impl Strategy<Value = String> {
    prop_oneof![
        4 => word(),
        1 => word().prop_map(|w| format!("&-{}", w)),       // filler
        1 => Just("(.)".to_string()),                         // short pause
    ]
}

/// Strategy for a full main tier line.
fn main_tier_line() -> impl Strategy<Value = String> {
    (
        speaker_code(),
        prop::collection::vec(content_element(), 1..6),
        terminator(),
    )
        .prop_map(|(speaker, words, term)| format!("*{}:\t{} {}", speaker, words.join(" "), term))
}

proptest! {
    #![proptest_config(slow_test_config())]

    /// Simple main tier roundtrips.
    /// Guards: Generated mixed main tiers preserve their complete source encoding.
    /// Kind: contract
    /// Not a type: FragmentObservation carries the exact native source with its admitted model and
    ///   exposes shared read-only operations. Concrete constructors select the word main MOR or GRA
    ///   entry, and refusal or findings prevent a positive observation. Selected speaker codes
    ///   words fillers pauses and terminators must all admit and roundtrip through native main-tier
    ///   parsing.
    /// State: [proptest-samples-declared-syntactic-state]
    /// Concurrency: [native-state-fragment-observations-isolation]
    #[test]
    fn simple_main_tier_roundtrip(line in main_tier_line()) {
        let parser = TreeSitterParser::new().map_err(|error| TestCaseError::fail(error.to_string()))?;
        let observed = FragmentObservation::parse_main(&parser, &line)?;
        let output = observed.model().to_chat();
        prop_assert_eq!(output.as_str(), observed.source());
    }

    /// Main tier with just words and terminator.
    /// Guards: Generated plain main tiers preserve speaker word and terminator bytes.
    /// Kind: contract
    /// Not a type: FragmentObservation carries the exact native source with its admitted model and
    ///   exposes shared read-only operations. Concrete constructors select the word main MOR or GRA
    ///   entry, and refusal or findings prevent a positive observation. One-to-four lowercase words
    ///   with a selected three-letter speaker and period question or exclamation must admit and
    ///   roundtrip exactly.
    /// State: [proptest-samples-declared-syntactic-state]
    /// Concurrency: [native-state-fragment-observations-isolation]
    #[test]
    fn plain_words_main_tier_roundtrip(
        speaker in speaker_code(),
        words in prop::collection::vec(word(), 1..5),
        term in terminator()
    ) {
        let parser = TreeSitterParser::new().map_err(|error| TestCaseError::fail(error.to_string()))?;
        let line = format!("*{}:\t{} {}", speaker, words.join(" "), term);
        let observed = FragmentObservation::parse_main(&parser, &line)?;
        let output = observed.model().to_chat();
        prop_assert_eq!(output.as_str(), observed.source());
    }

    /// Main tier with fillers roundtrips.
    /// Guards: Generated filler main tiers preserve marked and context words.
    /// Kind: contract
    /// Not a type: FragmentObservation carries the exact native source with its admitted model and
    ///   exposes shared read-only operations. Concrete constructors select the word main MOR or GRA
    ///   entry, and refusal or findings prevent a positive observation. A literal CHI speaker with
    ///   one marked filler and one context word must admit and preserve its selected terminator and
    ///   original source.
    /// State: [proptest-samples-declared-syntactic-state]
    /// Concurrency: [native-state-fragment-observations-isolation]
    #[test]
    fn filler_main_tier_roundtrip(
        filler_word in word(),
        context_word in word(),
        term in terminator()
    ) {
        let parser = TreeSitterParser::new().map_err(|error| TestCaseError::fail(error.to_string()))?;
        let line = format!("*CHI:\t&-{} {} {}", filler_word, context_word, term);
        let observed = FragmentObservation::parse_main(&parser, &line)?;
        let output = observed.model().to_chat();
        prop_assert_eq!(output.as_str(), observed.source());
    }

    /// Double roundtrip is stable for main tiers.
    /// Guards: Generated main-tier serialization reaches a native fixed point.
    /// Kind: contract
    /// Not a type: FragmentObservation carries the exact native source with its admitted model and
    ///   exposes shared read-only operations. Concrete constructors select the word main MOR or GRA
    ///   entry, and refusal or findings prevent a positive observation. Mixed word filler and pause
    ///   lines must admit without findings on both passes and preserve identical complete writer
    ///   output.
    /// State: [proptest-samples-declared-syntactic-state]
    /// Concurrency: [native-state-fragment-observations-isolation]
    #[test]
    fn main_tier_double_roundtrip_stable(line in main_tier_line()) {
        let parser = TreeSitterParser::new().map_err(|error| TestCaseError::fail(error.to_string()))?;
        let observed = FragmentObservation::parse_main(&parser, &line)?;
        let output = observed.model().to_chat();
        let second = FragmentObservation::parse_main(&parser, &output)?;
        prop_assert_eq!(second.model().to_chat(), output);
    }
}
