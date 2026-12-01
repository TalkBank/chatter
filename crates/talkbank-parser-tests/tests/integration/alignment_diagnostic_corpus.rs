//! Canonical grouped alignment policy and user-facing mismatch presentation.

use talkbank_model::ErrorCode;
use talkbank_model::alignment::helpers::{PositionalDomain, collect_tier_items, visit_pho_words};
use talkbank_model::model::{TranscriptName, WriteChat};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::repo_paths::{spec_example, workspace_root};
use talkbank_parser_tests::test_error::strict_parse;

// Test state recovery-json-inputs: immutable authored specification or curated reference bytes
// supply the actual inputs. Each test owns native parser handles source captures any required
// editable tier copies and real serde buffers. Native and wire construction findings are
// intrinsically admitted. Source files are read-only; no process network live clock or ambient
// mutable environment is required.

// Test concurrency recovery-json-isolation: source populations are immutable. Canonical native
// admission uses its existing OnceLock when applicable. Each test owns its observations
// construction attempts and temporary editable copies.

/// Guards: Both parsers preserve authored clitic dependency endpoints on rejection. A head beyond the
///   matched prefix can name a real chunk, while the first head beyond the inventory refuses
///   projection. An unpaired extra relation contributes no edge. All count mismatches fail E720.
/// Kind: transcript
/// Not a type: Computed row admission binds a matched prefix to its source inventory. The
///   actual available chunks and first bad head come from the authored tiers, and graph
///   availability cannot establish transcript validity. Both producers must preserve the
///   declared endpoints and the distinction between these two outcomes.
/// State: [recovery-json-inputs]
/// Concurrency: [recovery-json-isolation]
#[test]
fn rejected_gra_heads_distinguish_projection_from_validation() {
    use talkbank_model::alignment::{GraDependencies, GraDependencyError};
    use talkbank_model::{ChatParser, NullErrorSink, ParseProduct, RuleSelection};

    const SHORT: &str =
        include_str!("../../../../spec/rules/E720/clitic-two-relations-missing.cha");
    const OUTSIDE: &str = include_str!("../../../../spec/rules/E720/short-tier-with-bad-heads.cha");
    const EXTRA: &str = include_str!("../../../../spec/rules/E720/clitic-relation-extra.cha");
    const FIRST_TURN: &[&str] = &["1|2|NSUBJ", "2|0|ROOT", "3|2|XCOMP", "4|2|PUNCT"];

    fn edge_spelling(graph: &GraDependencies<'_>) -> Vec<String> {
        graph
            .edges()
            .iter()
            .map(|edge| format!("{}|{}|{}", edge.source(), edge.target(), edge.relation()))
            .collect()
    }

    fn check(parser: &impl ChatParser) {
        let observe = |source| {
            strict_parse(ParseProduct::parse(parser, source))
                .unwrap_or_else(|error| panic!("{}: {error}", parser.parser_name()))
                .align()
                .observe_validation(
                    RuleSelection::new(),
                    &NullErrorSink,
                    TranscriptName::Anonymous,
                )
        };

        for (source, expected_edges) in [
            (SHORT, Some(&["1|4|NSUBJ", "2|1|AUX", "3|4|DET"][..])),
            (EXTRA, Some(FIRST_TURN)),
            (OUTSIDE, None),
        ] {
            let rejected = observe(source);
            rejected
                .validation_result()
                .expect_err("the authored mismatch rejects the document");
            let turn = rejected
                .utterances()
                .next()
                .expect("authored mismatch turn");
            let pairing = turn.gra_pairing().expect("computed tier pairing");
            let projected = pairing.into_dependencies();
            match expected_edges {
                Some(expected) => {
                    let graph = projected.expect("matched prefix projects");
                    assert_eq!(edge_spelling(&graph), expected);
                }
                None => assert!(matches!(
                    projected,
                    Err(GraDependencyError::InvalidHeadIndex {
                        head: 8,
                        chunk_index: 7,
                    })
                )),
            }
        }
    }

    check(&TreeSitterParser::new().expect("Tree-sitter parser"));
    check(&talkbank_parser_re2c::Re2cParser::new());
}

