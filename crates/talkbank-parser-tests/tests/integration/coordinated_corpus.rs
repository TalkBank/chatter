//! Coordinated mutation admission over actual reference morphological tiers.
#![allow(clippy::expect_used)]

use talkbank_model::ReadChatFile as _;
use talkbank_model::alignment::{GraHeadRef, SemanticWordIndex1};
use talkbank_model::model::GrammaticalRelation;
use talkbank_model::model::SemanticEq;
use talkbank_model::model::dependent_tier::mor::{
    BlockChunk, CoordinatedMutationError, HostRedirects, ItemTarget, Mor, SpanRoot, SplicedBlock,
    SplicedBlockError,
};

/// Guards: Splicing an authored clitic expansion rewrites the root label and preserves both
///   earlier and later dependents through validation, CHAT rendering and JSON.
/// Kind: transcript
/// Not a type: Block admission proves the lexical donor graph is rooted and the splice plan
///   owns its two checked destinations. The parsers still have to expose the authored edges,
///   and actual output bytes must retain the intended heads and the neighboring comment.
/// State: [diagnostic-corpus-sources]
/// Concurrency: none, both parsers and all models and output buffers are local to this case.
#[test]
fn authored_root_splice_carries_dependents_through_chat_and_json() {
    use talkbank_model::model::{DependentTier, Line, TranscriptName, WriteChat};
    use talkbank_model::validation::ValidChatFile;
    use talkbank_model::{ChatParser, ErrorCode, NullErrorSink, ParseProduct, RuleSelection};
    use talkbank_parser_tests::test_error::strict_valid;

    const HOST: &str = include_str!("../../../../corpus/reference/tiers/mor-gra-splice.cha");
    const DONOR: &str =
        include_str!("../../../../spec/rules/E722/head-zero-without-root-label.cha");

    fn check(parser: &impl ChatParser) {
        let donor = strict_parse(ParseProduct::parse(parser, DONOR))
            .expect("E722 donor parses")
            .align()
            .observe_validation(
                RuleSelection::new(),
                &NullErrorSink,
                TranscriptName::Anonymous,
            );
        let failure = donor
            .validation_result()
            .expect_err("donor lacks a ROOT label");
        assert!(
            failure
                .diagnostics()
                .iter()
                .any(|finding| finding.code == ErrorCode::GraNoRoot)
        );
        let turn = donor.utterances().next().expect("authored donor turn");
        let items = turn.mor_tier().expect("donor MOR").items().to_vec();
        let count: usize = items.iter().map(Mor::count_chunks).sum();
        let relations = turn.gra_tier().expect("donor GRA").relations()[..count].to_vec();
        let block = SplicedBlock::new(items, relations).expect("donor lexical graph is rooted");

        let original =
            strict_valid(ParseProduct::parse(parser, HOST)).expect("authored host is valid");
        let mut edit = original.into_editable();
        let turn = edit
            .lines_mut()
            .as_mut_slice()
            .iter_mut()
            .find_map(|line| match line {
                Line::Utterance(turn) => Some(turn),
                Line::Header(_) | Line::Unreadable(_) | Line::Record(_) => None,
            })
            .expect("authored host turn");
        let [mor, gra, ..] = turn.edit_tiers().dependent_tiers.as_mut_slice() else {
            panic!("authored host needs MOR and GRA");
        };
        let (DependentTier::Mor(mor), DependentTier::Gra(gra)) = (&mut mor.tier, &mut gra.tier)
        else {
            panic!("authored host tier order");
        };
        mor.splice_coordinated(
            gra,
            1,
            block,
            SpanRoot::UtteranceRoot,
            HostRedirects::ByItem,
        )
        .expect("apply the admitted donor at the host root");

        let valid = edit
            .admit()
            .expect("no recovery in the edit")
            .validate(
                RuleSelection::new(),
                &NullErrorSink,
                TranscriptName::Anonymous,
            )
            .expect("edited transcript validates");
        let rendered = valid.to_chat_string();
        assert!(rendered.contains("%mor:\tadv|today pron|we~aux|will verb|walk .\n"));
        assert!(rendered.contains("%gra:\t1|2|ADVMOD 2|0|ROOT 3|2|AUX 4|2|XCOMP 5|2|PUNCT\n"));
        assert!(rendered.contains("%com:\tThe root has dependents on both sides.\n"));
        let reparsed = strict_valid(ParseProduct::parse(parser, &rendered)).expect("CHAT readback");
        assert!(valid.document().semantic_eq(reparsed.document()));
        let wire = talkbank_transform::to_json(&valid, talkbank_transform::JsonLayout::Compact)
            .expect("validated JSON output");
        let restored = ValidChatFile::from_json(&wire, TranscriptName::Anonymous)
            .expect("validated JSON readback");
        assert!(valid.document().semantic_eq(restored.document()));
    }

    check(&TreeSitterParser::new().expect("Tree-sitter parser"));
    check(&talkbank_parser_re2c::Re2cParser::new());
}

