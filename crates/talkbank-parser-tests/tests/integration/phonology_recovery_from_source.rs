//! Rejected phonology/sign tiers retain their source slot and invalidity.

use talkbank_model::{
    ChatParser, DependentTier, ErrorCode, ErrorCollector, ParseHealthTier, UnparsedTier, WriteChat,
};
use talkbank_parser_tests::repo_paths::workspace_root;

#[derive(Clone, Copy, Debug)]
enum Family {
    Pho,
    Mod,
    Sin,
}

impl Family {
    fn kind(self) -> &'static str {
        match self {
            Self::Pho => "pho",
            Self::Mod => "mod",
            Self::Sin => "sin",
        }
    }

    fn raw(self, tier: &DependentTier) -> &UnparsedTier {
        match (self, tier) {
            (Self::Pho, DependentTier::UnparsedPho(raw)) => raw.raw(),
            (Self::Mod, DependentTier::UnparsedMod(raw)) => raw.raw(),
            (Self::Sin, DependentTier::UnparsedSin(raw)) => raw.raw(),
            _ => panic!("expected {self:?} recovery, got {tier:?}"),
        }
    }

    fn health(self) -> ParseHealthTier {
        match self {
            Self::Pho => ParseHealthTier::Pho,
            Self::Mod => ParseHealthTier::Mod,
            Self::Sin => ParseHealthTier::Sin,
        }
    }

    fn cannot_align(self, utterance: &talkbank_model::Utterance) -> bool {
        match self {
            Self::Pho => !utterance.parse_health().can_align_main_to_pho(),
            Self::Mod => !utterance.parse_health().can_align_main_to_mod(),
            Self::Sin => !utterance.parse_health().can_align_main_to_sin(),
        }
    }
}

enum Replacement {
    Pho(talkbank_model::PhoTier),
    Mod(talkbank_model::PhoTier),
    Sin(talkbank_model::SinTier),
}
impl Replacement {
    fn observe(parser: &impl ChatParser, source: &str, family: Family, origin: usize) -> Self {
        let errors = ErrorCollector::new();
        let outcome = parser.parse_chat_file(source, origin, &errors);
        let control =
            talkbank_model::ErrorFreeChatFile::admit(talkbank_model::ParseProduct::Built {
                file: outcome.into_option().expect("control model"),
                diagnostics: errors.into_vec(),
            })
            .expect("clean, recovery-free control");
        let tier = control
            .utterances()
            .flat_map(|turn| turn.dependent_tiers.iter())
            .find(|entry| entry.kind() == family.kind())
            .expect("actual control tier")
            .tier
            .clone();
        match (tier, family) {
            (DependentTier::Pho(tier), Family::Pho) => Self::Pho(tier),
            (DependentTier::Mod(tier), Family::Mod) => Self::Mod(tier),
            (DependentTier::Sin(tier), Family::Sin) => Self::Sin(tier),
            _ => panic!("control must supply the requested actual parsed tier"),
        }
    }
    fn family(&self) -> Family {
        match self {
            Self::Pho(_) => Family::Pho,
            Self::Mod(_) => Family::Mod,
            Self::Sin(_) => Family::Sin,
        }
    }
    fn tier(&self) -> DependentTier {
        match self {
            Self::Pho(tier) => DependentTier::Pho(tier.clone()),
            Self::Mod(tier) => DependentTier::Mod(tier.clone()),
            Self::Sin(tier) => DependentTier::Sin(tier.clone()),
        }
    }
    fn matches(&self, actual: &DependentTier) -> bool {
        match (self, actual) {
            (Self::Pho(expected), DependentTier::Pho(actual)) => expected == actual,
            (Self::Mod(expected), DependentTier::Mod(actual)) => expected == actual,
            (Self::Sin(expected), DependentTier::Sin(actual)) => expected == actual,
            _ => false,
        }
    }
}
fn check(
    parser: &impl ChatParser,
    source: &str,
    replacement: &Replacement,
    offset: usize,
    ending: &str,
) {
    let family = replacement.family();
    let captured = crate::source_capture::NativeCapture::observe(parser, source, offset).replay();
    let file = captured.native();
    let diagnostics = captured.diagnostics();
    assert!(diagnostics.iter().any(|error| error.is_error()));
    assert!(
        !diagnostics
            .iter()
            .any(|error| error.code == ErrorCode::UnsupportedDependentTier)
    );
    let utterance = file
        .utterances()
        .find(|u| {
            u.dependent_tiers
                .iter()
                .any(|entry| entry.kind() == family.kind())
        })
        .expect("preserved source slot");
    let entry = utterance
        .dependent_tiers
        .iter()
        .find(|entry| entry.kind() == family.kind())
        .unwrap();
    let raw = family.raw(&entry.tier);
    let span = raw.location().span().expect("located source");
    assert_eq!(captured.native_text(span), Some(raw.source()));
    assert_eq!(format!("{}{ending}", raw.to_chat_string()), raw.source());
    assert!(family.cannot_align(utterance));
    assert!(utterance.parse_health().is_tier_tainted(family.health()));

    let mut tiers = utterance.dependent_tiers.clone();
    let count = tiers.len();
    talkbank_transform::dependent_tiers::replace_or_add_tier(&mut tiers, replacement.tier());
    assert_eq!(tiers.len(), count);
    assert!(
        replacement.matches(
            &tiers
                .iter()
                .find(|entry| entry.kind() == family.kind())
                .unwrap()
                .tier
        )
    );
    // The recovered tier keeps the model from every writer, and its JSON
    // from import, naming the tier.
    let Err(refusal) = captured.imported() else {
        panic!("a recovered phonology tier is not error-free");
    };
    assert!(
        refusal
            .to_string()
            .contains(&format!("(%{}) did not parse", family.kind()))
    );
    let findings = talkbank_model::ErrorCollector::new();
    file.clone().report(
        talkbank_model::validation::ReportCoverage::new(
            talkbank_model::RuleSelection::new(),
            talkbank_model::validation::AlignmentValidation::Structure,
        ),
        &findings,
        talkbank_model::TranscriptName::Anonymous,
    );
    assert!(
        findings
            .into_vec()
            .iter()
            .any(|error| error.code == ErrorCode::UnparsableContent)
    );
}

