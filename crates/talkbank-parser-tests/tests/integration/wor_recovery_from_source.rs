//! Rejected word-timing source stays explicit through file parsing and JSON.
use super::completed;
use talkbank_model::ReadChatFile as _;

use talkbank_model::{
    ChatParser, DependentTier, ErrorCode, ErrorCollector, ParseHealthTier, ParseOutcome, WriteChat,
};

fn control(parser: &impl ChatParser, source: &str) -> DependentTier {
    let errors = ErrorCollector::new();
    let file = parser
        .parse_chat_file(source, 0, &errors)
        .into_option()
        .unwrap();
    assert!(
        !completed(errors)
            .into_diagnostics()
            .iter()
            .any(|e| e.is_error())
    );
    let tiers: Vec<_> = file
        .utterances()
        .flat_map(|u| &u.dependent_tiers)
        .filter(|e| e.kind() == "wor")
        .collect();
    assert_eq!(tiers.len(), 3);
    assert!(
        tiers
            .iter()
            .all(|e| matches!(e.tier, DependentTier::Wor(_)))
    );
    tiers.last().unwrap().tier.clone()
}

fn check(
    parser: &impl ChatParser,
    source: &str,
    origin: usize,
    replacement: &DependentTier,
) -> Option<talkbank_model::Span> {
    let errors = ErrorCollector::new();
    let ParseOutcome::Parsed(file) = parser.parse_chat_file(source, origin, &errors) else {
        panic!("file recovery required");
    };
    let diagnostics = completed(errors).into_diagnostics();
    assert!(diagnostics.iter().any(|e| e.is_error()));
    assert!(
        !diagnostics
            .iter()
            .any(|e| e.code == ErrorCode::UnsupportedDependentTier)
    );
    let utterance = file
        .utterances()
        .find(|u| {
            u.dependent_tiers
                .iter()
                .any(|e| matches!(e.tier, DependentTier::UnparsedWor(_)))
        })
        .expect("raw WOR retained");
    assert!(utterance.wor_tier().is_none());
    assert!(
        utterance
            .parse_health()
            .is_tier_tainted(ParseHealthTier::Wor)
    );
    assert!(!utterance.parse_health().can_resolve_wor_timing_sidecar());
    let entry = utterance
        .dependent_tiers
        .iter()
        .find(|e| e.kind() == "wor")
        .unwrap();
    let DependentTier::UnparsedWor(raw) = &entry.tier else {
        panic!("raw variant");
    };
    let span = raw.location().span().unwrap();
    assert_eq!(
        raw.source(),
        &source[span.start() - origin..span.end() - origin]
    );
    assert!(
        file.unvalidated_text()
            .into_unvalidated_string()
            .contains(&raw.to_chat_string())
    );
    let mut tiers = utterance.dependent_tiers.clone();
    let count = tiers.len();
    talkbank_transform::dependent_tiers::replace_or_add_tier(&mut tiers, replacement.clone());
    assert_eq!(tiers.len(), count);
    assert_eq!(
        &tiers.iter().find(|e| e.kind() == "wor").unwrap().tier,
        replacement
    );
    let body = entry.content_span();
    // The rejected %wor keeps the model from every writer, and its JSON from
    // import, naming the tier.
    let refusal = talkbank_model::validation::ValidChatFile::from_json(
        &serde_json::to_string(&file).unwrap(),
        talkbank_model::model::TranscriptName::Anonymous,
    )
    .expect_err("a rejected %wor is not error-free");
    assert!(refusal.to_string().contains("(%wor) did not parse"));
    body
}

/// Guards: both parsers retain rejected word-tier bytes and geometry, and the file's JSON is refused on import.
/// Kind: contract
/// Not a type: the malformed language-marker bytes and three line endings exercise actual backend recovery and source rebasing across two origins.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn both_backends_retain_rejected_wor_source() {
    let reference = std::fs::read_to_string(
        talkbank_parser_tests::repo_paths::workspace_root().join("corpus/reference/tiers/wor.cha"),
    )
    .unwrap();
    let primary = talkbank_parser::TreeSitterParser::new().unwrap();
    let native = talkbank_parser_re2c::Re2cParser::new();
    let primary_control = control(&primary, &reference);
    let native_control = control(&native, &reference);
    let authored = "%wor:\t[- zho]";
    assert_eq!(reference.matches(authored).count(), 1);
    for damaged in ["%wor:\t[- ]", "%wor:\t[- zho"] {
        for ending in ["\n", "\r\n", "\r"] {
            let source = reference
                .replacen(authored, damaged, 1)
                .replace('\n', ending);
            for origin in [0, 200] {
                check(&primary, &source, origin, &primary_control);
                check(&native, &source, origin, &native_control);
            }
        }
    }
}