/// A block of `item` alone whose first chunk is the span root and every
/// other chunk depends on it: a valid block of the item's shape, for tests
/// whose subject is the host, not the block.
fn rooted_block(item: &Mor) -> SplicedBlock {
    let chunks = u32::try_from(item.count_chunks()).expect("a small item");
    let relations = (1..=chunks)
        .map(|chunk| {
            GrammaticalRelation::from_numbers(
                chunk,
                u32::from(chunk > 1),
                "DEP".try_into().unwrap(),
            )
            .expect("positive chunk")
        })
        .collect();
    SplicedBlock::new(vec![item.clone()], relations).expect("a rooted block")
}

/// The head naming 1-based host chunk `n`.
fn word_head(n: usize) -> GraHeadRef {
    GraHeadRef::from_raw(u32::try_from(n).expect("a small chunk"))
}
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::{chat_corpus::ChatCorpus, test_error::strict_parse};

#[path = "morphology_counting_corpus.rs"]
mod counting_contracts;

/// Guards: a host's and its clitic's features keep their written shape (flat or keyed), key and
///   value through both parsers, the model's JSON and CHAT rendering, so neither backend nor
///   the wire infers a key or normalizes spelling.
/// Kind: wire
/// Not a type: `MorFeatures` and its feature types fix the shapes; that each backend lowers the
///   authored bytes to the same shapes, and that the JSON and CHAT bytes come back unchanged, are
///   facts about outside text. The refused shapes (an empty keyed value, a keyed feature before
///   another) are E702 examples the example harness holds on both parsers.
/// State: [diagnostic-corpus-sources]
/// Concurrency: none
#[test]
fn feature_specs_preserve_main_and_clitic_values() {
    fn check(parser: &impl talkbank_model::ChatParser) {
        use talkbank_model::ErrorCollector;
        use talkbank_model::model::{MorFeatureRef, MorTier, WriteChat};
        use talkbank_parser_tests::repo_paths::spec_example;
        // Each example with the host's and the clitic's feature, as (key, value).
        for (example, expected) in [
            (
                "rules/E702/host-and-clitic-flat-features-control.cha",
                [(None, "Nom"), (None, "Pres")],
            ),
            (
                "rules/E702/host-and-clitic-keyed-features-control.cha",
                [(Some("Case"), "Nom"), (Some("Tense"), "Pres")],
            ),
        ] {
            let source = spec_example(example);
            let parse_errors = ErrorCollector::new();
            let file = parser
                .parse_chat_file(&source, 37, &parse_errors)
                .into_option()
                .expect("both feature shapes parse");
            assert!(
                parse_errors.is_empty(),
                "{}: {:?}",
                parser.parser_name(),
                parse_errors.to_vec()
            );
            let utterance = file.utterances().next().expect("authored utterance");
            let mor = utterance.mor_tier().expect("authored morphology");
            let item = &mor.items()[0];
            assert_eq!(item.post_clitics.len(), 1);
            let words = [&item.main, &item.post_clitics[0]];
            for (word, (key, value)) in words.into_iter().zip(expected) {
                let features: Vec<_> = word.features.iter().collect();
                let observed = match features.as_slice() {
                    [MorFeatureRef::Flat(flat)] => (None, flat.as_str()),
                    [MorFeatureRef::Keyed(keyed)] => (Some(keyed.key()), keyed.value()),
                    other => panic!("{example}: one feature expected, found {other:?}"),
                };
                assert_eq!(observed, (key, value), "{example}");
            }
            let wire = serde_json::to_string(mor).expect("serialize morphology");
            let decoded: MorTier = serde_json::from_str(&wire).expect("decode morphology");
            assert!(decoded.semantic_eq(mor));
            assert_eq!(decoded.to_chat_string(), mor.to_chat_string());
            assert_eq!(file.unvalidated_text().into_unvalidated_string(), source);
        }
    }
    check(&TreeSitterParser::new().expect("parser"));
    check(&talkbank_parser_re2c::Re2cParser::new());
    // Imported JSON shape is independent of backend and parsed word position.
    for nontext in [
        serde_json::Value::Null,
        serde_json::json!(42),
        serde_json::json!([]),
    ] {
        assert!(serde_json::from_value::<talkbank_model::model::MorFeature>(nontext).is_err());
    }
}

