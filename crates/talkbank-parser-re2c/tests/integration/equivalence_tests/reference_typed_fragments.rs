//! Typed tier and ID entry points consume original reference-source slices.
//! PHO words and participant entries have no individual shared-model locations;
//! this population makes no source-witness claim for those two APIs.
use std::borrow::Borrow;
use std::sync::{Arc, OnceLock};

use std::collections::BTreeMap;

use super::{ComparisonBatch, both_parsers, compare_parses};
use crate::fixture_utils::LineEnding;
use talkbank_model::model::{DependentTier, Header, Line};
use talkbank_model::{ChatParser, FragmentSemanticContext, Span};
use talkbank_parser_tests::{chat_corpus::ChatCorpus, test_error::strict_parse};

mod source_witnesses {
    use super::*;
    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub(super) enum Api {
        Id,
        Pho,
        Sin,
        Act,
        Cod,
        Com,
        Exp,
        Add,
        Gpx,
        Int,
        Spa,
        Sit,
        Wor,
    }

    impl Api {
        pub(super) const ALL: [Self; 13] = [
            Self::Id,
            Self::Pho,
            Self::Sin,
            Self::Act,
            Self::Cod,
            Self::Com,
            Self::Exp,
            Self::Add,
            Self::Gpx,
            Self::Int,
            Self::Spa,
            Self::Sit,
            Self::Wor,
        ];

        fn tier(tier: &DependentTier) -> Result<Option<Self>, String> {
            Ok(match tier {
                DependentTier::Pho(_) | DependentTier::Mod(_) => Some(Self::Pho),
                DependentTier::Sin(_) => Some(Self::Sin),
                DependentTier::Act(_) => Some(Self::Act),
                DependentTier::Cod(_) => Some(Self::Cod),
                DependentTier::Com(_) => Some(Self::Com),
                DependentTier::Exp(_) => Some(Self::Exp),
                DependentTier::Add(_) => Some(Self::Add),
                DependentTier::Gpx(_) => Some(Self::Gpx),
                DependentTier::Int(_) => Some(Self::Int),
                DependentTier::Spa(_) => Some(Self::Spa),
                DependentTier::Sit(_) => Some(Self::Sit),
                DependentTier::Wor(_) => Some(Self::Wor),
                // Existing source-backed MOR/GRA comparison stays in its own test.
                // Other tiers have no dedicated ChatParser fragment method.
                DependentTier::Mor(_)
                | DependentTier::Gra(_)
                | DependentTier::Alt(_)
                | DependentTier::Coh(_)
                | DependentTier::Def(_)
                | DependentTier::Eng(_)
                | DependentTier::Err(_)
                | DependentTier::Fac(_)
                | DependentTier::Flo(_)
                | DependentTier::Modsyl(_)
                | DependentTier::Phosyl(_)
                | DependentTier::Phoaln(_)
                | DependentTier::Phoint(_)
                | DependentTier::Gls(_)
                | DependentTier::Ort(_)
                | DependentTier::Par(_)
                | DependentTier::Tim(_)
                | DependentTier::UserDefined(_) => None,
                DependentTier::UnparsedMor(_)
                | DependentTier::UnparsedGra(_)
                | DependentTier::UnparsedPho(_)
                | DependentTier::UnparsedMod(_)
                | DependentTier::UnparsedSin(_)
                | DependentTier::UnparsedWor(_)
                | DependentTier::UnparsedModsyl(_)
                | DependentTier::UnparsedPhosyl(_)
                | DependentTier::UnparsedPhoaln(_)
                | DependentTier::UnreadableText(_)
                | DependentTier::UnparsedPhoint(_)
                | DependentTier::Unsupported(_) => {
                    return Err("recovery tier cannot supply a reference witness".into());
                }
            })
        }
    }

    pub(super) struct SourceFragment {
        input: String,
        origin: usize,
    }

    impl SourceFragment {
        pub(super) fn admit(source: &str, span: Span) -> Result<Self, String> {
            let input = source
                .get(span.to_range())
                .ok_or_else(|| format!("source span {span:?} is outside UTF-8 input"))?;
            if input.is_empty() {
                return Err("empty source fragment".to_owned());
            }
            Ok(Self {
                input: input.to_owned(),
                origin: span.start(),
            })
        }
    }

    /// The reference loader copies input from a checked model-owned source range,
    /// retaining its origin and context instead of serializing the parsed value.
    pub(super) struct Witness {
        label: Arc<str>,
        api: Api,
        fragment: SourceFragment,
        context: Arc<FragmentSemanticContext>,
    }