/// Authored insertion/deletion specs retain the matching prefix and the
/// unmatched side; JSON must preserve the same domain-indexed rows.
/// Guards: Morphology insertion and deletion retain exact domain-indexed gaps and wire observations
/// Kind: wire
/// Not a type: Private producer and wire admission retain immutable rows and counts.
///   E705/E706 bytes still determine the ordered rows, the unplaced finding and the
///   serialized positional gap. Imported
///   rows preserve the external observations without conferring native provenance.
/// State: [recovery-json-inputs]
/// Concurrency: [recovery-json-isolation]
#[test]
fn morphology_count_specs_preserve_unmatched_positions() {
    use talkbank_model::alignment::{MainWordIndex, MorItemIndex, align_main_to_mor};

    let parser = TreeSitterParser::new().expect("parser");
    for (spec, expected_main, expected_mor, code) in [
        (
            "rules/E705/one-mor-item-missing.cha",
            3,
            2,
            ErrorCode::MorCountMismatchTooFew,
        ),
        (
            "rules/E706/one-mor-item-extra.cha",
            2,
            3,
            ErrorCode::MorCountMismatchTooMany,
        ),
    ] {
        let source = spec_example(spec);
        let file = strict_parse(parser.parse_chat_file(&source)).expect("spec syntax parses");
        let utterance = file.utterances().next().expect("spec utterance");
        let mor = utterance.mor_tier().expect("authored morphology tier");
        let alignment = align_main_to_mor(&utterance.main, mor);
        let [finding] = alignment.errors() else {
            panic!("{} must produce one morphology count finding", spec);
        };
        assert_eq!(finding.code, code);
        assert!(finding.context.is_none());
        let pairs = alignment
            .pairs()
            .map(|pair| (pair.source_index, pair.target_index));
        let expected = (0..3).map(|index| {
            (
                (index < expected_main).then(|| MainWordIndex::new(index)),
                (index < expected_mor).then(|| MorItemIndex::new(index)),
            )
        });
        assert!(
            pairs.eq(expected),
            "{spec}: exact rows with a one-sided gap"
        );
        let wire = serde_json::to_vec(&alignment).expect("alignment output");
        let restored: talkbank_model::alignment::MorAlignment =
            serde_json::from_slice(&wire).expect("alignment input");
        assert_eq!(
            restored, alignment,
            "{spec}: rows and findings survive JSON"
        );
    }
}