/// Guards: Clitic projection retains host identity, chunk ordering and authored GRA heads.
/// Kind: contract
/// Not a type: AlignedReferencePair and SplicedBlock admit counted morphology/dependency payloads
///   before coordinated edits. Raw JSON, unchecked ranges and source-specific head relations remain
///   admission inputs. The clitics-and-compounds source fixes five chunk roles, item starts, ROOT
///   integer wire and out-of-range admission refusals.
/// State: [diagnostic-corpus-sources]
/// Concurrency: none
#[test]
fn reference_clitic_projection_preserves_authored_items_and_dependency_heads() {
    use talkbank_model::alignment::indices::MorItemIndex;
    use talkbank_model::model::MorChunkKind;
    use talkbank_parser_tests::repo_paths::workspace_root;
    let source = std::fs::read_to_string(
        workspace_root().join("corpus/reference/edge-cases/clitics-and-compounds.cha"),
    )
    .expect("canonical clitic reference");
    let parser = TreeSitterParser::new().expect("parser");
    let file = strict_parse(parser.parse_chat_file(&source)).expect("reference parses");
    let utterance = file.utterances().next().expect("it's a cookie");
    let mor = utterance.mor_tier().expect("authored morphology");
    let gra = utterance.gra_tier().expect("authored dependencies");
    assert_eq!(mor.count_chunks(), 5);
    // Authored order: it~be a cookie . ; the two first chunks share item 0.
    let expected = [
        (MorChunkKind::Main, Some("it"), Some(0)),
        (MorChunkKind::PostClitic, Some("be"), Some(0)),
        (MorChunkKind::Main, Some("a"), Some(1)),
        (MorChunkKind::Main, Some("cookie"), Some(2)),
        (MorChunkKind::Terminator, None, None),
    ];
    for (index, (kind, lemma, host)) in expected.into_iter().enumerate() {
        let chunk = mor.chunk_at(index).expect("authored chunk");
        assert_eq!(chunk.kind(), kind);
        assert_eq!(chunk.lemma(), lemma);
        assert_eq!(mor.item_index_of_chunk(index), host);
        match host {
            Some(item) => {
                assert!(std::ptr::eq(
                    chunk.host_item().expect("host"),
                    &mor.items()[item]
                ));
                assert!(chunk.terminator().is_none());
            }
            None => {
                assert!(chunk.host_item().is_none());
                assert!(std::ptr::eq(
                    chunk.terminator().expect("terminator"),
                    &mor.terminator
                ));
            }
        }
    }
    for (item, (start, head)) in [(1, 4), (3, 4), (4, 0)].into_iter().enumerate() {
        let item = MorItemIndex::new(item);
        let raw_item: usize = item.into();
        assert_eq!(MorItemIndex::from(raw_item), item);
        assert_eq!(item.to_string(), raw_item.to_string());
        assert_eq!(
            mor.semantic_index_of_item_start(item)
                .expect("item start")
                .as_usize(),
            start
        );
        let actual = mor
            .governing_head_for_item(gra, item)
            .expect("authored head");
        assert_eq!(actual, GraHeadRef::from_raw(head));
        assert_eq!(actual.as_raw(), head);
        let wire = serde_json::to_string(&actual).expect("head wire format");
        assert_eq!(
            wire,
            head.to_string(),
            "ROOT and word heads remain integer JSON"
        );
        assert_eq!(
            serde_json::from_str::<GraHeadRef>(&wire).expect("head admission"),
            actual
        );
        match actual.word() {
            None => assert_eq!(head, 0, "ROOT is not a word index"),
            Some(word) => {
                assert_eq!(word.get(), head);
                assert_eq!(word.to_string(), head.to_string());
                assert!(mor.chunk_at(word.to_chunk_index().as_usize()).is_some());
            }
        }
    }
    assert!(
        SemanticWordIndex1::new(0).is_err(),
        "ROOT cannot enter the word-index state"
    );
    assert!(serde_json::from_str::<SemanticWordIndex1>("0").is_err());
    for invalid in ["-1", "1.5", "null", "\"1\""] {
        assert!(
            serde_json::from_str::<GraHeadRef>(invalid).is_err(),
            "{invalid}"
        );
    }
    for index in [5, usize::MAX] {
        assert!(mor.chunk_at(index).is_none());
        assert!(mor.item_index_of_chunk(index).is_none());
    }
    for index in [mor.len(), usize::MAX] {
        let item = MorItemIndex::new(index);
        assert!(mor.semantic_index_of_item_start(item).is_none());
        assert!(matches!(mor.governing_head_for_item(gra, item),
            Err(talkbank_model::model::dependent_tier::mor::tier::CoordinatedMutationError::ItemIndexOutOfBounds {
                index: actual, len,
            }) if actual == index && len == mor.len()));
    }
}

