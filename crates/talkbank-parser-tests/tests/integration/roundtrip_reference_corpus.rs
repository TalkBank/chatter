//! Complete successful transcript journeys over the authored reference corpus.

#![allow(clippy::expect_used, clippy::panic)]

use std::path::PathBuf;

use rstest::rstest;
use std::ops::ControlFlow;
use talkbank_model::alignment::helpers::{
    MorPositionPayload, PositionalDomain, WordItem, collect_tier_items, visit_mor_positions,
    walk_words,
};
use talkbank_model::alignment::{
    GraIndex, GraNeighborhoodHead, ModItemIndex, MorChunkIndex, MorItemIndex, MorPairingRow,
    NativePairing, PhoItemIndex, PhonAlignmentOutcome, PositionalRow, SylWordIndex,
};
use talkbank_model::model::{
    ChatFile, Header, SemanticEq, TranscriptName, UtteranceContent, WordCategory, WordContent,
    WriteChat,
};
use talkbank_model::validation::{AlignedUtterance, ValidChatFile};
use talkbank_model::{
    ChatParser, ErrorCollector, NullErrorSink, ParseOutcome, RuleSelection, SourceParseAttempt,
    Utterance,
};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_re2c::Re2cParser;
use talkbank_parser_tests::chat_corpus::ChatCorpus;
use talkbank_transform::JsonLayout;

#[path = "reference_annotation_projection.rs"]
mod reference_annotation_projection;

#[path = "reference_clock_projections.rs"]
mod reference_clock_projections;

#[path = "reference_overlap_projection.rs"]
mod reference_overlap_projection;

#[path = "reference_participant_join.rs"]
mod reference_participant_join;

#[path = "reference_spelling_projection.rs"]
mod reference_spelling_projection;

#[path = "reference_shortcut_languages.rs"]
mod reference_shortcut_languages;

#[path = "reference_wor_projection.rs"]
mod reference_wor_projection;