/// Position labels are a presentation contract, not another alignment counter.
/// The domain type and its existing traversal retain ownership of inclusion.
/// Guards: grouped source items retain atomic mismatch positions.
/// Kind: wire
/// Not a type: Canonical typed position producers retain atomic membership and borrowed source
///   geometry. The authored E714/E718 bytes still determine the exact grouped labels, word slots,
///   mismatch findings and wire rows. Editor selection consumes those positions directly, so this
///   contract retains whole-domain expectations after retiring the obsolete top-level prefix API.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn grouped_specs_retain_atomic_positions_in_mismatch_diagnostics() {
    use talkbank_model::alignment::helpers::collect_tier_items;
    use talkbank_model::alignment::{align_main_to_pho, align_main_to_sin};
    /// What each example's dependent tier holds against its main tier.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Grouped {
        /// One tier item per main-tier position: the valid control.
        Matched,
        /// One position's item deleted: exactly one too-few diagnostic.
        OneMissing,
    }
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Subject {
        Phonetic,
        Sign,
    }
    let parser = TreeSitterParser::new().expect("parser");
    let phonetic = [
        ("non", None),
        ("‹il y a›", Some("phonological group")),
        ("(.)", Some("pause")),
        ("pas", None),
    ];
    let sign = [
        ("0", Some("action")),
        ("foo", None),
        ("0 [=! nods]", Some("action")),
        ("〔bar baz〕", Some("sign group")),
    ];
    // Each domain's two grouped examples: one whose counts match and one
    // with a position missing, so both diagnostics' previews are read.
    for (examples, subject, code, tier, expected) in [
        (
            [
                (
                    "rules/E714/group-and-pause-one-position-each.cha",
                    Grouped::Matched,
                ),
                (
                    "rules/E714/group-with-a-word-missing.cha",
                    Grouped::OneMissing,
                ),
            ],
            Subject::Phonetic,
            ErrorCode::PhoCountMismatchTooFew,
            "%pho",
            phonetic.as_slice(),
        ),
        (
            [
                ("rules/E718/actions-and-sign-group.cha", Grouped::Matched),
                (
                    "rules/E718/actions-and-sign-group-one-missing.cha",
                    Grouped::OneMissing,
                ),
            ],
            Subject::Sign,
            ErrorCode::SinCountMismatchTooFew,
            "%sin",
            sign.as_slice(),
        ),
    ] {
        for (example, grouped) in examples {
            let source = spec_example(example);
            let file = strict_parse(parser.parse_chat_file(&source)).expect("clean grouped syntax");
            let utterance = file.utterances().next().expect("spec utterance");
            let (domain, clean, mor_count) = match subject {
                Subject::Phonetic => {
                    let tier = utterance
                        .phonology_tier::<talkbank_model::alignment::PhoSource>()
                        .expect("phonology");
                    let alignment = align_main_to_pho(&utterance.main, tier);
                    (PositionalDomain::Pho, alignment.is_error_free(), 5)
                }
                Subject::Sign => {
                    let tier = utterance.sin_tier().expect("sign tier");
                    let alignment = align_main_to_sin(&utterance.main, tier);
                    (PositionalDomain::Sin, alignment.is_error_free(), 3)
                }
            };
            assert_eq!(clean, grouped == Grouped::Matched);
            let positions = collect_tier_items(&utterance.main.content.content, domain);
            let rendered: Vec<_> = positions
                .iter()
                .map(|item| (item.text.as_str(), item.description.as_deref()))
                .collect();
            assert_eq!(
                rendered, expected,
                "{example}: authored domain presentation"
            );
            // Domain position producers retain atomic PHO/SIN groups while MOR expands them.
            let content = &utterance.main.content.content;
            assert_eq!(utterance.mor_alignable_word_count().get(), mor_count);
            if subject == Subject::Phonetic {
                let mut words = Vec::new();
                visit_pho_words(content, &mut |position| {
                    words.push((position.index(), position.word().to_chat_string()));
                });
                let expected_words: Vec<_> =
                    [(0, "non"), (1, "il"), (1, "y"), (1, "a"), (3, "pas")]
                        .into_iter()
                        .map(|(index, word)| {
                            (
                                talkbank_model::alignment::MainWordIndex::new(index),
                                word.to_owned(),
                            )
                        })
                        .collect();
                assert_eq!(
                    words, expected_words,
                    "group words share a position; a pause has no word"
                );
            }
            let file = file.align().observe_validation(
                talkbank_model::RuleSelection::new(),
                &talkbank_model::NullErrorSink,
                TranscriptName::Anonymous,
            );
            let findings = file.validation_diagnostics();
            if grouped == Grouped::Matched {
                assert!(
                    findings.is_empty(),
                    "{example}: valid control: {findings:?}"
                );
            } else {
                assert_eq!(
                    findings.len(),
                    1,
                    "{example}: one-token deletion: {findings:?}"
                );
                assert_eq!(findings[0].code, code);
                let message = &findings[0].message;
                assert!(
                    message.starts_with(&format!(
                        "Main tier has 4 alignable items, but {tier} tier has 3 items",
                    )),
                    "{message}"
                );
                for (text, _) in expected {
                    assert!(message.contains(text), "{text}: {message}");
                }
                assert!(
                    message.contains('⊖'),
                    "missing target remains visible: {message}"
                );
            }
        }
    }
}

/// Guards: The authored action-only turn contributes zero MOR positions.
/// Kind: policy
/// Not a type: Main-tier morphology positions retain their domain and source. The authored
///   zero action and its annotation still determine whether that turn contributes a position.
/// State: [recovery-json-inputs]
/// Concurrency: [recovery-json-isolation]
#[test]
fn reference_action_only_turn_has_no_morphology_positions() {
    let parser = TreeSitterParser::new().expect("parser");
    let corpus =
        talkbank_parser_tests::chat_corpus::ChatCorpus::reference().expect("reference corpus");
    let path = workspace_root().join("corpus/reference/content/words-special-forms.cha");
    let fixture = corpus.fixture(&path).expect("reference special forms");
    let file = fixture
        .parsed_tree_sitter(&parser)
        .expect("reference parses");
    let utterance = file
        .utterances()
        .next()
        .expect("action-only reference turn");
    assert!(utterance.mor_alignable_word_count().is_zero());
}

