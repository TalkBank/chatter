//! Leaf fragment witnesses come from typed nodes bound to the original source.
//! CST classification selects inputs; neither backend is a semantic oracle.
use std::borrow::Borrow;
use std::sync::{Arc, OnceLock};

use std::collections::BTreeMap;

use super::{ComparisonBatch, both_parsers, compare_parses};
use crate::fixture_utils::LineEnding;
use talkbank_model::{ChatParser, FragmentSemanticContext};
use talkbank_parser::generated_views::{
    AsRawNode, GraRelationNode, MorWordNode, ParticipantNode, PhoWordsNode, SourceSlice,
};
use talkbank_parser_tests::chat_corpus::ChatCorpus;

mod source_witnesses {
    use super::*;
    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub(super) enum Api {
        Participant,
        MorWord,
        GraRelation,
        PhoWord,
    }

    impl Api {
        pub(super) const ALL: [Self; 4] = [
            Self::Participant,
            Self::MorWord,
            Self::GraRelation,
            Self::PhoWord,
        ];
    }

    /// Only a producer-bound typed node can supply the copied text and origin.
    /// No independent range/source pair or serialized model enters this constructor.
    pub(super) struct Witness {
        api: Api,
        input: String,
        origin: usize,
        label: Arc<str>,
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
            self.origin
        }

        fn from_node(
            node: SourceSlice<'_, '_>,
            label: &Arc<str>,
            context: &Arc<FragmentSemanticContext>,
        ) -> Result<Option<Self>, String> {
            let api = if node.typed::<ParticipantNode>().is_some() {
                Api::Participant
            } else if node.typed::<MorWordNode>().is_some() {
                Api::MorWord
            } else if node.typed::<GraRelationNode>().is_some() {
                Api::GraRelation
            } else if node.typed::<PhoWordsNode>().is_some() {
                // This node covers the complete compound, not its individual segments.
                Api::PhoWord
            } else {
                return Ok(None);
            };
            if node.text().is_empty() {
                return Err(format!("{label}: empty {api:?} source witness"));
            }
            Ok(Some(Self {
                api,
                input: node.text().to_owned(),
                origin: node.raw_node().start_byte(),
                label: Arc::clone(label),
                context: Arc::clone(context),
            }))
        }

        pub(super) fn compare(
            &self,
            primary: &impl ChatParser,
            native: &impl ChatParser,
            origin: Origin,
            invocation: Invocation,
        ) -> Result<(), String> {
            let offset = match origin {
                Origin::Standalone => 0,
                Origin::Document => self.origin,
            };
            macro_rules! pair {
                ($plain:ident, $contextual:ident) => {
                    match invocation {
                        Invocation::Implicit => compare_parses(
                            |sink| primary.$plain(&self.input, offset, sink),
                            |sink| native.$plain(&self.input, offset, sink),
                        ),
                        Invocation::DocumentContext => compare_parses(
                            |sink| primary.$contextual(&self.input, offset, &self.context, sink),
                            |sink| native.$contextual(&self.input, offset, &self.context, sink),
                        ),
                    }
                };
            }
            match self.api {
                Api::Participant => pair!(
                    parse_participant_entry,
                    parse_participant_entry_with_context
                ),
                Api::MorWord => pair!(parse_mor_word, parse_mor_word_with_context),
                Api::GraRelation => pair!(parse_gra_relation, parse_gra_relation_with_context),
                Api::PhoWord => pair!(parse_pho_word, parse_pho_word_with_context),
            }
        }
    }

    #[derive(Clone, Copy, Debug)]
    pub(super) enum Origin {
        Standalone,
        Document,
    }

    #[derive(Clone, Copy, Debug)]
    pub(super) enum Invocation {
        Implicit,
        DocumentContext,
    }

    /// A partial route population cannot enter the comparison phase.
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
                    return Err(format!("missing source witnesses for {api:?}"));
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
                let label: Arc<str> = fixture.path().display().to_string().into();
                let errors = talkbank_model::ErrorCollector::new();
                let (file, parsed) = parser.parse_chat_file_with_source(&source, &errors);
                let model =
                    talkbank_model::ErrorFreeChatFile::admit(talkbank_model::ParseProduct::Built {
                        file,
                        diagnostics: errors.into_vec(),
                    })
                    .map_err(|error| format!("{label} {ending:?}: {error}"))?;
                let context = Arc::new(FragmentSemanticContext::from_flags(model.option_flags()));
                let parsed = parsed.ok_or_else(|| format!("{label}: producing CST unavailable"))?;
                let root = parsed.root().map_err(|error| format!("{label}: {error}"))?;
                for node in root.descendants() {
                    let node = node.map_err(|error| format!("{label}: {error}"))?;
                    if let Some(witness) = Witness::from_node(node, &label, &context)? {
                        cases.push(witness);
                    }
                }
            }
            Self::admit(cases)
        }
    }
}