/// Guards: Missing GRA slots report their semantic index and actual tier length.
/// Kind: boundary
/// Not a type: AlignedReferencePair and SplicedBlock admit counted morphology/dependency payloads
///   before coordinated edits. Raw JSON, unchecked ranges and source-specific head relations remain
///   admission inputs. Canonical error specs must positively witness missing relation slots while
///   present slots preserve their actual head.
/// State: [diagnostic-corpus-sources]
/// Concurrency: none
#[test]
fn canonical_morphology_projection_refuses_missing_relation_slots() {
    use talkbank_model::ErrorCollector;
    use talkbank_model::alignment::indices::MorItemIndex;
    use talkbank_model::model::dependent_tier::mor::tier::CoordinatedMutationError;
    let corpus = ChatCorpus::specification().expect("canonical error specifications");
    let parser = TreeSitterParser::new().expect("parser");
    let mut missing = 0;
    for fixture in corpus.fixtures() {
        let file = parser.parse_chat_file_streaming(fixture.source(), &ErrorCollector::new());
        for utterance in file.utterances() {
            let (Some(mor), Some(gra)) = (utterance.mor_tier(), utterance.gra_tier()) else {
                continue;
            };
            for index in 0..mor.len() {
                let item = MorItemIndex::new(index);
                let start = mor
                    .semantic_index_of_item_start(item)
                    .expect("existing item");
                match mor.governing_head_for_item(gra, item) {
                    Ok(head) => assert_eq!(
                        head,
                        gra.relation_at_semantic_index(start)
                            .expect("present slot")
                            .head()
                    ),
                    Err(CoordinatedMutationError::GraRelationMissing {
                        semantic_index,
                        gra_len,
                    }) => {
                        assert_eq!(semantic_index, start);
                        assert_eq!(gra_len, gra.relation_count());
                        assert!(gra.relation_at_semantic_index(start).is_none());
                        missing += 1;
                    }
                    Err(error) => panic!(
                        "existing item projection: {}: {error}",
                        fixture.path().display()
                    ),
                }
            }
        }
    }
    assert!(
        missing > 0,
        "specs must witness missing relation slots, not just valid projections"
    );
}

/// Parsed tiers admitted by the canonical alignment owner. This is evidence
/// of count/index alignment, not a certificate of dependency-tree validity.
struct AlignedReferencePair<'a> {
    mor: &'a talkbank_model::model::MorTier,
    gra: &'a talkbank_model::model::GraTier,
}

