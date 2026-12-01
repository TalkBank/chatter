//! Original-source controls complement the retained standalone fixture decks.

use super::comparison::PairObservation;
use super::{ComparisonBatch, both_parsers, compare_parses};
use talkbank_model::alignment::helpers::{WordItem, walk_words};
use talkbank_model::model::DependentTier;
use talkbank_model::{ChatParser, FragmentSemanticContext};
use talkbank_parser_tests::chat_corpus::ChatCorpus;

enum TierApi {
    Mor,
    Gra,
}

// Test concurrency equivalence-tests-reference-fragments-isolation: each parser observation has
// its own collector; shared fixture models are immutable OnceLock admissions and the comparison
// pair owns both outcomes.

// Test state equivalence-tests-reference-fragments-state: immutable reference corpus and
// independently owned tree-sitter and re2c parsers. Real native decoding and lowering are the
// measured boundary.

/// Guards: Reference word morphology and relation slices preserve backend meaning
/// Kind: contract
/// Not a type: The immutable fixture cache lends admitted native models and typed option context.
///   `PairObservation` retains each real fragment result once, and original main-tier meaning
///   consumes an `ErrorFreeUtterance` capability without cloning a fake parse observation. The actual
///   3,100 word, 242 MOR and 224 GRA source witnesses must retain semantics and document offsets
///   through both native fragment entry points.
/// State: [equivalence-tests-reference-fragments-state]
/// Concurrency: [equivalence-tests-reference-fragments-isolation]
#[test]
fn reference_word_and_structured_tier_fragments_agree() -> Result<(), String> {
    let (ts, re2c) = both_parsers();
    let corpus = ChatCorpus::reference().map_err(|error| error.to_string())?;
    let mut batch = ComparisonBatch::default();
    let mut witnesses = [0usize; 3];
    for fixture in corpus.fixtures() {
        let file = fixture
            .parsed_tree_sitter(&ts)
            .map_err(|error| format!("{}: {error}", fixture.path().display()))?;
        let context = FragmentSemanticContext::from_flags(file.option_flags());
        for utterance in file.utterances() {
            walk_words(&utterance.main.content.content, None, &mut |item| {
                let word = match item {
                    WordItem::Word(word) => word,
                    WordItem::ReplacedWord(replaced) => &replaced.word,
                    WordItem::Separator(_) => return,
                };
                let word_span = word.location.span().expect("located");
                let origin = word_span.start();
                let input = fixture
                    .source()
                    .get(word_span.to_range())
                    .expect("admitted reference word source");
                batch.record(
                    format!("{} word {origin} {input:?}", fixture.path().display()),
                    compare_parses(
                        |errors| {
                            ChatParser::parse_word_with_context(
                                &ts, input, origin, &context, errors,
                            )
                        },
                        |errors| {
                            ChatParser::parse_word_with_context(
                                &re2c, input, origin, &context, errors,
                            )
                        },
                    ),
                );
                witnesses[0] += 1;
            });
            for entry in &utterance.dependent_tiers {
                let api = if matches!(&entry.tier, DependentTier::Mor(_)) {
                    TierApi::Mor
                } else if matches!(&entry.tier, DependentTier::Gra(_)) {
                    TierApi::Gra
                } else {
                    continue;
                };
                let span = entry.content_span().expect("reference tier content span");
                let origin = span.start();
                let input = fixture
                    .source()
                    .get(origin..span.end())
                    .expect("admitted reference tier source");
                let result = match api {
                    TierApi::Mor => {
                        witnesses[1] += 1;
                        compare_parses(
                            |errors| ChatParser::parse_mor_tier(&ts, input, origin, errors),
                            |errors| ChatParser::parse_mor_tier(&re2c, input, origin, errors),
                        )
                    }
                    TierApi::Gra => {
                        witnesses[2] += 1;
                        compare_parses(
                            |errors| ChatParser::parse_gra_tier(&ts, input, origin, errors),
                            |errors| ChatParser::parse_gra_tier(&re2c, input, origin, errors),
                        )
                    }
                };
                batch.record(
                    format!("{} tier {origin} {input:?}", fixture.path().display()),
                    result,
                );
            }
        }
    }
    eprintln!("reference word/MOR/GRA witnesses: {witnesses:?}");
    assert!(witnesses.iter().all(|count| *count > 0));
    batch.finish()
}

/// Every original main-tier slice must survive both public fragment adapters.
/// The checked corpus and comparison batch refuse missing input or partial success.
/// Guards: Original main-tier slices retain whole-document meaning through fragments
/// Kind: contract
/// Not a type: The immutable fixture cache lends admitted native models and typed option context.
///   `PairObservation` retains each real fragment result once, and original main-tier meaning
///   consumes an `ErrorFreeUtterance` capability without cloning a fake parse observation. The 852
///   actual reference main tiers include continuation and CA-context cases whose peer
///   agreement and admitted file meaning remain separate judgments.
/// State: [equivalence-tests-reference-fragments-state]
/// Concurrency: [equivalence-tests-reference-fragments-isolation]
#[test]
fn reference_original_main_tier_fragments_agree() -> Result<(), String> {
    let (ts, re2c) = both_parsers();
    let corpus = ChatCorpus::reference().map_err(|error| error.to_string())?;
    let mut batch = ComparisonBatch::default();
    let mut main_tiers = 0;
    let mut continuations = 0;
    let mut contextual = 0;
    for fixture in corpus.fixtures() {
        let file = fixture
            .parsed_tree_sitter(&ts)
            .map_err(|error| format!("{}: {error}", fixture.path().display()))?;
        let context = FragmentSemanticContext::from_flags(file.option_flags());
        for utterance in file.error_free_utterances() {
            let span = utterance
                .main
                .location
                .span()
                .expect("located reference main tier");
            let input = fixture
                .source()
                .get(span.to_range())
                .expect("original main-tier slice");
            let origin = span.start();
            let label = format!("{} main tier {origin}", fixture.path().display());
            let observations = PairObservation::observe(
                |errors| {
                    ChatParser::parse_main_tier_with_context(&ts, input, origin, &context, errors)
                },
                |errors| {
                    ChatParser::parse_main_tier_with_context(&re2c, input, origin, &context, errors)
                },
            );
            batch.record(
                format!("{label} fragment agreement"),
                observations.agreement(),
            );
            batch.record(
                format!("{label} original file meaning"),
                observations.original_meaning(utterance),
            );
            main_tiers += 1;
            continuations += usize::from(input.contains("\n\t"));
            contextual += usize::from(
                context.conversation_mode() == talkbank_model::validation::ConversationMode::Ca,
            );
        }
    }
    eprintln!(
        "original main tiers: {main_tiers}; continuations: {continuations}; contextual: {contextual}"
    );
    assert!(
        continuations > 0 && contextual > 0,
        "reference boundary witnesses remain present"
    );
    batch.finish()
}
