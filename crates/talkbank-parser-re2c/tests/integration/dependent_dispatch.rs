//! Canonical Phon names dispatch to their structured tier families.

use crate::fixture_utils::NativeSource;
use talkbank_model::{ChatParser, DependentTier, SemanticEq};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_re2c::Re2cParser;

/// Guards: Canonical Phon companion labels retain their structured families
/// Kind: contract
/// Not a type: `NativeSource` admits the actual source range. Its consuming fixed parser operations
///   alone can construct `CompletedNative`. Private state payloads retain the exact source, outcome
///   and intrinsically completed findings. Clean and reported-refusal transitions expose distinct
///   capabilities.  The four authored modsyl phosyl phoaln and phoint carriers must construct their
///   independently specified model variants and agree semantically across native adapters.
/// State: [spec-examples-reference]
/// Concurrency: [spec-examples-once]
#[test]
fn longer_phon_labels_do_not_dispatch_as_pho_or_mod() {
    use talkbank_model::generated::phon_tier_labels::PhonTierKind;
    let tree_sitter = TreeSitterParser::new().unwrap();
    let native = Re2cParser::new();
    for (kind, title) in [
        (
            PhonTierKind::Modsyl,
            "rules/E771/canonical-model-syllables-require-their-source.cha",
        ),
        (
            PhonTierKind::Phosyl,
            "rules/E771/canonical-actual-syllables-require-their-source.cha",
        ),
        (
            PhonTierKind::Phoaln,
            "rules/E771/canonical-alignment-requires-its-sources.cha",
        ),
        (
            PhonTierKind::Phoint,
            "rules/E771/canonical-intervals-require-their-source.cha",
        ),
    ] {
        let text = talkbank_parser_tests::repo_paths::spec_example(title);
        let source = text.as_str();
        let expected = NativeSource::local_primary_file(source, &tree_sitter)
            .unwrap()
            .clean()
            .unwrap();
        let actual = NativeSource::new(source, 0)
            .unwrap()
            .file(&native)
            .unwrap()
            .clean()
            .unwrap();
        for file in [expected.model(), actual.model()] {
            let mut tiers = file
                .utterances()
                .flat_map(|utterance| &utterance.dependent_tiers);
            let tier = tiers.next().expect("one authored structured tier");
            assert!(tiers.next().is_none(), "one authored structured tier");
            assert!(matches!(
                (kind, &tier.tier),
                (PhonTierKind::Modsyl, DependentTier::Modsyl(_))
                    | (PhonTierKind::Phosyl, DependentTier::Phosyl(_))
                    | (PhonTierKind::Phoaln, DependentTier::Phoaln(_))
                    | (PhonTierKind::Phoint, DependentTier::Phoint(_))
            ));
        }
        assert!(
            expected.model().semantic_eq(actual.model()),
            "wrong tier dispatch for {}: expected {:?}, got {:?}",
            kind.prefix(),
            expected.model(),
            actual.model()
        );
    }
}

/// Guards: User defined tier labels retain their exact order
/// Kind: wire
/// Not a type: `NativeSource` admits the actual source range. Its consuming fixed parser operations
///   alone can construct `CompletedNative`. Private state payloads retain the exact source, outcome
///   and intrinsically completed findings. Clean and reported-refusal transitions expose distinct
///   capabilities.  The actual user-tier reference must retain all thirteen labels including xpho
///   and xmod as opaque `UserDefined` payloads through both grammars.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn observed_user_labels_survive_both_backends() {
    fn check(parser: &impl ChatParser) {
        let source = include_str!("../../../../corpus/reference/tiers/user-defined.cha");
        let observed = NativeSource::new(source, 0)
            .unwrap()
            .file(parser)
            .unwrap()
            .clean()
            .unwrap();
        let file = observed.model();
        let labels = file
            .utterances()
            .flat_map(|utterance| &utterance.dependent_tiers)
            .map(|entry| {
                let DependentTier::UserDefined(tier) = &entry.tier else {
                    panic!("expected user-defined tier: {:?}", entry.tier);
                };
                tier.label.as_str()
            });
        assert!(labels.eq([
            "xtra",
            "xcod",
            "xpho",
            "xmod",
            "xp",
            "xcod",
            "xs1",
            "xs2",
            "xdb",
            "xabcdef",
            "xabcdefg",
            "xabcdefgh",
            "xcommunicativefunction",
        ]));
    }
    check(&TreeSitterParser::new().unwrap());
    check(&Re2cParser::new());
}