impl<'a> AlignedReferencePair<'a> {
    fn admit(
        mor: &'a talkbank_model::model::MorTier,
        gra: &'a talkbank_model::model::GraTier,
    ) -> Option<Self> {
        talkbank_model::alignment::align_mor_to_gra(mor, gra)
            .errors()
            .is_empty()
            .then_some(Self { mor, gra })
    }

    fn exercise_construction(&self) {
        use talkbank_model::alignment::{
            MorGraConstructionError, MorGraTerminatorSlot, try_align_mor_gra,
        };
        let (terminal_relation, item_relations) = self
            .gra
            .relations()
            .split_last()
            .expect("aligned morphology always includes its terminator");
        let terminal = MorGraTerminatorSlot {
            terminator: self.mor.terminator.clone(),
            relation: terminal_relation.clone(),
        };
        let construct = |relations| {
            try_align_mor_gra(
                self.mor.items().to_vec(),
                relations,
                terminal.clone(),
                self.mor.location,
            )
        };
        let (mor, gra) = construct(item_relations.to_vec()).expect("admitted reference pair");
        assert!(mor.semantic_eq(self.mor));
        assert!(gra.semantic_eq(self.gra));
        assert_eq!(mor.location, self.mor.location);
        assert_eq!(
            gra.location, self.mor.location,
            "constructor assigns the supplied shared span"
        );
        assert!(
            talkbank_model::alignment::align_mor_to_gra(&mor, &gra)
                .errors()
                .is_empty()
        );

        // Deliberate API error variant: count the existing terminator relation
        // twice. The expected refusal comes from the constructor's contract,
        // not from blessing its current serialized output as golden CHAT.
        assert_eq!(
            construct(self.gra.relations().to_vec()).expect_err("extra relation"),
            MorGraConstructionError::CountMismatch {
                mor_chunks: item_relations.len(),
                gra_relations: item_relations.len() + 1,
            }
        );
        if let Some((_, short)) = item_relations.split_last() {
            assert_eq!(
                construct(short.to_vec()).expect_err("missing relation"),
                MorGraConstructionError::CountMismatch {
                    mor_chunks: item_relations.len(),
                    gra_relations: short.len(),
                }
            );
        }
    }
}

/// Guards: Co-construction preserves aligned reference pairs and refuses extra/missing relations.
/// Kind: boundary
/// Not a type: AlignedReferencePair and SplicedBlock admit counted morphology/dependency payloads
///   before coordinated edits. Raw JSON, unchecked ranges and source-specific head relations remain
///   admission inputs. Actual clitic pairs independently specify chunk cardinality and exact
///   CountMismatch payloads at construction.
/// State: [diagnostic-corpus-sources]
/// Concurrency: none
#[test]
fn reference_mor_gra_co_construction_preserves_pairs_and_refuses_count_variants() {
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("reference corpus");
    let mut pairs = 0;
    let mut clitic_pairs = 0;
    for fixture in corpus.fixtures() {
        let file =
            strict_parse(parser.parse_chat_file(fixture.source())).expect("reference parses");
        for utterance in file.utterances() {
            let (Some(mor), Some(gra)) = (utterance.mor_tier(), utterance.gra_tier()) else {
                continue;
            };
            let Some(pair) = AlignedReferencePair::admit(mor, gra) else {
                continue;
            };
            pair.exercise_construction();
            pairs += 1;
            clitic_pairs += usize::from(mor.items().iter().any(|item| item.count_chunks() > 1));
        }
    }
    assert!(pairs > 0, "reference corpus must supply aligned pairs");
    assert!(
        clitic_pairs > 0,
        "reference corpus must distinguish chunks from items"
    );
}

/// A complete parsed lexical block with only block-relative dependency heads.
/// The constructor retains the admitted tier pair, rather than letting its
/// chunk count or donor relations drift independently.
struct DonorBlock {
    mor: talkbank_model::model::MorTier,
    gra: talkbank_model::model::GraTier,
    chunks: usize,
    block: SplicedBlock,
}