    impl Witness {
        pub(super) const fn api(&self) -> Api {
            self.api
        }
        pub(super) fn label(&self) -> &str {
            &self.label
        }
        pub(super) const fn origin(&self) -> usize {
            self.fragment.origin
        }

        fn from_source(
            label: &Arc<str>,
            api: Api,
            source: &str,
            span: Span,
            context: &Arc<FragmentSemanticContext>,
        ) -> Result<Self, String> {
            let fragment =
                SourceFragment::admit(source, span).map_err(|error| format!("{label}: {error}"))?;
            Ok(Self {
                label: Arc::clone(label),
                api,
                fragment,
                context: Arc::clone(context),
            })
        }

        pub(super) fn compare(
            &self,
            primary: &impl ChatParser,
            native: &impl ChatParser,
            origin: Origin,
        ) -> Result<(), String> {
            let offset = match origin {
                Origin::Standalone => 0,
                Origin::Document => self.fragment.origin,
            };
            macro_rules! pair {
                ($method:ident) => {
                    compare_parses(
                        |sink| primary.$method(&self.fragment.input, offset, &self.context, sink),
                        |sink| native.$method(&self.fragment.input, offset, &self.context, sink),
                    )
                };
            }
            match self.api {
                Api::Id => pair!(parse_id_header_with_context),
                Api::Pho => pair!(parse_pho_tier_with_context),
                Api::Sin => pair!(parse_sin_tier_with_context),
                Api::Act => pair!(parse_act_tier_with_context),
                Api::Cod => pair!(parse_cod_tier_with_context),
                Api::Com => pair!(parse_com_tier_with_context),
                Api::Exp => pair!(parse_exp_tier_with_context),
                Api::Add => pair!(parse_add_tier_with_context),
                Api::Gpx => pair!(parse_gpx_tier_with_context),
                Api::Int => pair!(parse_int_tier_with_context),
                Api::Spa => pair!(parse_spa_tier_with_context),
                Api::Sit => pair!(parse_sit_tier_with_context),
                Api::Wor => pair!(parse_wor_tier_with_context),
            }
        }
    }

    #[derive(Clone, Copy, Debug)]
    pub(super) enum Origin {
        Standalone,
        Document,
    }

    /// All thirteen routes must have witnesses before any comparison is accepted.
    pub(super) struct WitnessDeck<Case = Witness> {
        cases: Vec<Case>,
        counts: BTreeMap<Api, usize>,
    }

    impl<Case: Borrow<Witness>> WitnessDeck<Case> {
        pub(super) fn cases(&self) -> &[Case] {
            &self.cases
        }
        pub(super) const fn counts(&self) -> &BTreeMap<Api, usize> {
            &self.counts
        }

        pub(super) fn admit(cases: Vec<Case>) -> Result<Self, String> {
            let mut counts = BTreeMap::new();
            for case in &cases {
                *counts.entry(case.borrow().api).or_insert(0) += 1;
            }
            for api in Api::ALL {
                if !counts.contains_key(&api) {
                    return Err(format!("missing reference witnesses for {api:?}"));
                }
            }
            Ok(Self { cases, counts })
        }
    }

    impl WitnessDeck {
        pub(super) fn reference(
            parser: &talkbank_parser::TreeSitterParser,
            ending: LineEnding,
        ) -> Result<Arc<Self>, String> {
            static AUTHORED: OnceLock<Result<Arc<WitnessDeck>, String>> = OnceLock::new();
            let load = || {
                let corpus = ChatCorpus::reference().map_err(|error| error.to_string())?;
                Self::load(&corpus, parser, ending).map(Arc::new)
            };
            match ending {
                LineEnding::Authored => AUTHORED.get_or_init(load).clone(),
                LineEnding::CrLf | LineEnding::Cr => load(),
            }
        }

