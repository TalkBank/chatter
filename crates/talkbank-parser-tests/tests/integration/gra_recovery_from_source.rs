//! Rejected file GRA retains source rather than exposing a fabricated graph.

use super::completed;
use talkbank_model::ReadChatFile as _;

use talkbank_model::{ChatParser, DependentTier, ErrorCode, ErrorCollector, WriteChat};
use talkbank_parser_tests::test_error::ParseProductTestExt;

/// Guards: Malformed GRA remains source-owned recovery through fragment APIs slot replacement JSON
///   and construction refusal
/// Kind: wire
/// Not a type: NativeCapture binds the exact input and origin to its immutable actual native model
///   and completed diagnostics. Replay encodes that model once and keeps the one import outcome,
///   ValidChatFile::from_json's acceptance or refusal, beside the native peer.  Sixty native cases across
///   real backends line endings and origins must retain exact raw GRA text and blocked health. Each
///   producer field also drives both independent public fragment boundaries. The JSON must be
///   refused on import, naming the tier, and native validation must keep the conditional
///   missing-MOR diagnostic. Tier replacement must preserve original neighboring entries.
/// State: [recovery-json-inputs]
/// Concurrency: [recovery-json-isolation]
#[test]
fn both_backends_preserve_rejected_gra_source_and_wire_invalidity() {
    let primary = talkbank_parser::TreeSitterParser::new().unwrap();
    let native = talkbank_parser_re2c::Re2cParser::new();
    let control = primary
        .parse_chat_file(include_str!(
            "../../../../spec/rules/E604/gra-without-mor.cha"
        ))
        .expect_built();
    let replacement = control
        .utterances()
        .next()
        .unwrap()
        .gra_tier()
        .unwrap()
        .clone();
    let mut cases = 0;
    // Every example of the three %gra-format rule pages.
    for code in [
        talkbank_model::ErrorCode::MalformedGrammarRelation,
        talkbank_model::ErrorCode::InvalidGrammarIndex,
        talkbank_model::ErrorCode::UnexpectedGrammarNode,
    ] {
        let page = talkbank_parser_tests::example_claims::ExampleDirectory::rule(code)
            .expect("a %gra rule page");
        for row in page.examples() {
            let example = row.read().expect("example");
            for ending in ["\n", "\r\n", "\r"] {
                let source = example.replace('\n', ending);
                for offset in [0, 200] {
                    for captured in [
                        parse(&primary, &source, offset),
                        parse(&native, &source, offset),
                    ] {
                        let file = captured.native();
                        let utterance = file.utterances().next().unwrap();
                        assert!(utterance.gra_tier().is_none());
                        assert!(!utterance.parse_health().can_align_mor_to_gra());
                        let entry = utterance
                            .dependent_tiers
                            .iter()
                            .find(|entry| entry.kind() == "gra")
                            .expect("original GRA slot");
                        let DependentTier::UnparsedGra(raw) = &entry.tier else {
                            panic!("recovery must retain raw source: {entry:?}");
                        };
                        let span = raw.location().span().unwrap();
                        assert_eq!(captured.native_text(span), Some(raw.source()));
                        let body = raw
                            .source()
                            .strip_prefix("%gra:\t")
                            .expect("authored GRA fixture prefix");
                        let body_start = span.start() + "%gra:\t".len();
                        reject_fragment(&primary, body, body_start);
                        reject_fragment(&native, body, body_start);
                        assert_eq!(format!("{}{ending}", raw.to_chat_string()), raw.source());
                        assert!(
                            file.unvalidated_text()
                                .into_unvalidated_string()
                                .contains(&raw.to_chat_string())
                        );
                        let mut replaced = utterance.dependent_tiers.clone();
                        let position = replaced
                            .iter()
                            .position(|entry| entry.kind() == "gra")
                            .unwrap();
                        talkbank_transform::dependent_tiers::replace_or_add_tier(
                            &mut replaced,
                            DependentTier::Gra(replacement.clone()),
                        );
                        assert_eq!(replaced.len(), utterance.dependent_tiers.len());
                        assert!(matches!(replaced[position].tier, DependentTier::Gra(_)));
                        for (index, unchanged) in utterance.dependent_tiers.iter().enumerate() {
                            if index != position {
                                assert_eq!(&replaced[index], unchanged);
                            }
                        }
                        let findings = ErrorCollector::new();
                        file.clone().report(
                            talkbank_model::validation::ReportCoverage::new(
                                talkbank_model::RuleSelection::new(),
                                talkbank_model::validation::AlignmentValidation::Structure,
                            ),
                            &findings,
                            talkbank_model::TranscriptName::Anonymous,
                        );
                        let findings = completed(findings).into_diagnostics();
                        assert!(
                            findings
                                .iter()
                                .any(|error| error.code == ErrorCode::UnparsableContent)
                        );
                        assert_eq!(
                            findings
                                .iter()
                                .any(|error| error.code == ErrorCode::GraWithoutMor),
                            captured
                                .native()
                                .utterances()
                                .next()
                                .unwrap()
                                .mor_tier()
                                .is_none()
                        );
                        // The recovered %gra keeps the model from every
                        // writer, and its JSON from import, naming the tier.
                        let Err(refusal) = captured.imported() else {
                            panic!("recovered %gra is not error-free");
                        };
                        assert!(refusal.to_string().contains("(%gra) did not parse"));
                        cases += 1;
                    }
                }
            }
        }
    }
    assert_eq!(cases, 60);
}

fn parse<'source>(
    parser: &impl ChatParser,
    source: &'source str,
    offset: usize,
) -> crate::source_capture::RawReplay<'source> {
    let captured = crate::source_capture::NativeCapture::observe(parser, source, offset);
    assert!(
        captured.diagnostics().iter().any(|error| error.is_error()),
        "rejection requires a diagnostic"
    );
    captured.replay()
}

fn reject_fragment(parser: &impl ChatParser, body: &str, offset: usize) {
    let errors = ErrorCollector::new();
    assert!(matches!(
        parser.parse_gra_tier(body, offset, &errors),
        talkbank_model::ParseOutcome::Rejected
    ));
    let diagnostics = completed(errors).into_diagnostics();
    assert!(
        !diagnostics.is_empty(),
        "fragment rejection must be diagnosed"
    );
    for diagnostic in diagnostics {
        let span = diagnostic.location.span().expect("actual fragment source");
        assert!(
            span.start() >= offset && span.end() <= offset + body.len(),
            "{diagnostic:?}"
        );
    }
}
