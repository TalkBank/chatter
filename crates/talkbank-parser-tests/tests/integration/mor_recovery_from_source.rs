//! Shared malformed morphology remains source data, never parsed morphology.

use super::completed;
use talkbank_model::ReadChatFile as _;

use talkbank_model::{
    ChatParser, DependentTier, ErrorCode, ErrorCollector, RuleSelection, TranscriptName, WriteChat,
};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_re2c::Re2cParser;
use talkbank_parser_tests::repo_paths;

// Test concurrency talkbank-parser-tests-mor-recovery-from-source-isolation: each backend
// observation owns its model. Donor tier copies are required by the two independently edited
// recipient models; the original rejected-model review is consumed before editing, without cloning
// that full model.

// Test state talkbank-parser-tests-mor-recovery-from-source-state: mOR recovery scenarios read
// authored spec documents through the admitted root to obtain their actual examples. File-level
// controls embed E601 bytes. Models and wire buffers are owned in memory; repair edits never write
// the spec/reference sources.

/// Guards: Malformed MOR remains raw recovered data through source rebasing, and its JSON is
///   refused on import.
/// Kind: contract
/// Not a type: UnparsedMor and UnparsedGra retain raw source plus explicit recovery identity and
///   block ErrorFreeChatFile admission. ModelReview carries completed findings through a consuming
///   transition back to editable raw data before repair, eliminating a full-model
///   clone/revalidation copy. Model JSON import refuses recovered syntax outright. The two authored empty-POS (E702) malformed forms across line endings offsets and both existing
///   adapters must yield all twenty-four expected raw-source cases and refuse checked
///   construction/sanitizer admission.
/// State: [talkbank-parser-tests-mor-recovery-from-source-state]
/// Concurrency: [talkbank-parser-tests-mor-recovery-from-source-isolation]
#[test]
fn both_backends_preserve_malformed_mor_source_and_wire_invalidity() {
    let primary = TreeSitterParser::new().unwrap();
    let native = Re2cParser::new();
    let mut cases = 0;
    // The two empty-POS E702 examples whose malformed item opens a line: the first
    // item of %mor, and the first item of its continuation.
    for example in [
        "rules/E702/first-item-without-pos.cha",
        "rules/E702/item-without-pos-on-a-continuation.cha",
    ] {
        let authored = repo_paths::spec_example(example);
        for ending in ["\n", "\r\n", "\r"] {
            let source = talkbank_parser_tests::line_ending::re_ended(&authored, ending);
            for offset in [0, 200] {
                for file in [
                    parse(&primary, &source, offset),
                    parse(&native, &source, offset),
                ] {
                    let utterance = file.utterances().next().unwrap();
                    assert!(utterance.mor_tier().is_none());
                    let entry = &utterance.dependent_tiers[0];
                    assert_eq!(entry.kind(), "mor");
                    let DependentTier::UnparsedMor(raw) = &entry.tier else {
                        panic!("explicit recovery required");
                    };
                    let span = raw.location().span().unwrap();
                    assert_eq!(
                        raw.source(),
                        &source[span.start() - offset..span.end() - offset]
                    );
                    assert!(raw.source().starts_with("%mor:"));
                    assert!(raw.source().contains('|'));
                    assert!(!utterance.parse_health().can_align_main_to_mor());
                    let rendered = raw.to_chat_string();
                    assert_eq!(format!("{rendered}{ending}"), raw.source());
                    let encoded = serde_json::to_string(&file).unwrap();
                    // The recovered %mor keeps the model from every writer,
                    // and its JSON from import, naming the tier.
                    let refusal = talkbank_model::validation::ValidChatFile::from_json(
                        &encoded,
                        talkbank_model::model::TranscriptName::Anonymous,
                    )
                    .expect_err("recovered %mor is not error-free");
                    assert!(refusal.to_string().contains("(%mor) did not parse"));
                    cases += 1;
                }
            }
        }
    }
    assert_eq!(cases, 24);
}

fn parse(parser: &impl ChatParser, source: &str, offset: usize) -> talkbank_model::LenientChatFile {
    let errors = ErrorCollector::new();
    let file = parser
        .parse_chat_file(source, offset, &errors)
        .into_option()
        .expect("recovered file");
    assert!(
        completed(errors)
            .diagnostics()
            .iter()
            .any(|error| error.is_error())
    );
    file
}