/// Guards: unassociated and overflowing timing is refused without losing its exact source.
/// Kind: contract
/// Not a type: the authored association and overflow examples determine word-to-bullet binding and native numeric conversion failures for both parser implementations.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn both_backends_reject_unassociated_wor_timing_without_source_loss() {
    #[derive(Clone, Copy)]
    enum Expected {
        Parsed,
        Rejected,
    }
    fn run(
        parser: &impl ChatParser,
        source: &str,
        replacement: &DependentTier,
        expected: Expected,
    ) {
        for ending in ["\n", "\r\n", "\r"] {
            let source = source.replace('\n', ending);
            for origin in [0, 200] {
                let errors = ErrorCollector::new();
                let input = source
                    .split(['\r', '\n'])
                    .find_map(|line| line.strip_prefix("%wor:\t"))
                    .unwrap();
                let tier = parser.parse_wor_tier(input, origin, &errors);
                if let Expected::Rejected = expected {
                    assert!(
                        matches!(tier, ParseOutcome::Rejected),
                        "{} accepted {input:?}",
                        parser.parser_name()
                    );
                    assert!(
                        completed(errors)
                            .into_diagnostics()
                            .iter()
                            .any(|e| e.is_error())
                    );
                    check(parser, &source, origin, replacement);
                } else {
                    let tier = tier.into_option().unwrap();
                    assert!(errors.is_empty());
                    assert_eq!(tier.word_count(), 2);
                    assert_eq!(
                        tier.words().filter(|w| w.inline_bullet.is_some()).count(),
                        1
                    );
                    let errors = ErrorCollector::new();
                    let file = parser
                        .parse_chat_file(&source, origin, &errors)
                        .into_option()
                        .unwrap();
                    assert!(errors.is_empty());
                    assert!(file.utterances().next().unwrap().wor_tier().is_some());
                }
            }
        }
    }
    let root = talkbank_parser_tests::repo_paths::workspace_root();
    let reference = std::fs::read_to_string(root.join("corpus/reference/tiers/wor.cha")).unwrap();
    let primary = talkbank_parser::TreeSitterParser::new().unwrap();
    let native = talkbank_parser_re2c::Re2cParser::new();
    let replacement = control(&primary, &reference);
    {
        for (name, expected) in [
            ("partial-timing-control.cha", Expected::Parsed),
            ("leading-bullet-has-no-word.cha", Expected::Rejected),
            ("bullet-after-separator-has-no-word.cha", Expected::Rejected),
            (
                "a-second-bullet-cannot-replace-the-first.cha",
                Expected::Rejected,
            ),
        ] {
            let source =
                talkbank_parser_tests::repo_paths::spec_example(&format!("rules/E316/{name}"));
            let example = source.as_str();
            run(&primary, example, &replacement, expected);
            run(&native, example, &replacement, expected);
            if let Expected::Rejected = expected {
                let admitted = primary
                    .admit_word_timing_plan(
                        example,
                        talkbank_model::TranscriptName::Anonymous,
                        |_| talkbank_parser::WordTimingPlan::PreferRetained,
                    )
                    .unwrap();
                let [removed] = admitted.removed_tiers() else {
                    panic!("one rejected WOR receipt")
                };
                assert!(
                    matches!(removed.cause(), talkbank_parser::RemovalCause::OwnLowering { diagnostics, .. } if !diagnostics.is_empty())
                );
                assert!(
                    admitted
                        .document()
                        .utterances()
                        .all(|u| u.wor_tier().is_none())
                );
            }
        }
    }
    let numeric = talkbank_parser_tests::repo_paths::spec_example(
        "rules/E360/wor-overflow-retains-source-without-invented-timing.cha",
    );
    for source in [
        numeric.clone(),
        numeric.replace(
            "\u{15}18446744073709551616_200\u{15}",
            "\u{15}18446744073709551616_200\u{15} \u{15}200_250\u{15}",
        ),
    ] {
        run(&primary, &source, &replacement, Expected::Rejected);
        run(&native, &source, &replacement, Expected::Rejected);
    }
}