impl DonorBlock {
    fn admit(
        mor: &talkbank_model::model::MorTier,
        gra: &talkbank_model::model::GraTier,
    ) -> Option<Self> {
        let chunks: usize = mor.items().iter().map(|item| item.count_chunks()).sum();
        if chunks == 0
            || !talkbank_model::alignment::align_mor_to_gra(mor, gra)
                .errors()
                .is_empty()
        {
            return None;
        }
        let relations = gra.relations().get(..chunks)?;
        let block = SplicedBlock::new(mor.items().to_vec(), relations.to_vec()).ok()?;
        Some(Self {
            mor: mor.clone(),
            gra: gra.clone(),
            chunks,
            block,
        })
    }
}

/// Guards: Coordinated donor replacement preserves heads while changing chunk count.
/// Kind: contract
/// Not a type: AlignedReferencePair and SplicedBlock admit counted morphology/dependency payloads
///   before coordinated edits. Raw JSON, unchecked ranges and source-specific head relations remain
///   admission inputs. Two distinct admitted source blocks exercise both size directions, root
///   redirection and the surviving relation labels.
/// State: [diagnostic-corpus-sources]
/// Concurrency: none
#[test]
fn reference_coordinated_replacement_grows_and_shrinks_with_admitted_donors() {
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("reference corpus");
    let mut blocks: Vec<DonorBlock> = Vec::new();
    'fixtures: for fixture in corpus.fixtures() {
        let file =
            strict_parse(parser.parse_chat_file(fixture.source())).expect("reference parses");
        for utterance in file.utterances() {
            let (Some(mor), Some(gra)) = (utterance.mor_tier(), utterance.gra_tier()) else {
                continue;
            };
            let Some(block) = DonorBlock::admit(mor, gra) else {
                continue;
            };
            if blocks
                .first()
                .is_some_and(|first| first.chunks == block.chunks)
            {
                continue;
            }
            blocks.push(block);
            if blocks.len() == 2 {
                break 'fixtures;
            }
        }
    }
    assert_eq!(
        blocks.len(),
        2,
        "reference corpus must supply distinct block sizes"
    );
    for (host, donor) in [(&blocks[0], &blocks[1]), (&blocks[1], &blocks[0])] {
        let mut mor = host.mor.clone();
        let mut gra = host.gra.clone();
        // The blocks share no item correspondence, so the redirects are
        // stated: every host dependent of the old block goes to the donor's
        // first chunk.
        mor.splice_range_coordinated(
            &mut gra,
            0..host.mor.items().len(),
            donor.block.clone(),
            SpanRoot::UtteranceRoot,
            HostRedirects::PerItem(vec![
                ItemTarget::Chunk(BlockChunk::FIRST);
                host.mor.items().len()
            ]),
        )
        .expect("admitted donor replacement");
        assert_eq!(mor.items(), donor.mor.items());
        assert_eq!(
            gra.relations().len(),
            host.gra.relations().len() - host.chunks + donor.chunks
        );
        assert!(
            talkbank_model::alignment::align_mor_to_gra(&mor, &gra)
                .errors()
                .is_empty(),
            "size-changing replacement must preserve mor/gra cardinality and index validity"
        );
        for (index, relation) in gra.relations().iter().enumerate() {
            assert_eq!(relation.index().as_usize(), index + 1);
            if index < donor.chunks {
                assert_eq!(relation.head(), donor.gra.relations()[index].head());
            } else {
                let original = &host.gra.relations()[index - donor.chunks + host.chunks];
                let expected = match original.head() {
                    GraHeadRef::Root => GraHeadRef::Root,
                    GraHeadRef::Word(head) if head.as_usize() <= host.chunks => word_head(1),
                    GraHeadRef::Word(head) => {
                        word_head(head.as_usize() - host.chunks + donor.chunks)
                    }
                };
                assert_eq!(relation.head(), expected);
                assert_eq!(relation.relation(), original.relation());
            }
        }
    }
}