/// Guards: A parse holding recovered morphology reports UnparsableContent without a fabricated
///   missing-MOR cascade, is refused an editable model naming the recovered `%mor` tier, and its
///   repair (a text edit of only the recovered slot and a fresh parse) keeps the tier before GRA.
/// Kind: journey
/// Not a type: UnparsedMor and UnparsedGra retain raw source plus explicit recovery identity and
///   block ErrorFreeChatFile admission. A parse's model is read-only, so repair is a source edit
///   and a fresh parse. The actual empty-POS E702 source with the E604 `%gra` line added must
///   retain UnparsableContent without a fabricated missing-MOR cascade, and replacing only its
///   `%mor` line with the control's must keep MOR before GRA in both existing adapters.
/// State: [talkbank-parser-tests-mor-recovery-from-source-state]
/// Concurrency: [talkbank-parser-tests-mor-recovery-from-source-isolation]
#[test]
fn recovered_slot_is_replaced_in_place_without_missing_mor_cascade() {
    fn tier_line(source: &str, label: &str) -> String {
        source
            .lines()
            .find(|line| line.starts_with(label))
            .unwrap_or_else(|| panic!("the example's {label} line"))
            .to_owned()
    }

    fn check(parser: &impl ChatParser, with_gra: &str, repaired: &str) {
        let reviewed = parse(parser, with_gra, 0)
            .review_with_policy(RuleSelection::new(), TranscriptName::Anonymous)
            .expect("completed model review");
        assert!(
            reviewed
                .diagnostics()
                .iter()
                .any(|error| error.code == ErrorCode::UnparsableContent)
        );
        assert!(
            !reviewed
                .diagnostics()
                .iter()
                .any(|error| error.code == ErrorCode::GraWithoutMor)
        );
        let refused = reviewed
            .into_uncomputed()
            .0
            .into_editable()
            .expect_err("a recovered %mor tier has no editable model");
        assert_eq!(refused.recovered().label(), "%mor");

        let errors = ErrorCollector::new();
        let file = parser
            .parse_chat_file(repaired, 0, &errors)
            .into_option()
            .expect("repaired file");
        let utterance = file.utterances().next().unwrap();
        assert_eq!(utterance.dependent_tiers.len(), 2);
        assert!(matches!(
            utterance.dependent_tiers[0].tier,
            DependentTier::Mor(_)
        ));
        assert!(matches!(
            utterance.dependent_tiers[1].tier,
            DependentTier::Gra(_)
        ));
    }

    let original = &repo_paths::spec_example("rules/E702/first-item-without-pos.cha");
    let good = &repo_paths::spec_example("rules/E702/pos-on-every-item-control.cha");
    let gra_source = repo_paths::spec_example("rules/E604/gra-without-mor.cha");
    let recovered_mor = tier_line(original, "%mor:");
    let with_gra = original.replacen(
        &recovered_mor,
        &format!("{recovered_mor}\n{}", tier_line(&gra_source, "%gra:")),
        1,
    );
    let repaired = with_gra.replacen(&recovered_mor, &tier_line(good, "%mor:"), 1);
    check(&TreeSitterParser::new().unwrap(), &with_gra, &repaired);
    check(&Re2cParser::new(), &with_gra, &repaired);
}

/// Guards: A file-level MOR failure retains exact raw bytes without error-free admission.
/// Kind: contract
/// Not a type: UnparsedMor and UnparsedGra retain raw source plus explicit recovery identity and
///   block ErrorFreeChatFile admission. ModelReview carries completed findings through a consuming
///   transition back to editable raw data before repair, eliminating a full-model
///   clone/revalidation copy. Model JSON import refuses recovered syntax outright. The authored E601 source across three endings two offsets and both existing adapters
///   must retain its raw MOR span/canonical writer output and reject checked import before
///   sanitization.
/// State: [talkbank-parser-tests-mor-recovery-from-source-state]
/// Concurrency: [talkbank-parser-tests-mor-recovery-from-source-isolation]
#[test]
fn file_level_mor_recovery_retains_source_and_refuses_sanitization() {
    let primary = TreeSitterParser::new().unwrap();
    let native = Re2cParser::new();
    let original = include_str!("../../../../spec/rules/E601/malformed-mor.cha");
    for ending in ["\n", "\r\n", "\r"] {
        let source = original.replace('\n', ending);
        for offset in [0, 200] {
            for file in [
                parse(&primary, &source, offset),
                parse(&native, &source, offset),
            ] {
                let utterance = file.utterances().next().unwrap();
                assert!(utterance.mor_tier().is_none());
                let DependentTier::UnparsedMor(raw) = &utterance.dependent_tiers[0].tier else {
                    panic!("file-level rejection must retain MOR identity");
                };
                assert_eq!(raw.to_chat_string(), "%mor:\t|||");
                let span = raw.location().span().unwrap();
                assert_eq!(
                    raw.source(),
                    &source[span.start() - offset..span.end() - offset]
                );
                assert!(!utterance.parse_health().can_align_main_to_mor());
                {
                    let mut model = file;
                    let diagnostics = ErrorCollector::new();
                    model.report(
                        talkbank_model::validation::ReportCoverage::new(
                            talkbank_model::RuleSelection::new(),
                            talkbank_model::validation::AlignmentValidation::Structure,
                        ),
                        &diagnostics,
                        TranscriptName::Anonymous,
                    );
                    assert!(
                        completed(diagnostics)
                            .into_diagnostics()
                            .iter()
                            .any(|error| error.code == ErrorCode::UnparsableContent)
                    );
                    // All document content survives; source line endings render
                    // canonically as LF.
                    assert_eq!(model.unvalidated_text().into_unvalidated_string(), original);
                    // No writer receives the recovered model, and its JSON is
                    // refused on import, naming the tier.
                    let refusal = talkbank_model::validation::ValidChatFile::from_json(
                        &serde_json::to_string(&model).unwrap(),
                        talkbank_model::model::TranscriptName::Anonymous,
                    )
                    .expect_err("recovered %mor is not error-free");
                    assert!(refusal.to_string().contains("(%mor) did not parse"));
                }
            }
        }
    }
}