/// Guards: Each reference transcript crosses clean parse, complete validation,
///   and semantic CHAT roundtrip with both parser backends. Its valid JSON
///   passes the published schema and a complete semantic import. The authored
///   overlap controls check source utterance timing, indexed sibling assignment
///   and exact relation equality across backends. Timing controls require exact
///   drift counts, carry all four adjacency classes into one interval hull,
///   retain untimed word positions through sequence refusal, and bind a
///   supplied `xxx` to its producing position through both serializers.
///   The bilingual timing control preserves the written `%wor` precode and
///   generates a precode-free timing tier from the same main tier. The spelling
///   control checks authored UTF-8 ranges, extracted lexical text, and JSON
///   without source coordinates. The participant control checks declaration
///   order when the written IDs use a different order, exact code lookup
///   and both borrowed and detached per-speaker metadata. The Phon
///   control checks both word positions in all three companion bindings.
///   The interleaved Phon control keeps those bindings on the middle turn.
///   The four-companion control retains the phone intervals with its bindings.
///   The clock projection control checks the numeric units of the same
///   two-field spelling in the time headers and the timing tier, and keeps
///   bare seconds, full endpoints and short endpoints in their written order.
///   The clitic control checks main tokens and their original MOR items,
///   each relation's borrowed chunk and host, and exact dependency endpoints
///   on both native models and JSON import. Each post-clitic's neighborhood
///   retains its head and the authored order of its dependents.
///   The PHO and SIN group controls check the exact main and dependent text
///   borrowed from each computed row, including the authored grouped payload.
///   The shortcut control checks exact ordered assignments and their separate
///   word, span and baseline provenance through analysis and JSON.
///   The Types controls preserve long and leading-zero labels in each field
///   through the public display readers and complete CHAT and JSON journeys.
///   The ordered annotation control checks the display order and exact
///   source owners of annotations and retrace markers on both backends.
///   The morphology separator control reads borrowed token text, the exact
///   source span and ordinal of each tag, and lexical-only PHO, SIN and WOR
///   positions from the same admitted transcripts.
///   The single-turn documents keep their caller coordinates, CA omission
///   or ordinary shortening, and attached tier through both utterance APIs.
///   The nested CA example retains omissions inside and outside a repetition.
/// Kind: transcript
/// Not a type: Only validated models can reach these writers. The authored
///   bytes still decide whether both parsers reach that state and whether their
///   written CHAT and JSON preserve the admitted model when read back. Side-typed
///   points and regions rule out cross-side matches. The partner choice and the
///   exact speaker, source position and timing still come from the fixture.
///   WOR counts, stale spellings, optional marker positions and interval
///   geometry come from authored pairs. The timing tier has one wire type
///   for both origins, so the bilingual pair checks its exact serialized
///   precode in each construction route.
///   The spelling control verifies actual display and lexical bytes plus heap
///   sharing for a long token carried out of the producing model. The roster
///   join carries membership and the selected slot. The authored order of
///   declarations, IDs, and birth dates still decides the metadata each view
///   owns and its position. A differently cased query must miss the authored
///   code. The companion index types
///   constrain the two source spaces, but actual tier order determines the
///   two bindings each backend and JSON import compute. The actual middle
///   turn and unannotated surrounding turns determine which model owns them.
///   The writer boundaries must preserve the authored interval endpoints and
///   phone order when all four companions share one utterance.
///   Complete clock components carry their numeric arity. Both parsers and
///   the JSON reader must still assign units and preserve the written sequence.
///   A pairing binds admitted rows to their tiers. The authored clitics still
///   decide how many chunks precede a host and where its relation points.
///   The source-side position types separate the two walks, while the authored
///   group and item order still determine the row text from each backend.
///   Shortcut evidence is scoped to one utterance. The authored precode and
///   marked words still decide its actual baseline, alternate and wire rows.
///   The Types atom admits one lexical shape, while both parsers and the
///   validating JSON import must preserve the authored labels in their roles.
///   Scope types carry annotations but cannot establish where the parser
///   located their actual spellings or the retrace marker.
///   The morphology payload type separates words from admitted tag
///   separators. Authored glyphs still decide which positions get which
///   payload and whether each parser kept their source ranges.
///   The extraction carries the turn and the options of its own document.
///   The authored parenthetical spellings still decide whether the result
///   contains a CA omission or an ordinary shortening.
///   The age components belong to their own ID. The authored declaration order and
///   separate ID order still have to survive both parsers and JSON import, including
///   the distinction between an explicit zero month and an omitted component.
/// State: Committed reference files supply immutable CHAT. Parsing, validation
///   and decoding use invocation-local state. The embedded schema is read-only.
/// Concurrency: [reference-corpus-oncelock]
#[rstest]
fn roundtrip_reference(#[files("../../corpus/reference/**/*.cha")] path: PathBuf) {
    let corpus = ChatCorpus::reference().expect("complete reference corpus");
    let fixture = corpus
        .fixture(&path)
        .expect("discovered reference is an admitted population member");
    let name = fixture.transcript_name();

    let tree_sitter = TreeSitterParser::new().expect("Tree-sitter");
    let tree = fixture
        .valid_tree_sitter(&tree_sitter)
        .unwrap_or_else(|failure| panic!("{} (Tree-sitter): {failure}", path.display()));
    let tree_roundtrip = check_chat(tree.validation(), &tree_sitter, name);

    let re2c = Re2cParser::new();
    let native = validated(&re2c, fixture.source(), name, fixture.rules());
    let native_roundtrip = check_chat(native.validation(), &re2c, name);

    if let Some(claim) = CompleteTurnClaim::for_fixture(&path) {
        let expected = tree.utterances().next().expect("validated authored turn");
        check_complete_utterance(&tree_sitter, fixture.source(), expected, claim);
        check_complete_utterance(&re2c, fixture.source(), expected, claim);
    }

    if let Some(claim) = reference_overlap_projection::OverlapClaim::for_fixture(&path) {
        claim.check(&tree_roundtrip, &native_roundtrip, fixture.source());
    }

    reference_wor_projection::check_recorded(&path, [tree.validation(), native.validation()]);

    if path.ends_with("content/separators.cha") {
        for file in [tree.validation(), native.validation()] {
            check_mor_tag_positions(file, fixture.source());
        }
    }

    // The valid model has one JSON wire shape, shared by the parser backends
    // and formatting choices. The CLI separately tests pretty versus compact.
    let json = talkbank_transform::to_json(tree.validation(), JsonLayout::Compact)
        .expect("serialize the valid transcript");
    talkbank_transform::validate_json_string(&json).expect("published transcript schema");
    let restored = ValidChatFile::from_json(&json, name).expect("import the valid transcript");
    assert!(
        tree.semantic_eq(restored.document()),
        "JSON changed the model"
    );

    if path.ends_with("languages/bilingual-shortcut-scopes.cha") {
        reference_shortcut_languages::check(
            [tree.validation(), native.validation(), &restored],
            &json,
        );
    }

    for claim in reference_clock_projections::ClockClaim::for_fixture(&path) {
        claim.check(
            [tree.document(), native.document(), restored.document()],
            [&tree_roundtrip.chat, &native_roundtrip.chat],
        );
    }

    if path.ends_with("tiers/gra-clitic-heads.cha") {
        for file in [tree.validation(), native.validation(), &restored] {
            check_clitic_dependencies(file);
        }
    }
    for file in [tree.validation(), native.validation(), &restored] {
        if path.ends_with("annotation/groups-phonological.cha") {
            check_pho_rows(file);
        } else if path.ends_with("annotation/groups-sign.cha") {
            check_sin_rows(file);
        }
    }

    let expected_types = match path.file_name().and_then(|name| name.to_str()) {
        Some("types-field-lengths.cha") => Some([
            "LongitudinalFollowup2026YearTwo",
            "toy2",
            "CommunityStudyCohort2026Group03",
        ]),
        Some("types-numeric-labels.cha") => Some(["0007", "Count0042", "0009"]),
        _ => None,
    };
    if let Some(expected) = expected_types {
        check_types_fields(
            [tree.document(), native.document(), restored.document()],
            [&tree_roundtrip.chat, &native_roundtrip.chat],
            expected,
        );
    }

    if path.ends_with("tiers/wor-optional-runs.cha") {
        for model in [tree.validation(), native.validation(), &restored] {
            reference_wor_projection::check_optional_runs(model.document())
                .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        }
    }

    if path.ends_with("annotation/ordered-positions.cha") {
        for model in [tree.validation(), native.validation()] {
            reference_annotation_projection::check(model, fixture.source())
                .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        }
    }

    if path.ends_with("headers/participant-metadata-order.cha") {
        reference_participant_join::check([
            tree.document(),
            native.document(),
            restored.document(),
        ]);
    }

    if path.ends_with("word-features/spelling-projections.cha") {
        reference_spelling_projection::check(
            fixture.source(),
            tree.validation(),
            native.validation(),
            &restored,
        );
    }

    if path.ends_with("tiers/phon-syllabification.cha") {
        for file in [tree.validation(), native.validation(), &restored] {
            check_phon_bindings(
                file.aligned_utterances()
                    .last()
                    .expect("two-word Phon control")
                    .expect("computed Phon alignment"),
                2,
            );
        }
    }

    if path.ends_with("tiers/phon-interleaved-turns.cha") {
        for file in [tree.validation(), native.validation(), &restored] {
            let mut turns = file.aligned_utterances();
            let [Some(Ok(before)), Some(Ok(middle)), Some(Ok(after)), None] =
                std::array::from_fn(|_| turns.next())
            else {
                panic!("the Phon alignment must belong to the middle of three turns");
            };
            assert!(before.alignments().phon.phoaln.is_none());
            check_phon_bindings(middle, 2);
            assert!(after.alignments().phon.phoaln.is_none());
        }
    }

    if path.ends_with("tiers/phon-four-companions.cha") {
        for file in [tree.validation(), native.validation(), &restored] {
            let turn = file
                .aligned_utterances()
                .next()
                .expect("timed Phon turn")
                .expect("computed Phon alignment");
            let intervals = turn.utterance().phoint_tier().expect("interval companion");
            let [group] = intervals.groups.items() else {
                panic!("the authored interval tier covers one word");
            };
            let observed: Vec<_> = group
                .phones
                .iter()
                .map(|phone| {
                    let timing = &phone.bullet.timing;
                    (phone.phone.as_str(), timing.start_ms, timing.end_ms)
                })
                .collect();
            assert_eq!(observed, [("k", 0, 100), ("æ", 100, 200), ("t", 200, 300)]);
            check_phon_bindings(turn, 1);
        }
    }
}

