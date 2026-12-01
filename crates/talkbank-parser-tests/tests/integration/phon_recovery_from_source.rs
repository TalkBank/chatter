//! Malformed Phon tiers retain source and identity without parsed alignment data.

use super::completed;
use talkbank_model::ReadChatFile as _;

use talkbank_model::generated::phon_tier_labels::PhonTierKind;
use talkbank_model::{ChatParser, DependentTier, ErrorCode, ErrorCollector, WriteChat};
use talkbank_parser_tests::repo_paths;

/// Guards: Refused Phon companions retain source identity across transports
/// Kind: wire
/// Not a type: RefusedPhonTier keeps typed relation identity and exact rejected raw source, and
///   ValidChatFile::from_json is the one import door, keeping the decoded model in its
///   refusal. Two E601 companion examples across three line endings and two offsets on both
///   backends must retain exact raw bytes and shifted geometry, withdraw decoded locations and
///   have the import refused with the numbered Phon rule.
/// State: Immutable authored E601 source deck. Each native observation, encoded JSON and refused
///   import are local.
/// Concurrency: No writes, mutable source sharing or external adapter state.
#[test]
fn both_backends_preserve_unparsed_phon_tiers_across_wire_and_origins() {
    let primary = talkbank_parser::TreeSitterParser::new().unwrap();
    let native = talkbank_parser_re2c::Re2cParser::new();
    let mut cases = 0;
    // E601's unparsed %phoaln and %phoint examples.
    for example in [
        "rules/E601/malformed-phoaln.cha",
        "rules/E601/malformed-phoint.cha",
    ] {
        let example = repo_paths::spec_example(example);
        for ending in ["\n", "\r\n", "\r"] {
            let source = example.replace('\n', ending);
            for offset in [0, 200] {
                for file in [
                    parse(&primary, &source, offset),
                    parse(&native, &source, offset),
                ] {
                    let utterance = file.utterances().next().unwrap();
                    let entry = utterance.dependent_tiers.last().unwrap();
                    let raw = if let DependentTier::UnparsedPhoaln(raw) = &entry.tier {
                        assert_eq!(entry.kind(), "phoaln");
                        assert!(utterance.phoaln_tier().is_none());
                        assert!(
                            !utterance
                                .parse_health()
                                .can_bind_phon_companion(PhonTierKind::Phoaln)
                        );
                        raw.raw()
                    } else if let DependentTier::UnparsedPhoint(raw) = &entry.tier {
                        assert_eq!(entry.kind(), "phoint");
                        assert!(utterance.phoint_tier().is_none());
                        assert!(
                            !utterance
                                .parse_health()
                                .can_bind_phon_companion(PhonTierKind::Phoint)
                        );
                        raw.raw()
                    } else {
                        panic!("expected explicit raw recovery: {:?}", entry.tier)
                    };
                    let span = raw.location().span().unwrap();
                    assert_eq!(
                        raw.source(),
                        &source[span.start() - offset..span.end() - offset]
                    );
                    assert_eq!(format!("{}{ending}", raw.to_chat_string()), raw.source());
                    let prefix = format!("%{}:", entry.kind());
                    assert!(raw.source().starts_with(&prefix));
                    let encoded = serde_json::to_string(&file).unwrap();
                    // A refused companion's line parsed as CHAT; its Phon
                    // refusal is a validation finding, not parse recovery.
                    // So its JSON decodes, keeping the refused line without
                    // its location, and validation refuses the import,
                    // naming the rule.
                    let failure = talkbank_parser_tests::test_error::rejected_json_import(
                        &encoded,
                        talkbank_model::TranscriptName::Anonymous,
                    );
                    let decoded = failure.document();
                    let decoded_entry = &decoded
                        .utterances()
                        .next()
                        .unwrap()
                        .dependent_tiers
                        .last()
                        .unwrap()
                        .tier;
                    let decoded_raw = if let DependentTier::UnparsedPhoaln(raw) = decoded_entry {
                        raw.raw()
                    } else if let DependentTier::UnparsedPhoint(raw) = decoded_entry {
                        raw.raw()
                    } else {
                        panic!("wire lost recovery: {decoded_entry:?}")
                    };
                    assert_eq!(decoded_raw.source(), raw.source());
                    assert!(decoded_raw.location().span().is_none());
                    assert!(
                        decoded
                            .unvalidated_text()
                            .into_unvalidated_string()
                            .lines()
                            .any(|line| line == raw.to_chat_string())
                    );
                    assert!(
                        failure
                            .diagnostics()
                            .iter()
                            // Readback re-derives the typed refusal from the
                            // retained line; validation still names the rule.
                            .any(|error| error.code == ErrorCode::InvalidDependentTier
                                && error.message.contains("Phon rule "))
                    );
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
        .expect("recovery model");
    let diagnostics = completed(errors).into_diagnostics();
    // The parser does not report a Phon grammar rule: validation owns it, in
    // the specification's order. Any parser diagnostic here is CHAT-level.
    assert!(
        !diagnostics
            .iter()
            .any(|error| error.code == ErrorCode::InvalidDependentTier)
    );
    assert!(
        !diagnostics
            .iter()
            .any(|error| error.code == ErrorCode::UnsupportedDependentTier)
    );
    file
}