/// Guards: Main-tier-only annotations and separators preserve the rejected word-tier body.
/// Kind: contract
/// Not a type: The typed model excludes these constructs. The authored bytes
///   determine whether each parser refuses the fragment and retains the full
///   tier and body span through each line ending and source origin.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn main_tier_only_content_is_rejected_without_erasure_from_wor() {
    /// Whether a `%wor` body is supported word timing or must be rejected.
    #[derive(Clone, Copy)]
    enum Expectation {
        Supported,
        Rejected,
    }

    let root = talkbank_parser_tests::repo_paths::workspace_root();
    let reference = std::fs::read_to_string(root.join("corpus/reference/tiers/wor.cha")).unwrap();
    let primary = talkbank_parser::TreeSitterParser::new().unwrap();
    let native = talkbank_parser_re2c::Re2cParser::new();
    let replacement = control(&primary, &reference);
    fn run(
        parser: &impl ChatParser,
        example: &str,
        expectation: Expectation,
        replacement: &DependentTier,
    ) {
        for ending in ["\n", "\r\n", "\r"] {
            let source = example.replace('\n', ending);
            for origin in [0, 200] {
                let input = source
                    .split(['\r', '\n'])
                    .find_map(|line| line.strip_prefix("%wor:\t"))
                    .unwrap();
                let errors = ErrorCollector::new();
                let parsed = parser.parse_wor_tier(input, origin, &errors);
                match expectation {
                    Expectation::Supported => {
                        let tier = parsed
                            .into_option()
                            .expect("word internals remain supported");
                        assert!(errors.is_empty(), "{}", parser.parser_name());
                        assert_eq!(
                            tier.to_chat_string(),
                            format!("%wor:\t{input}"),
                            "{}",
                            parser.parser_name()
                        );
                        assert_eq!(tier.word_count(), 4);
                    }
                    Expectation::Rejected => {
                        assert!(
                            matches!(parsed, ParseOutcome::Rejected),
                            "{} accepted {input:?}",
                            parser.parser_name()
                        );
                        assert!(
                            completed(errors)
                                .into_diagnostics()
                                .iter()
                                .any(|e| e.is_error())
                        );
                        let body = check(parser, &source, origin, replacement)
                            .expect("rejected WOR preserves its known body geometry");
                        assert_eq!(
                            &source[body.start() - origin..body.end() - origin],
                            input,
                            "{} / {ending:?} / {origin}",
                            parser.parser_name()
                        );
                    }
                }
            }
        }
    }
    for (name, expectation) in [
        (
            "standalone-word-markers-control.cha",
            Expectation::Supported,
        ),
        (
            "word-error-annotation-is-not-timing-content.cha",
            Expectation::Rejected,
        ),
        (
            "word-explanation-is-not-timing-content.cha",
            Expectation::Rejected,
        ),
        (
            "word-replacement-is-not-timing-content.cha",
            Expectation::Rejected,
        ),
        (
            "word-retrace-is-not-timing-content.cha",
            Expectation::Rejected,
        ),
        (
            "word-correction-is-not-timing-content.cha",
            Expectation::Rejected,
        ),
        (
            "action-explanation-is-not-timing-content.cha",
            Expectation::Rejected,
        ),
        (
            "bare-action-is-not-a-display-word.cha",
            Expectation::Rejected,
        ),
        (
            "semicolon-is-not-a-word-timing-separator.cha",
            Expectation::Rejected,
        ),
        (
            "ca-pitch-marker-is-not-a-word-timing-separator.cha",
            Expectation::Rejected,
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(&format!("rules/E316/{name}"));
        run(&primary, &source, expectation, &replacement);
        run(&native, &source, expectation, &replacement);
    }
}
