//! Unsupported-line recovery retains source locations and following utterances.

use crate::fixture_utils::NativeSource;
use std::borrow::Cow;
use talkbank_model::model::WriteChat;
use talkbank_model::{ChatParser, CompletedDiagnostics, ErrorCode, ErrorCollector, Span};

fn check(parser: &impl ChatParser, source: &str, offset: usize) -> (String, Vec<Span>) {
    let observed = NativeSource::new(source, offset)
        .unwrap()
        .file(parser)
        .unwrap();
    let file = observed
        .recovered_model()
        .expect("unsupported lines retain the surrounding document");
    let diagnostics = observed.findings();
    for error in diagnostics {
        assert_eq!(error.code, ErrorCode::UnexpectedLineType);
        let span = error.location.span().expect("located diagnostic");
        assert!(span.start() >= offset);
        let text = &source[span.start() - offset..span.end() - offset];
        assert!(text.ends_with('\n'));
        assert!(!text.starts_with(['@', '*', '%', '\t']));
        let context = error.context.as_ref().unwrap();
        assert_eq!(
            &context.source_text[context.span.start()..context.span.end()],
            text,
        );
    }
    (
        file.unvalidated_text().into_unvalidated_string(),
        diagnostics
            .iter()
            .map(|e| e.location.span().expect("located diagnostic"))
            .collect(),
    )
}

/// Guards: Unsupported logical lines retain exact native source findings
/// Kind: wire
/// Not a type: `NativeSource` admits the actual source range. Its consuming fixed parser operations
///   alone can construct `CompletedNative`. Private state payloads retain the exact source, outcome
///   and intrinsically completed findings. Clean and reported-refusal transitions expose distinct
///   capabilities.  Authored bare and tab-continuation source must retain E326 severity line
///   extents original diagnostic context and surrounding rendered utterances through both real
///   parsers.
/// State: [spec-examples-reference]
/// Concurrency: [spec-examples-once]
#[test]
fn unsupported_line_reports_the_same_rule_and_source_in_both_backends() {
    let canonical = talkbank_parser::TreeSitterParser::new().unwrap();
    let re2c = talkbank_parser_re2c::Re2cParser::new();
    // This exact-code/source/rendering comparison covers the original bare-line
    // and TAB-continuation cases. The same-verdict error-parity suite covers every
    // E326 example; space-indented recovery need not produce identical models.
    for example in [
        "rules/E326/unsupported-line.cha",
        "rules/E326/two-unsupported-lines.cha",
        "rules/E326/a-tab-indented-continuation-belongs-to-its-main-tier.cha",
    ] {
        let authored = talkbank_parser_tests::repo_paths::spec_example(example);
        let source = authored.as_str();
        for source in [
            Cow::Borrowed(source),
            Cow::Owned(talkbank_parser_tests::line_ending::re_ended(source, "\r\n")),
        ] {
            for offset in [0, 200] {
                assert_eq!(
                    check(&canonical, &source, offset),
                    check(&re2c, &source, offset)
                );
            }
        }
    }
}

/// Guards: Retired dependent tiers preserve their written identity
/// Kind: contract
/// Not a type: `NativeSource` admits the actual source range. Its consuming fixed parser operations
///   alone can construct `CompletedNative`. Private state payloads retain the exact source, outcome
///   and intrinsically completed findings. Clean and reported-refusal transitions expose distinct
///   capabilities.  Seven authored labels must retain their unsupported user-defined or current MOR
///   interpretation original body and E605 policy. The helper derives label body and tier bytes
///   from its sole source argument.
/// State: seven committed E605 examples (the retired tiers, `%mor` and `%xtrn`), each read once;
///   every parse, fragment reparse and validation owns its own collector, and no file is written.
/// Concurrency: none
#[test]
fn retired_tier_identity_is_not_promoted_to_morphology() {
    use talkbank_model::{DependentTier, TranscriptName};
    fn check(parser: &impl ChatParser, source: &str) {
        let tier_line = source.lines().find(|line| line.starts_with('%')).unwrap();
        let (label, payload) = tier_line[1..].split_once(":\t").unwrap();
        let observed = NativeSource::new(source, 19).unwrap().file(parser).unwrap();
        let file = observed
            .recovered_model()
            .expect("retired tier retains the document");
        let validation = ErrorCollector::new();
        file.clone().report(
            talkbank_model::validation::ReportCoverage::new(
                talkbank_model::RuleSelection::new(),
                talkbank_model::validation::AlignmentValidation::Structure,
            ),
            &validation,
            TranscriptName::Anonymous,
        );
        let validation = CompletedDiagnostics::admit(validation.into_vec()).unwrap();
        let tier = &file.utterances().next().unwrap().dependent_tiers[0].tier;
        let unsupported = !matches!(label, "mor" | "xtrn");
        if let DependentTier::Unsupported(raw) = tier {
            assert!(unsupported);
            assert_eq!(raw.label.as_str(), label);
            assert_eq!(raw.content.as_ref().unwrap().as_str(), payload);
        } else if let DependentTier::Mor(_) = tier {
            assert_eq!(label, "mor");
        } else if let DependentTier::UserDefined(raw) = tier {
            assert_eq!(raw.label.as_str(), "xtrn");
        } else {
            panic!("unexpected tier: {tier:?}");
        }
        let mut diagnostics = observed.findings().iter().chain(validation.diagnostics());
        assert_eq!(
            diagnostics.any(|error| error.code == ErrorCode::UnsupportedDependentTier),
            unsupported,
            "{label}: parse {:?}, validation {:?}",
            observed.findings(),
            validation.diagnostics()
        );
        assert!(
            file.unvalidated_text()
                .into_unvalidated_string()
                .lines()
                .any(|line| line == tier_line)
        );
        let fragment_observation = NativeSource::new(tier_line, 19)
            .unwrap()
            .dependent(parser)
            .unwrap();
        let fragment = fragment_observation
            .recovered_model()
            .expect("retired tier fragment is retained");
        assert_eq!(fragment.to_chat_string(), tier.to_chat_string());
    }
    let tree = talkbank_parser::TreeSitterParser::new().unwrap();
    let native = talkbank_parser_re2c::Re2cParser::new();
    // The retired-tier and morphology-label examples of E605's page.
    for example in [
        "rules/E605/retired-trn-morphology.cha",
        "rules/E605/retired-trn-free-text.cha",
        "rules/E605/retired-grt.cha",
        "rules/E605/retired-tra.cha",
        "rules/E605/retired-umor.cha",
        "rules/E605/mor-tier.cha",
        "rules/E605/x-trn-tier.cha",
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(example);
        check(&tree, &source);
        check(&native, &source);
    }
}

