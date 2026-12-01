//! Complete successful transcript journeys over the authored reference corpus.

#![allow(clippy::expect_used, clippy::panic)]

use std::path::PathBuf;

use rstest::rstest;
use talkbank_model::alignment::helpers::{WordItem, walk_words};
use talkbank_model::alignment::{
    GraIndex, ModItemIndex, MorItemIndex, PhoItemIndex, PhonAlignmentOutcome, SylWordIndex,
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
///   supplied `xxx` to its producing position through both serializers. The spelling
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
///   The clitic control checks exact dependency endpoints, the first
///   relation for each morphology item, and the post-clitic's original
///   word and host on both native models and JSON import.
///   The shortcut control checks exact ordered assignments and their separate
///   word, span and baseline provenance through analysis and JSON.
///   The Types controls preserve long and leading-zero labels in each field
///   through the public display readers and complete CHAT and JSON journeys.
///   The ordered annotation control checks the display order and exact
///   source owners of annotations and retrace markers on both backends.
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
///   geometry come from authored pairs.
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
///   Shortcut evidence is scoped to one utterance. The authored precode and
///   marked words still decide its actual baseline, alternate and wire rows.
///   The Types atom admits one lexical shape, while both parsers and the
///   validating JSON import must preserve the authored labels in their roles.
///   Scope types carry annotations but cannot establish where the parser
///   located their actual spellings or the retrace marker.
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
                    .expect("two-word Phon control"),
                2,
            );
        }
    }

    if path.ends_with("tiers/phon-interleaved-turns.cha") {
        for file in [tree.validation(), native.validation(), &restored] {
            let mut turns = file.aligned_utterances();
            let [Some(before), Some(middle), Some(after), None] =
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
            let turn = file.aligned_utterances().next().expect("timed Phon turn");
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

fn check_clitic_dependencies(file: &ValidChatFile) {
    const FIRST: &[&str] = &["1|2|NSUBJ", "2|0|ROOT", "3|2|XCOMP", "4|2|PUNCT"];
    const SECOND: &[&str] = &["1|4|NSUBJ", "2|3|AUX", "3|4|AUX", "4|0|ROOT", "5|4|PUNCT"];
    let expected_turns: [(&[&str], &[&str], &str); 2] = [
        (FIRST, &[FIRST[0], FIRST[2]], "will"),
        (SECOND, &[SECOND[0], SECOND[2], SECOND[3]], "have"),
    ];
    let mut turns = file.aligned_utterances();
    for (expected_edges, expected_hosts, expected_clitic) in expected_turns {
        let pairing = turns
            .next()
            .expect("the authored clitic turn")
            .utterance()
            .gra_pairing()
            .expect("native pairing for the authored clitic tiers");
        let clitic = pairing
            .source_of(GraIndex::new(1))
            .expect("the second relation belongs to the first post-clitic");
        assert_eq!(clitic.chunk().lemma(), Some(expected_clitic));
        assert_eq!(clitic.host(), Some(MorItemIndex::new(0)));
        for (item, expected) in expected_hosts.iter().enumerate() {
            let relation = pairing
                .relation_for_host(MorItemIndex::new(item))
                .expect("each morphology host has a relation for its first chunk");
            assert_eq!(relation.to_chat_string(), *expected);
        }
        assert!(
            pairing
                .relation_for_host(MorItemIndex::new(expected_hosts.len()))
                .is_none(),
            "the terminator has a dependency edge but no morphology host"
        );
        let graph = pairing.into_dependencies().expect("complete clitic graph");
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