/// Guards: Recovered morphology/grammar continuations preserve their complete raw tier extent.
/// Kind: contract
/// Not a type: UnparsedMor and UnparsedGra retain raw source plus explicit recovery identity and
///   block ErrorFreeChatFile admission. ModelReview carries completed findings through a consuming
///   transition back to editable raw data before repair, eliminating a full-model
///   clone/revalidation copy. Model JSON import refuses recovered syntax outright. Both recovered tier kinds with single/continued forms across endings offsets and
///   adapters must retain exact source slices canonical raw content and explicit checked-import
///   refusal.
/// State: [talkbank-parser-tests-mor-recovery-from-source-state]
/// Concurrency: [talkbank-parser-tests-mor-recovery-from-source-isolation]
#[test]
fn file_level_recovery_preserves_mor_and_gra_continuations() {
    #[derive(Clone, Copy)]
    enum RejectedKind {
        Mor,
        Gra,
    }
    let primary = TreeSitterParser::new().unwrap();
    let native = Re2cParser::new();
    let original = include_str!("../../../../spec/rules/E601/malformed-mor.cha");
    for kind in [RejectedKind::Mor, RejectedKind::Gra] {
        let tier = match kind {
            RejectedKind::Mor => "%mor:\t|||",
            RejectedKind::Gra => "%gra:\t|||",
        };
        for body in [tier.to_owned(), format!("{tier}\n\t|||")] {
            for ending in ["\n", "\r\n", "\r"] {
                let source = original.replace("%mor:\t|||", &body).replace('\n', ending);
                let expected = body.replace('\n', ending);
                for offset in [0, 200] {
                    for file in [
                        parse(&primary, &source, offset),
                        parse(&native, &source, offset),
                    ] {
                        let utterance = file.utterances().next().unwrap();
                        assert!(utterance.mor_tier().is_none());
                        assert!(utterance.gra_tier().is_none());
                        assert_eq!(utterance.dependent_tiers.len(), 1);
                        let raw = match (kind, &utterance.dependent_tiers[0].tier) {
                            (RejectedKind::Mor, DependentTier::UnparsedMor(raw)) => raw.raw(),
                            (RejectedKind::Gra, DependentTier::UnparsedGra(raw)) => raw.raw(),
                            _ => panic!("wrong recovery identity"),
                        };
                        assert_eq!(raw.source().trim_end_matches(['\r', '\n']), expected);
                        let span = raw.location().span().unwrap();
                        assert_eq!(
                            raw.source(),
                            &source[span.start() - offset..span.end() - offset]
                        );
                        {
                            let mut model = file;
                            let diagnostics = ErrorCollector::new();
                            model.report(
                                talkbank_model::validation::ReportCoverage::new(
                                    talkbank_model::RuleSelection::new(),
                                    talkbank_model::validation::AlignmentValidation::Structure,
                                ),
                                &diagnostics,
                                TranscriptName::Anonymous,
                            );
                            assert!(
                                completed(diagnostics)
                                    .into_diagnostics()
                                    .iter()
                                    .any(|error| error.code == ErrorCode::UnparsableContent)
                            );
                            assert!(
                                model
                                    .unvalidated_text()
                                    .into_unvalidated_string()
                                    .contains(&expected)
                            );
                            // No writer receives the recovered model, and its
                            // JSON is refused on import, naming the tier.
                            let label = match kind {
                                RejectedKind::Mor => "(%mor) did not parse",
                                RejectedKind::Gra => "(%gra) did not parse",
                            };
                            let refusal = talkbank_model::validation::ValidChatFile::from_json(
                                &serde_json::to_string(&model).unwrap(),
                                talkbank_model::model::TranscriptName::Anonymous,
                            )
                            .expect_err("recovery is not error-free");
                            assert!(refusal.to_string().contains(label), "{refusal}");
                        }
                    }
                }
            }
        }
    }
}