/// Guards: Malformed text retains unreadable state through JSON
/// Kind: wire
/// Not a type: `NativeSource` admits the actual source range. Its consuming fixed parser operations
///   alone can construct `CompletedNative`. Private state payloads retain the exact source, outcome
///   and intrinsically completed findings. Clean and reported-refusal transitions expose distinct
///   capabilities.  Actual unclosed com and user-defined text bullets must preserve unreadable
///   marker extents refuse writer import and remain distinct from the authored legal wire controls.
/// State: [spec-examples-reference]
/// Concurrency: [spec-examples-once]
#[test]
fn malformed_text_tiers_cannot_become_shortened_valid_content() {
    use talkbank_model::TranscriptName;
    #[derive(Clone, Copy)]
    enum TextState {
        Parsed,
        Rejected,
    }
    let parser = talkbank_parser_re2c::Re2cParser::new();
    for (title, expected) in [
        (
            "rules/E316/malformed-media-syntax-in-com-text-is-marked-unreadable.cha",
            TextState::Rejected,
        ),
        (
            "rules/E316/closed-media-syntax-in-com-text-is-read-as-text.cha",
            TextState::Parsed,
        ),
        (
            "rules/E316/malformed-media-syntax-in-xnote-text-is-marked-unreadable.cha",
            TextState::Rejected,
        ),
        (
            "rules/E316/closed-media-syntax-in-xnote-text-is-read-as-text.cha",
            TextState::Parsed,
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(title);
        let source = source.as_str();
        let tier_line = source.lines().find(|line| line.starts_with('%')).unwrap();
        let observed = NativeSource::new(source, 23)
            .unwrap()
            .file(&parser)
            .unwrap();
        let file = observed
            .recovered_model()
            .expect("text recovery preserves the file");
        assert_eq!(
            observed.findings().iter().any(|finding| finding.is_error()),
            matches!(expected, TextState::Rejected)
        );
        let entry = file
            .utterances()
            .next()
            .unwrap()
            .dependent_tiers
            .last()
            .unwrap();
        assert_eq!(entry.kind(), tier_line[1..].split_once(':').unwrap().0);
        let wire = serde_json::to_string(file).unwrap();
        match expected {
            TextState::Rejected => {
                // The unreadable body becomes the shared marker: its label and
                // the location of its line, and no text that could be
                // mistaken for the tier's content.
                let talkbank_model::DependentTier::UnreadableText(marker) = &entry.tier else {
                    panic!("malformed text must become the unreadable-text marker");
                };
                let span = marker.location().span().unwrap();
                assert_eq!(
                    source[span.start() - 23..span.end() - 23].trim_end_matches(['\r', '\n']),
                    tier_line
                );
                assert!(
                    !file
                        .unvalidated_text()
                        .into_unvalidated_string()
                        .contains(tier_line),
                    "a marker writes no line"
                );
                // The refusal survives JSON: the document cannot be imported.
                assert!(
                    talkbank_model::validation::ValidChatFile::from_json(
                        &wire,
                        talkbank_model::model::TranscriptName::Anonymous
                    )
                    .is_err()
                );
            }
            TextState::Parsed => {
                assert!(
                    file.unvalidated_text()
                        .into_unvalidated_string()
                        .lines()
                        .any(|line| line == tier_line),
                    "readable text changed source: {tier_line:?}"
                );
                // Readable text imports from its JSON as a valid transcript.
                if let Err(refusal) = talkbank_model::validation::ValidChatFile::from_json(
                    &wire,
                    TranscriptName::Anonymous,
                ) {
                    panic!("readable text must import as valid: {refusal}");
                }
            }
        }
    }
}

/// Guards: Incomplete dependent prefixes retain nonwritable recovery
/// Kind: wire
/// Not a type: `NativeSource` admits the actual source range. Its consuming fixed parser operations
///   alone can construct `CompletedNative`. Private state payloads retain the exact source, outcome
///   and intrinsically completed findings. Clean and reported-refusal transitions expose distinct
///   capabilities.  Authored incomplete prefixes must retain unreadable geometry through file and
///   JSON paths and be refused as fragments, while actual legal prefixes retain writable and
///   validation behavior through both.
/// State: [spec-examples-reference]
/// Concurrency: [spec-examples-once]
#[test]
fn incomplete_dependent_prefixes_retain_rejection_through_json() {
    use talkbank_model::TranscriptName;
    enum Expected {
        Recovered,
        Parsed,
    }
    let parser = talkbank_parser_re2c::Re2cParser::new();
    for (example, expected) in [
        (
            "rules/E602/tier-name-without-colon.cha",
            Expected::Recovered,
        ),
        ("rules/E602/space-instead-of-tab.cha", Expected::Recovered),
        ("rules/E602/name-colon-tab.cha", Expected::Parsed),
    ] {
        let authored = talkbank_parser_tests::repo_paths::spec_example(example);
        let authored = authored.as_str();
        for source in [
            Cow::Borrowed(authored),
            Cow::Owned(authored.replace('\n', "\r\n")),
        ] {
            let tier_line = source.lines().find(|line| line.starts_with('%')).unwrap();
            for origin in [0, 23] {
                let observed = NativeSource::new(&source, origin)
                    .unwrap()
                    .file(&parser)
                    .unwrap();
                let file = observed
                    .recovered_model()
                    .expect("incomplete prefix retains the file");
                let entry = &file.utterances().next().unwrap().dependent_tiers[0];
                if matches!(expected, Expected::Recovered) {
                    let talkbank_model::DependentTier::UnreadableText(marker) = &entry.tier else {
                        panic!("an incomplete prefix must not supply parsed tier content");
                    };
                    let span = marker.location().span().unwrap();
                    assert_eq!(
                        source[span.start() - origin..span.end() - origin]
                            .trim_end_matches(['\r', '\n']),
                        tier_line
                    );
                }
                let fragment_observation = NativeSource::new(tier_line, origin)
                    .unwrap()
                    .dependent(&parser)
                    .unwrap();
                // A recovered tier fragment is refused; a legal one keeps
                // the file's tier exactly.
                match (fragment_observation.recovered_model(), &expected) {
                    (None, Expected::Recovered) => {}
                    (Some(fragment), Expected::Parsed) => assert_eq!(
                        fragment.to_chat_string().trim_end_matches(['\r', '\n']),
                        entry.tier.to_chat_string().trim_end_matches(['\r', '\n'])
                    ),
                    (Some(_), Expected::Recovered) => {
                        panic!("{tier_line:?}: a recovered tier fragment returned as parsed")
                    }
                    (None, Expected::Parsed) => panic!("{tier_line:?}: a legal tier refused"),
                }
                let wire = serde_json::to_string(file).unwrap();
                let validation = ErrorCollector::new();
                file.clone().report(
                    talkbank_model::validation::ReportCoverage::new(
                        talkbank_model::RuleSelection::new(),
                        talkbank_model::validation::AlignmentValidation::Structure,
                    ),
                    &validation,
                    TranscriptName::Anonymous,
                );
                let validation = CompletedDiagnostics::admit(validation.into_vec()).unwrap();
                match expected {
                    Expected::Recovered => {
                        assert!(observed.findings().iter().any(|finding| finding.is_error()));
                        assert!(
                            fragment_observation
                                .findings()
                                .iter()
                                .any(|finding| finding.is_error())
                        );
                        // The parse reported the line; no writer can admit the
                        // document from the parse, nor import it from its JSON.
                        assert!(
                            talkbank_model::validation::ValidChatFile::from_json(
                                &wire,
                                talkbank_model::model::TranscriptName::Anonymous
                            )
                            .is_err(),
                            "{tier_line:?} became writable model data"
                        );
                        assert!(
                            !file
                                .unvalidated_text()
                                .into_unvalidated_string()
                                .contains(tier_line),
                            "recovery repaired the malformed prefix: {}",
                            file.unvalidated_text().into_unvalidated_string()
                        );
                    }
                    Expected::Parsed => {
                        assert!(
                            observed
                                .findings()
                                .iter()
                                .all(|finding| !finding.is_error())
                        );
                        assert!(
                            fragment_observation
                                .findings()
                                .iter()
                                .all(|finding| !finding.is_error())
                        );
                        assert!(
                            validation
                                .diagnostics()
                                .iter()
                                .all(|finding| !finding.is_error())
                        );
                    }
                }
            }
        }
    }
}