fn check_pho_rows(file: &ValidChatFile) {
    let turn = file.utterances().nth(1).expect("the authored PHO turn");
    let Some(NativePairing::Computed(pairing)) = turn.pho_pairing() else {
        panic!("the authored %pho must produce rows");
    };
    let mut expected = [("‹A›", "a"), ("B", "b"), ("C", "c")].into_iter();
    let ControlFlow::Continue(()) = pairing.try_visit_rows(&mut |row| {
        let PositionalRow::Matched(main, item) = row else {
            panic!("each authored PHO position has an item");
        };
        let (source, target) = expected.next().expect("one authored PHO pair");
        assert_eq!(main.alignment_text().to_chat_string(), source);
        assert_eq!(item.to_chat_string(), target);
        ControlFlow::<std::convert::Infallible>::Continue(())
    });
    assert!(
        expected.next().is_none(),
        "every authored PHO pair is visited"
    );
}

fn check_sin_rows(file: &ValidChatFile) {
    let turn = file.utterances().next().expect("the authored SIN turn");
    let Some(NativePairing::Computed(pairing)) = turn.sin_pairing() else {
        panic!("the authored %sin must produce rows");
    };
    let mut expected = [
        ("0", "g:toy:dpoint"),
        ("foo", "b"),
        ("0", "〔c d〕"),
        ("〔bar baz〕", "e"),
    ]
    .into_iter();
    let ControlFlow::Continue(()) = pairing.try_visit_rows(&mut |row| {
        let PositionalRow::Matched(main, item) = row else {
            panic!("each authored SIN position has an item");
        };
        let (source, target) = expected.next().expect("one authored SIN pair");
        assert_eq!(main.alignment_text().to_chat_string(), source);
        assert_eq!(item.to_chat_string(), target);
        ControlFlow::<std::convert::Infallible>::Continue(())
    });
    assert!(
        expected.next().is_none(),
        "every authored SIN pair is visited"
    );
}