        fn load(
            corpus: &ChatCorpus,
            parser: &talkbank_parser::TreeSitterParser,
            ending: LineEnding,
        ) -> Result<Self, String> {
            let mut cases = Vec::new();
            for fixture in corpus.fixtures() {
                let source = ending.apply(fixture.source());
                let file = strict_parse(parser.parse_chat_file(&source))
                    .map_err(|error| format!("{} {ending:?}: {error}", fixture.path().display()))?;
                let flags = file.option_flags();
                let context = Arc::new(FragmentSemanticContext::from_flags(flags));
                let label: Arc<str> = fixture.path().display().to_string().into();
                for line in file.lines() {
                    match line {
                        Line::Record(record) => {
                            panic!("a test fixture holds a file record: {record:?}")
                        }
                        Line::Unreadable(line) => {
                            panic!(
                                "a test fixture holds an unreadable line: {:?}",
                                line.bytes()
                            )
                        }
                        Line::Header(header) => {
                            let location = header.location();
                            if matches!(header.as_ref(), Header::ID(_)) {
                                let span = location
                                    .span()
                                    .ok_or_else(|| format!("{label}: unlocated ID header"))?;
                                cases.push(Witness::from_source(
                                    &label,
                                    Api::Id,
                                    &source,
                                    span,
                                    &context,
                                )?);
                            }
                        }
                        Line::Utterance(utterance) => {
                            for entry in &utterance.dependent_tiers {
                                let Some(api) = Api::tier(&entry.tier)? else {
                                    continue;
                                };
                                let span = entry
                                    .content_span()
                                    .ok_or_else(|| format!("{label}: unlocated {api:?} body"))?;
                                cases.push(Witness::from_source(
                                    &label, api, &source, span, &context,
                                )?);
                            }
                        }
                    }
                }
            }
            Self::admit(cases)
        }
    }
}

use source_witnesses::{Api, Origin, SourceFragment, Witness, WitnessDeck};

// Test concurrency equivalence-tests-reference-typed-fragments-isolation: the immutable authored
// deck shares one OnceLock admission; transformed populations and rejected geometry candidates
// remain local to the test.

// Test state equivalence-tests-reference-typed-fragments-state: immutable canonical reference
// bytes and native source-owned models, plus literal emoji bytes for the raw range boundary.
// Native observations establish each API-specific witness.

/// Guards: Source ID and typed tier bodies preserve native backend agreement
/// Kind: contract
/// Not a type: Opaque native Witness constructors live inside the producer module. Consumers can
///   borrow existing witnesses and route-complete decks, with no model/source construction bypass.
///   Authored reference admission is shared; transformed decks have phase-scoped Arc ownership.
///   Context and labels share immutable Arc values. Raw `SourceFragment` admission owns UTF-8 range
///   checks and cannot issue an API-specific Witness. Actual witnesses for all thirteen APIs must
///   retain semantic meaning at local and document offsets across authored CRLF and CR source
///   transports.
/// State: [equivalence-tests-reference-typed-fragments-state]
/// Concurrency: [equivalence-tests-reference-typed-fragments-isolation]
#[test]
fn typed_reference_bodies_and_id_headers_agree() -> Result<(), String> {
    let (primary, native) = both_parsers();
    let mut batch = ComparisonBatch::default();
    for ending in LineEnding::ALL {
        let deck = WitnessDeck::reference(&primary, ending)?;
        eprintln!(
            "native witness storage: {} bytes",
            std::mem::size_of::<Witness>()
        );
        eprintln!("{ending:?} typed reference witnesses: {:?}", deck.counts());
        for case in deck.cases() {
            for origin in [Origin::Standalone, Origin::Document] {
                batch.record(
                    format!(
                        "{} {:?} {} {ending:?} {origin:?}",
                        case.label(),
                        case.api(),
                        case.origin()
                    ),
                    case.compare(&primary, &native, origin),
                );
            }
        }
    }
    batch.finish()
}

/// Guards: Typed route admission rejects incomplete populations and invalid raw ranges
/// Kind: boundary
/// Not a type: Opaque native Witness constructors live inside the producer module. Consumers can
///   borrow existing witnesses and route-complete decks, with no model/source construction bypass.
///   Authored reference admission is shared; transformed decks have phase-scoped Arc ownership.
///   Context and labels share immutable Arc values. Raw `SourceFragment` admission owns UTF-8 range
///   checks and cannot issue an API-specific Witness. Each absent route is tested by borrowing real
///   witnesses, while empty out-of-source and split-UTF-8 emoji ranges exercise raw `SourceFragment`
///   admission independently.
/// State: [equivalence-tests-reference-typed-fragments-state]
/// Concurrency: [equivalence-tests-reference-typed-fragments-isolation]
#[test]
fn typed_reference_deck_refuses_missing_routes_and_invalid_source() -> Result<(), String> {
    assert!(WitnessDeck::<Witness>::admit(Vec::new()).is_err());
    let (primary, _) = both_parsers();
    let deck = WitnessDeck::reference(&primary, LineEnding::Authored)?;
    for absent in Api::ALL {
        let cases: Vec<_> = deck
            .cases()
            .iter()
            .filter(|case| case.api() != absent)
            .collect();
        assert!(WitnessDeck::admit(cases).is_err(), "missing {absent:?}");
    }
    for span in [Span::new(0, 0), Span::new(0, 9), Span::new(1, 2)] {
        assert!(SourceFragment::admit("😀", span).is_err());
    }
    Ok(())
}