/// Guards: Rejected phone model and sign tiers retain source slot taint and invalidity across
///   native and wire boundaries
/// Kind: wire
/// Not a type: NativeCapture binds the exact input and origin to its immutable actual native model
///   and completed diagnostics. Replay encodes that model once and keeps the one import outcome,
///   ValidChatFile::from_json's acceptance or refusal, beside the native peer. A private Replacement enum
///   carries the actual parsed Pho Mod or Sin payload, so the requested family is derived from that
///   owner and cannot disagree with a separately supplied tag. Each accepted control is admitted
///   once and reused for its two damaged variants.  Seventy-two actual damaged cases span three
///   families both backends three line endings two origins and empty/unclosed groups. Actual parsed
///   replacement controls retain their matching kind. Raw location spelling JSON recovery
///   construction refusal and real slot replacement remain semantic and wire outcomes. Thirty-six
///   repeated control parses and selected-tier clones are removed.
/// State: [recovery-json-inputs]
/// Concurrency: [recovery-json-isolation]
#[test]
fn both_backends_preserve_rejected_phonology_and_sign_source_through_json() {
    let primary = talkbank_parser::TreeSitterParser::new().unwrap();
    let native = talkbank_parser_re2c::Re2cParser::new();
    let mut cases = 0;
    for (family, fixture, prefix, group, empty, unclosed) in [
        (
            Family::Pho,
            "tiers/pho-groupings.cha",
            "%pho:",
            "‹a b›",
            "‹›",
            "‹a b",
        ),
        (
            Family::Mod,
            "tiers/pho-groupings.cha",
            "%pho:",
            "‹a b›",
            "‹›",
            "‹a b",
        ),
        (
            Family::Sin,
            "annotation/groups-sign.cha",
            "%sin:",
            "〔c d〕",
            "〔〕",
            "〔c d",
        ),
    ] {
        let source =
            std::fs::read_to_string(workspace_root().join("corpus/reference").join(fixture))
                .unwrap();
        assert_eq!(source.matches(group).count(), 1);
        let control = source.replacen(prefix, &format!("%{}:", family.kind()), 1);
        for ending in ["\n", "\r\n", "\r"] {
            let control = control.replace('\n', ending);
            for offset in [0, 200] {
                let tree_control = Replacement::observe(&primary, &control, family, offset);
                let native_control = Replacement::observe(&native, &control, family, offset);
                for damaged in [empty, unclosed] {
                    let source = control.replacen(group, damaged, 1);
                    check(&primary, &source, &tree_control, offset, ending);
                    check(&native, &source, &native_control, offset, ending);
                    cases += 2;
                }
            }
        }
    }
    assert_eq!(cases, 72);
}