fn check_clitic_dependencies(file: &ValidChatFile) {
    const FIRST: &[&str] = &["1|2|NSUBJ", "2|0|ROOT", "3|2|XCOMP", "4|2|PUNCT"];
    const SECOND: &[&str] = &["1|4|NSUBJ", "2|3|AUX", "3|4|AUX", "4|0|ROOT", "5|4|PUNCT"];
    let expected_turns = [
        (
            FIRST,
            &[("she'll", "she"), ("sing", "sing")][..],
            &[Some(0), Some(0), Some(1), None][..],
            "will",
            None,
            &[(0, "NSUBJ"), (2, "XCOMP"), (3, "PUNCT")][..],
        ),
        (
            SECOND,
            &[("we've", "we"), ("been", "be"), ("waiting", "wait")][..],
            &[Some(0), Some(0), Some(1), Some(2), None][..],
            "have",
            Some("be"),
            &[][..],
        ),
    ];
    let mut turns = file.utterances();
    for (
        expected_edges,
        expected_tokens,
        expected_hosts,
        expected_clitic,
        expected_head,
        expected_dependents,
    ) in expected_turns
    {
        let turn = turns.next().expect("the authored clitic turn");
        let mor = turn.mor_pairing().expect("native main/MOR pairing");
        let mut tokens = Vec::new();
        mor.visit_rows(&mut |row| {
            let MorPairingRow::Matched { main, morphology } = row else {
                panic!("each authored main token has an item");
            };
            assert_eq!(morphology.index().as_usize(), tokens.len());
            tokens.push((main.token_text(), morphology.item().main.lemma.as_str()));
        });
        assert_eq!(tokens, expected_tokens);

        let gra = turn
            .gra_pairing()
            .expect("native pairing for the authored clitic tiers");
        let neighborhood = gra
            .neighborhood(GraIndex::new(1))
            .expect("post-clitic relation");
        assert_eq!(neighborhood.source().chunk().lemma(), Some(expected_clitic));
        let head = match neighborhood.head() {
            GraNeighborhoodHead::Root => None,
            GraNeighborhoodHead::Chunk(chunk) => Some(chunk.chunk().lemma().expect("word head")),
            GraNeighborhoodHead::Unresolved(_) => {
                panic!("authored post-clitic has a resolved head")
            }
        };
        assert_eq!(head, expected_head);
        let dependents = neighborhood.dependents().iter().map(|dependent| {
            (
                dependent.chunk().index().as_usize(),
                dependent.relation().as_str(),
            )
        });
        assert!(dependents.eq(expected_dependents.iter().copied()));

        let table = gra.into_table();
        let rows = table.rows();
        assert_eq!(rows.len(), expected_edges.len());
        for (index, (row, (host, expected))) in rows
            .zip(expected_hosts.iter().zip(expected_edges))
            .enumerate()
        {
            let source = row.source_position().expect("actual MOR chunk");
            assert_eq!(source.index(), MorChunkIndex::new(index));
            assert_eq!(source.host(), host.map(MorItemIndex::new));
            assert_eq!(row.relation_index(), Some(GraIndex::new(index)));
            assert_eq!(
                row.relation()
                    .expect("actual GRA relation")
                    .to_chat_string(),
                *expected
            );
        }
        let graph = turn
            .gra_pairing()
            .expect("native pairing for the authored clitic tiers")
            .into_dependencies()
            .expect("complete clitic graph");
        let edges = graph
            .edges()
            .iter()
            .map(|edge| format!("{}|{}|{}", edge.source(), edge.target(), edge.relation()));
        assert!(edges.eq(expected_edges.iter().copied()));
    }
    assert!(turns.next().is_none());
}