/// Guards: Single-item splice admission distinguishes local heads, foreign heads and wrong counts.
/// Kind: boundary
/// Not a type: AlignedReferencePair and SplicedBlock admit counted morphology/dependency payloads
///   before coordinated edits. Raw JSON, unchecked ranges and source-specific head relations remain
///   admission inputs. Reference morphology supplies real in-block/out-of-block head controls and a
///   positive unchanged-content splice witness.
/// State: [diagnostic-corpus-sources]
/// Concurrency: none
#[test]
fn reference_single_splices_refuse_unrebased_donor_heads_and_wrong_counts() {
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("reference corpus");
    let mut head_refusals = 0;
    let mut count_refusals = 0;
    let mut single_admissions = 0;
    for fixture in corpus.fixtures() {
        let file =
            strict_parse(parser.parse_chat_file(fixture.source())).expect("reference parses");
        for utterance in file.utterances() {
            let (Some(original_mor), Some(original_gra)) =
                (utterance.mor_tier(), utterance.gra_tier())
            else {
                continue;
            };
            let Some(first) = original_mor.items().first() else {
                continue;
            };
            let chunks = first.count_chunks();
            let Some(relations) = original_gra.relations().get(..chunks) else {
                continue;
            };
            if relations.iter().any(
                |relation| matches!(relation.head(), GraHeadRef::Word(head) if head.as_usize() > chunks),
            ) {
                // An unrebased donor head is refused where the block is
                // built, before any splice can see it.
                assert!(matches!(
                    SplicedBlock::new(vec![first.clone()], relations.to_vec()),
                    Err(SplicedBlockError::HeadOutOfBlock { .. })
                ));
                head_refusals += 1;
            } else if talkbank_model::alignment::align_mor_to_gra(original_mor, original_gra)
                .errors()
                .is_empty()
            {
                let mut mor = original_mor.clone();
                let mut gra = original_gra.clone();
                let block = SplicedBlock::new(vec![first.clone()], relations.to_vec())
                    .expect("reference first-item heads are local to the replacement");
                mor.splice_coordinated(
                    &mut gra,
                    0,
                    block,
                    SpanRoot::UtteranceRoot,
                    HostRedirects::ByItem,
                )
                .expect("a block holding the utterance's root takes its place");
                assert!(mor.semantic_eq(original_mor));
                assert!(
                    talkbank_model::alignment::align_mor_to_gra(&mor, &gra)
                        .errors()
                        .is_empty()
                );
                single_admissions += 1;
            }
            // An entire tier's relations cannot be supplied for only its first
            // item when it also contains other chunks (including punctuation).
            if original_gra.relations().len() != chunks {
                assert!(matches!(
                    SplicedBlock::new(vec![first.clone()], original_gra.relations().to_vec()),
                    Err(SplicedBlockError::CountMismatch { .. })
                ));
                count_refusals += 1;
            }
        }
    }
    assert!(
        head_refusals > 0,
        "reference heads must witness refusal of an unrebased block"
    );
    assert!(
        count_refusals > 0,
        "reference relations must witness a mismatched donor count"
    );
    assert!(
        single_admissions > 0,
        "reference blocks must witness single-item admission"
    );
}

/// Guards: A host with too few GRA slots refuses coordinated editing atomically.
/// Kind: boundary
/// Not a type: AlignedReferencePair and SplicedBlock admit counted morphology/dependency payloads
///   before coordinated edits. Raw JSON, unchecked ranges and source-specific head relations remain
///   admission inputs. Authored error specs must witness GraTierTooShort while both original tier
///   payloads remain equal after refusal.
/// State: [diagnostic-corpus-sources]
/// Concurrency: none
#[test]
fn spec_short_grammatical_tiers_refuse_single_splices_atomically() {
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::specification().expect("spec corpus");
    let mut refusals = 0;
    for fixture in corpus.fixtures() {
        let errors = talkbank_model::ErrorCollector::new();
        let file = parser.parse_chat_file_streaming(fixture.source(), &errors);
        for utterance in file.utterances() {
            let (Some(original_mor), Some(original_gra)) =
                (utterance.mor_tier(), utterance.gra_tier())
            else {
                continue;
            };
            let mut end = 0;
            for (index, item) in original_mor.items().iter().enumerate() {
                end += item.count_chunks();
                if end <= original_gra.relations().len() {
                    continue;
                }
                let mut mor = original_mor.clone();
                let mut gra = original_gra.clone();
                let refused = mor.splice_coordinated(
                    &mut gra,
                    index,
                    rooted_block(item),
                    SpanRoot::UtteranceRoot,
                    HostRedirects::ByItem,
                );
                assert!(
                    matches!(
                        refused,
                        Err(CoordinatedMutationError::GraTierTooShort { .. })
                    ),
                    "short host gra admitted: {}: {refused:?}",
                    fixture.path().display()
                );
                assert_eq!(&mor, original_mor, "refusal changed mor");
                assert_eq!(&gra, original_gra, "refusal changed gra");
                refusals += 1;
            }
        }
    }
    assert!(refusals > 0, "spec data must witness a short host gra tier");
}