/// Tag separators, including commas, occupy morphology positions without
/// becoming lexical words. Utterance terminators are not item positions.
/// Guards: Actual commas and tag markers occupy MOR positions without creating lexical phone or
///   sign words
/// Kind: policy
/// Not a type: Typed indices prevent cross-tier use. The three authored turns still decide
///   which commas and tags occupy a MOR position without a lexical word, and whether the
///   phonetic and sign projections skip those positions.
/// State: [recovery-json-inputs]
/// Concurrency: [recovery-json-isolation]
#[test]
fn reference_separators_preserve_domain_positions_without_inventing_words() {
    use talkbank_model::alignment::helpers::visit_mor_positions;

    let corpus =
        talkbank_parser_tests::chat_corpus::ChatCorpus::reference().expect("reference corpus");
    let path = workspace_root().join("corpus/reference/content/separators.cha");
    let fixture = corpus.fixture(&path).expect("separator reference");
    let parser = TreeSitterParser::new().expect("parser");
    let file = fixture
        .parsed_tree_sitter(&parser)
        .expect("reference parses");
    let expected = [
        vec!["well", ",", "I", "think", "so"],
        vec![
            "it", "was", "lowering", "concrete", "girders", "off", "a", "lorry", "„", "wasn't",
            "it",
        ],
        vec![
            "it", "was", "lowering", "concrete", "girders", "off", "a", "lorry", "‡", "wasn't",
            "it",
        ],
    ];
    let utterances: Vec<_> = file.utterances().collect();
    assert_eq!(utterances.len(), expected.len());
    for (utterance, expected) in utterances.into_iter().zip(expected) {
        let content = &utterance.main.content.content;
        let positions = collect_tier_items(content, PositionalDomain::Mor);
        assert_eq!(
            positions
                .iter()
                .map(|position| position.text.as_str())
                .collect::<Vec<_>>(),
            expected
        );
        assert!(
            positions
                .iter()
                .all(|position| position.description.is_none())
        );
        let mut visited = 0;
        visit_mor_positions(content, &mut |position| {
            assert_eq!(
                position.index(),
                talkbank_model::alignment::MainWordIndex::new(visited)
            );
            let spelling = expected[visited];
            if matches!(spelling, "," | "„" | "‡") {
                assert!(position.word().is_none(), "a tag position is not a Word");
            } else {
                assert_eq!(
                    position.word().expect("lexical position").to_chat_string(),
                    spelling
                );
            }
            visited += 1;
        });
        assert_eq!(visited, expected.len());
        let lexical: Vec<_> = expected
            .into_iter()
            .filter(|word| !matches!(*word, "," | "„" | "‡"))
            .collect();
        for domain in [PositionalDomain::Pho, PositionalDomain::Sin] {
            let positions = collect_tier_items(content, domain);
            assert_eq!(
                positions
                    .iter()
                    .map(|position| position.text.as_str())
                    .collect::<Vec<_>>(),
                lexical
            );
        }
    }
}

/// Guards: GRA alignment JSON retains ordered clitic rows, including missing sides, and
///   preserves the authored count finding after decoding and re-encoding.
/// Kind: wire
/// Not a type: Computed rows retain native source counts and head evidence. Decoded rows
///   keep only the supplied observations. The actual wire bytes still decide whether gaps,
///   locations and findings survive both directions.
/// State: [recovery-json-inputs]
/// Concurrency: [recovery-json-isolation]
#[test]
fn clitic_specs_preserve_alignment_gaps_through_public_views_and_json() {
    use talkbank_model::alignment::{GraAlignment, IndexPair, TierAlignmentResult};

    let parser = TreeSitterParser::new().expect("parser");
    for (source, common, tail) in [
        (
            include_str!("../../../../spec/rules/E720/clitic-control.cha"),
            5,
            None,
        ),
        (
            include_str!("../../../../spec/rules/E720/clitic-terminator-relation-missing.cha"),
            4,
            Some((Some(4), None)),
        ),
        (
            include_str!("../../../../spec/rules/E720/clitic-terminator-relation-doubled.cha"),
            5,
            Some((None, Some(5))),
        ),
    ] {
        let file = strict_parse(parser.parse_chat_file(source))
            .expect("spec syntax parses")
            .align();
        let utterance = file.utterances().next().expect("clitic utterance");
        let pairing = utterance.gra_pairing().expect("source-owned pairing");
        let alignment = pairing.alignment();
        let expected: Vec<_> = (0..common)
            .map(|index| (Some(index), Some(index)))
            .chain(tail)
            .collect();
        assert_eq!(
            TierAlignmentResult::pairs(alignment)
                .map(|pair| (pair.source(), pair.target()))
                .collect::<Vec<_>>(),
            expected,
        );
        let errors = alignment.errors();
        if tail.is_some() {
            let [error] = errors else {
                panic!("one count finding for a gap");
            };
            assert_eq!(error.code, ErrorCode::MorGraCountMismatch);
        } else {
            assert!(errors.is_empty());
        }
        let wire = serde_json::to_vec(alignment).expect("alignment JSON output");
        let restored: GraAlignment = serde_json::from_slice(&wire).expect("alignment JSON input");
        assert_eq!(&restored, alignment, "rows and findings survive JSON");
        assert_eq!(
            serde_json::to_vec(&restored).expect("explicit row output"),
            wire
        );
    }
}