#[derive(Clone, Copy, Debug)]
enum CompleteTurnClaim {
    CaOmissions(&'static [&'static str]),
    StandardShortening,
}

impl CompleteTurnClaim {
    fn for_fixture(path: &std::path::Path) -> Option<Self> {
        match path.file_name()?.to_str()? {
            "complete-utterance-with-ca-timing.cha" => Some(Self::CaOmissions(&["pues"])),
            "complete-utterance-with-nested-ca-omission.cha" => {
                Some(Self::CaOmissions(&["already", "soon"]))
            }
            "complete-utterance-with-shortening.cha" => Some(Self::StandardShortening),
            _ => None,
        }
    }
}

fn check_complete_utterance(
    parser: &impl ChatParser,
    source: &str,
    expected: &Utterance,
    claim: CompleteTurnClaim,
) {
    let origin = 37;
    let errors = ErrorCollector::new();
    let outcome = parser.parse_utterance(source, origin, &errors);
    let errors = errors.into_vec();
    assert!(errors.is_empty(), "{}: {errors:?}", parser.parser_name());
    let ParseOutcome::Parsed(actual) = outcome else {
        panic!("{} refused the complete utterance", parser.parser_name());
    };
    assert!(
        actual.semantic_eq(expected),
        "{} changed the turn or its dependent tier",
        parser.parser_name()
    );
    match claim {
        CompleteTurnClaim::CaOmissions(expected) => {
            let mut omissions = Vec::new();
            walk_words(&actual.main.content.content, None, &mut |item| {
                if let WordItem::Word(word) = item
                    && matches!(word.category(), Some(WordCategory::CAOmission))
                {
                    omissions.push(word.cleaned_text());
                }
            });
            assert_eq!(omissions, expected, "{} omissions", parser.parser_name());
        }
        CompleteTurnClaim::StandardShortening => assert!(
            actual.main.content.content.iter().any(|item| {
                if let UtteranceContent::Word(word) = item {
                    word.raw_text() == "(re)member"
                        && word.category().is_none()
                        && word
                            .content()
                            .iter()
                            .any(|item| matches!(item, WordContent::Shortening(_)))
                } else {
                    false
                }
            }),
            "{} missed the ordinary shortening",
            parser.parser_name()
        ),
    }
    let start = actual
        .main
        .location
        .span()
        .expect("located main tier")
        .start();
    assert_eq!(
        start,
        origin + source.find("*CHI:").expect("authored main tier")
    );
}