/// Guards: Invalid replacement ranges preserve host tiers and legal whole ranges keep heads.
/// Kind: boundary
/// Not a type: AlignedReferencePair and SplicedBlock admit counted morphology/dependency payloads
///   before coordinated edits. Raw JSON, unchecked ranges and source-specific head relations remain
///   admission inputs. Reversed, empty and beyond-end raw ranges still cross the public admission
///   edge, alongside an admitted reference block control.
/// State: [diagnostic-corpus-sources]
/// Concurrency: none
#[test]
fn reference_coordinated_splices_refuse_invalid_ranges_atomically() {
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("reference corpus");
    let mut witnesses = 0;
    for fixture in corpus.fixtures() {
        let file =
            strict_parse(parser.parse_chat_file(fixture.source())).expect("reference parses");
        for utterance in file.utterances() {
            let (Some(original_mor), Some(original_gra)) =
                (utterance.mor_tier(), utterance.gra_tier())
            else {
                continue;
            };
            let Some(first) = original_mor.items().first() else {
                continue;
            };
            let len = original_mor.items().len();
            for range in [std::ops::Range { start: 1, end: 0 }, len..len, 0..len + 1] {
                let mut mor = original_mor.clone();
                let mut gra = original_gra.clone();
                assert!(
                    matches!(
                        mor.splice_range_coordinated(
                            &mut gra,
                            range,
                            rooted_block(first),
                            SpanRoot::UtteranceRoot,
                            HostRedirects::ByItem,
                        ),
                        Err(CoordinatedMutationError::InvalidItemRange { .. }
                            | CoordinatedMutationError::ItemIndexOutOfBounds { .. })
                    ),
                    "invalid replacement range admitted: {}",
                    fixture.path().display()
                );
                assert_eq!(&mor, original_mor, "refusal changed mor");
                assert_eq!(&gra, original_gra, "refusal changed gra");
            }
            // Replacing the lexical block with itself, item by item, retains its
            // payload and leaves every outside dependent (the terminator) on
            // the word it depended on.
            let chunks: usize = original_mor
                .items()
                .iter()
                .map(|item| item.count_chunks())
                .sum();
            let relations: Vec<_> = original_gra
                .relations()
                .iter()
                .take(chunks)
                .cloned()
                .collect();
            if let Ok(block) = SplicedBlock::new(original_mor.items().to_vec(), relations) {
                let mut mor = original_mor.clone();
                let mut gra = original_gra.clone();
                mor.splice_range_coordinated(
                    &mut gra,
                    0..len,
                    block,
                    SpanRoot::UtteranceRoot,
                    HostRedirects::ByItem,
                )
                .expect("complete reference block is admitted");
                assert!(mor.semantic_eq(original_mor));
                assert_eq!(gra.relations().len(), original_gra.relations().len());
                for (index, (actual, original)) in gra
                    .relations()
                    .iter()
                    .zip(original_gra.relations())
                    .enumerate()
                {
                    if index < chunks {
                        assert_eq!(actual.index().as_usize(), index + 1);
                        assert_eq!(actual.head(), original.head());
                        assert_eq!(
                            actual.relation().as_str(),
                            if original.head() == GraHeadRef::Root {
                                "ROOT"
                            } else {
                                original.relation().as_str()
                            }
                        );
                    } else {
                        assert_eq!(actual.index(), original.index());
                        assert_eq!(actual.head(), original.head());
                        assert_eq!(actual.relation(), original.relation());
                    }
                }
                witnesses += 1;
            }
        }
    }
    assert!(
        witnesses > 0,
        "reference data must witness successful coordinated replacement"
    );
}