use source_witnesses::{Api, Invocation, Origin, Witness, WitnessDeck};

// Test concurrency equivalence-tests-reference-leaf-fragments-isolation: authored deck admission
// uses OnceLock; consumers borrow immutable witnesses. Each transformed deck and native diagnostic
// batch has its own owner.

// Test state equivalence-tests-reference-leaf-fragments-state: complete immutable reference
// snapshot, real producing CST and both native parsers. No fabricated source witness replaces the
// native route population.

/// Guards: Original typed leaf slices agree across native fragment APIs
/// Kind: contract
/// Not a type: Opaque native Witness constructors live inside the producer module. Consumers can
///   borrow existing witnesses and route-complete decks, with no model/source construction bypass.
///   Authored reference admission is shared; transformed decks have phase-scoped Arc ownership.
///   Context and labels share immutable Arc values. The retained CST and lowered model come from
///   the same `parse_chat_file_with_source` operation. Actual participant, MOR-word, GRA-relation and
///   compound phonology node slices must retain meaning at both offsets and both context
///   invocations under authored CRLF and CR transport.
/// State: [equivalence-tests-reference-leaf-fragments-state]
/// Concurrency: [equivalence-tests-reference-leaf-fragments-isolation]
#[test]
fn original_reference_leaf_fragments_agree() -> Result<(), String> {
    let (primary, native) = both_parsers();
    let mut batch = ComparisonBatch::default();
    for ending in LineEnding::ALL {
        let deck = WitnessDeck::reference(&primary, ending)?;
        eprintln!(
            "native witness storage: {} bytes",
            std::mem::size_of::<Witness>()
        );
        eprintln!("{ending:?} original leaf witnesses: {:?}", deck.counts());
        for case in deck.cases() {
            for origin in [Origin::Standalone, Origin::Document] {
                for invocation in [Invocation::Implicit, Invocation::DocumentContext] {
                    batch.record(
                        format!(
                            "{} {:?} {} {ending:?} {origin:?} {invocation:?}",
                            case.label(),
                            case.api(),
                            case.origin()
                        ),
                        case.compare(&primary, &native, origin, invocation),
                    );
                }
            }
        }
    }
    batch.finish()
}

/// Guards: Leaf route admission rejects actual incomplete native populations
/// Kind: boundary
/// Not a type: Opaque native Witness constructors live inside the producer module. Consumers can
///   borrow existing witnesses and route-complete decks, with no model/source construction bypass.
///   Authored reference admission is shared; transformed decks have phase-scoped Arc ownership.
///   Context and labels share immutable Arc values. The retained CST and lowered model come from
///   the same `parse_chat_file_with_source` operation. Removing each route from the actual admitted
///   witness deck must refuse completeness; raw corpus bytes and grammar decide which routes exist.
/// State: [equivalence-tests-reference-leaf-fragments-state]
/// Concurrency: [equivalence-tests-reference-leaf-fragments-isolation]
#[test]
fn original_leaf_population_requires_every_route() -> Result<(), String> {
    let (primary, _) = both_parsers();
    let deck = WitnessDeck::reference(&primary, LineEnding::Authored)?;
    assert!(WitnessDeck::<Witness>::admit(Vec::new()).is_err());
    // Remove one actual route at a time; no fabricated source witness can
    // accidentally make the missing-route control pass.
    for missing in Api::ALL {
        let retained = deck
            .cases()
            .iter()
            .filter(|case| case.api() != missing)
            .collect();
        assert!(WitnessDeck::admit(retained).is_err(), "missing {missing:?}");
    }
    Ok(())
}