fn check_phon_bindings(utterance: AlignedUtterance<'_>, words: usize) {
    let alignments = utterance.alignments();
    let phon = &alignments.phon;
    assert!(phon.is_error_free(), "the authored positions are complete");
    let model = phon
        .modsyl
        .as_ref()
        .and_then(PhonAlignmentOutcome::aligned)
        .expect("%modsyl bound");
    let actual = phon
        .phosyl
        .as_ref()
        .and_then(PhonAlignmentOutcome::aligned)
        .expect("%phosyl bound");
    let paired = phon
        .phoaln
        .as_ref()
        .and_then(PhonAlignmentOutcome::aligned)
        .expect("%phoaln bound");
    for (position, row) in paired.rows().enumerate() {
        let word = SylWordIndex::new(position);
        let model_source = model.source_of(word);
        let actual_source = actual.source_of(word);
        assert_eq!(model_source, Some(ModItemIndex::new(position)));
        assert_eq!(actual_source, Some(PhoItemIndex::new(position)));
        assert_eq!(row.model(), model_source);
        assert_eq!(row.actual(), actual_source);
    }
    assert_eq!(paired.words(), words, "each authored word has a binding");
}

fn check_types_fields(files: [&ChatFile; 3], written: [&str; 2], expected: [&str; 3]) {
    for file in files {
        let fields = file
            .headers()
            .find_map(|header| {
                if let Header::Types(fields) = header {
                    Some(fields)
                } else {
                    None
                }
            })
            .expect("authored Types header");
        assert_eq!(
            [
                fields.design.to_string(),
                fields.activity.to_string(),
                fields.group.to_string(),
            ],
            expected
        );
    }
    let payload = expected.join(", ");
    for output in written {
        assert_eq!(
            output
                .lines()
                .find_map(|line| line.strip_prefix("@Types:\t")),
            Some(payload.as_str())
        );
    }
}

fn check_mor_tag_positions(file: &ValidChatFile, source: &str) {
    let expected: [(&[&str], usize, &str); 3] = [
        (&["well", ",", "I", "think", "so"], 1, ","),
        (
            &[
                "it", "was", "lowering", "concrete", "girders", "off", "a", "lorry", "„", "wasn't",
                "it",
            ],
            8,
            "„",
        ),
        (
            &[
                "it", "was", "lowering", "concrete", "girders", "off", "a", "lorry", "‡", "wasn't",
                "it",
            ],
            8,
            "‡",
        ),
    ];
    for (utterance, (morphology, tag_index, glyph)) in file.utterances().zip(expected) {
        let content = &utterance.main.content.content;
        let mut tokens = Vec::new();
        let mut tags = Vec::new();
        visit_mor_positions(content, &mut |position| {
            tokens.push(position.token_text());
            if let MorPositionPayload::Tag(tag) = position.payload() {
                let span = tag
                    .separator()
                    .location()
                    .span()
                    .expect("authored tag span");
                let written = source.get(span.to_range()).expect("tag in this source");
                tags.push((position.index().as_usize(), written));
            }
        });
        assert_eq!(tokens, morphology);
        assert_eq!(tags, [(tag_index, glyph)]);
        let lexical: Vec<_> = morphology
            .iter()
            .copied()
            .filter(|text| *text != glyph)
            .collect();
        for domain in [PositionalDomain::Pho, PositionalDomain::Sin] {
            let positions = collect_tier_items(content, domain);
            let words: Vec<_> = positions
                .iter()
                .map(|position| position.text.as_str())
                .collect();
            assert_eq!(words, lexical);
        }
        assert_eq!(
            utterance.main.wor_projection().slot_count().get(),
            lexical.len()
        );
    }
}

