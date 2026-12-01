//! Flow-tier suffix recognition on authored CHAT.

#![allow(clippy::expect_used)]

use talkbank_model::model::{DependentTier, FlowReading, WriteChat};
use talkbank_model::{ChatParser, SourceParseAttempt};
use talkbank_parser_tests::repo_paths::spec_example;
use talkbank_parser_tests::test_error::TestError;

/// Guards: The longest written terminator, any following media bullet, and a permitted absence
///   are retained by the flow-tier reader on both parsers' models.
/// Kind: contract
/// Not a type: One closed spelling table ties lookup and writing to the same variant. The actual
///   source suffix determines which overlapping token wins and whether timing follows it.
/// State: [committed-source-bytes]
/// Concurrency: Each selected backend reads one fixture locally and uses its own source-bound
///   model to inspect the borrowed flow tier.
#[test]
fn flow_suffix_retains_the_complete_marker_before_timing() -> Result<(), TestError> {
    fn inspect(parser: &impl ChatParser, source: &str, suffix: Option<&str>, bullet: Option<&str>) {
        let parsed = SourceParseAttempt::parse(parser, source)
            .admit()
            .expect("authored flow example parses");
        let utterance = parsed
            .document()
            .utterances()
            .next()
            .expect("flow utterance");
        let reading = utterance
            .dependent_tiers
            .iter()
            .find_map(|entry| {
                if let DependentTier::Flo(tier) = &entry.tier {
                    FlowReading::of(tier.as_str())
                } else {
                    None
                }
            })
            .expect("fixture has readable flow text");
        assert_eq!(
            reading
                .terminator()
                .map(WriteChat::to_chat_string)
                .as_deref(),
            suffix,
        );
        assert_eq!(reading.timing(), bullet);
        assert_eq!(reading.misplaced_terminator(), None);
    }

    let tree = talkbank_parser::TreeSitterParser::new()?;
    let native = talkbank_parser_re2c::Re2cParser::new();
    for (example, suffix, bullet) in [
        ("a-final-self-interrupted-question.cha", Some("+//?"), None),
        (
            "a-quotation-follows-a-flowing-utterance.cha",
            Some("+\"/."),
            None,
        ),
        (
            "a-final-question-after-a-multibyte-word.cha",
            Some("?"),
            None,
        ),
        (
            "conversation-analysis-flow-without-a-final-marker.cha",
            None,
            None,
        ),
        (
            "a-media-bullet-after-the-final-terminator.cha",
            Some("."),
            Some("\u{15}0_1000\u{15}"),
        ),
    ] {
        let source = spec_example(&format!("rules/E779/{example}"));
        inspect(&tree, &source, suffix, bullet);
        inspect(&native, &source, suffix, bullet);
    }
    Ok(())
}