fn validated(
    parser: &impl ChatParser,
    source: &str,
    name: TranscriptName<'_>,
    rules: RuleSelection,
) -> talkbank_model::ErrorFreeChatFile<ValidChatFile> {
    let admitted = SourceParseAttempt::parse(parser, source)
        .admit()
        .unwrap_or_else(|failure| panic!("{} refused {name:?}: {failure:?}", parser.parser_name()));
    assert!(
        admitted.warnings().is_empty(),
        "{} parse warnings for {name:?}: {:?}",
        parser.parser_name(),
        admitted.warnings()
    );
    admitted
        .align()
        .validated(rules, &NullErrorSink, name)
        .unwrap_or_else(|failure| {
            panic!(
                "{} validation refused {name:?}: {:?}",
                parser.parser_name(),
                failure.diagnostics()
            )
        })
}

struct Roundtripped<'a> {
    original: &'a ValidChatFile,
    chat: String,
}

fn check_chat<'a>(
    original: &'a ValidChatFile,
    parser: &impl ChatParser,
    name: TranscriptName<'_>,
) -> Roundtripped<'a> {
    let source = original.to_chat_string();
    let restored = validated(parser, &source, name, original.rules());
    assert!(
        original
            .document()
            .semantic_eq(restored.validation().document()),
        "{} CHAT output changed the model for {name:?}",
        parser.parser_name()
    );
    Roundtripped {
        original,
        chat: source,
    }
}

/// Guards: Both quotation orders and both completion linkers survive strict validation,
///   exact CHAT rendering, and semantic JSON reimport under the same selection.
///   A default-valid authored interruption defect is refused by strict JSON import.
/// Kind: transcript
/// Not a type: The model ties observations to actual turns. The authored interjections
///   and comment still determine whether quotation relationships bind and a resumed
///   interruption issues its next token. Emitted CHAT and JSON cross independent readers.
///   The default-only control must actually be rejected by the strict policy carried into import.
/// State: The committed conversation is read-only. Parser instances, models and wire
///   strings live in the test. Schema validation shares the immutable bundled schema.
/// Concurrency: No external state or process mutations.
#[test]
fn strict_linker_conversation_roundtrips() {
    let source =
        include_str!("../../../../corpus/reference/content/strict-linker-conversation.cha");
    let rules = RuleSelection::new().with_strict_linkers();
    let name = TranscriptName::Anonymous;
    let parser = TreeSitterParser::new().expect("Tree-sitter");
    let tree = validated(&parser, source, name, rules);
    assert_eq!(check_chat(tree.validation(), &parser, name).chat, source);

    let re2c = Re2cParser::new();
    let native = validated(&re2c, source, name, rules);
    assert_eq!(check_chat(native.validation(), &re2c, name).chat, source);

    let json = talkbank_transform::to_json(tree.validation(), JsonLayout::Compact)
        .expect("serialize the strict transcript");
    talkbank_transform::validate_json_string(&json).expect("published transcript schema");
    let restored = ValidChatFile::from_json_with_rules(&json, name, rules)
        .expect("import under strict linker rules");
    assert!(tree.semantic_eq(restored.document()));
    assert_eq!(restored.to_chat_string(), source);

    let source = include_str!(
        "../../../../spec/rules/E352/a-self-completion-after-a-complete-utterance.cha"
    );
    let default_only = validated(&parser, source, name, RuleSelection::new());
    let json = talkbank_transform::to_json(default_only.validation(), JsonLayout::Compact)
        .expect("the default policy admits the authored witness");
    assert!(matches!(
        ValidChatFile::from_json_with_rules(&json, name, rules),
        Err(talkbank_model::validation::JsonImportRefusal::Rejected(failure))
            if failure.diagnostics().iter().any(|finding|
                finding.code == talkbank_model::ErrorCode::SelfCompletionWithoutInterruption)
    ));
}
