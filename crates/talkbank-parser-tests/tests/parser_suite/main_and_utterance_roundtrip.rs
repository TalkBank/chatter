//! Whole-file and fragment agreement with the originating typed CHAT options.
use super::observation::CleanFragment;
use talkbank_model::ChatParser;
use talkbank_model::model::SemanticEq;
use talkbank_model::{CompletedDiagnostics, ErrorCollector, FragmentSemanticContext, ParseOutcome};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::chat_corpus::ChatCorpus;
use talkbank_parser_tests::test_error::TestError;

// Test concurrency parser-suite-main-and-utterance-roundtrip-isolation: shared immutable fixture
// admission uses OnceLock; each contextual observation has its own parser result, semantic context
// and findings.

// Test state parser-suite-main-and-utterance-roundtrip-state: immutable canonical reference files
// for whole-file controls; literal fragment bytes and local native parser for the CA policy pair.

/// Guards: Every reference main tier preserves its originating typed context
/// Kind: contract
/// Not a type: ChatFixture retains its exact source and a shared CleanTreeSitterFixture, which
///   privately admits zero native findings. Consumers borrow headers and tiers from that owner;
///   CleanFragment admits each distinct fragment operation with its own complete findings.
///   Main-tier context is derived from the originating file's typed options instead of raw text or
///   a skip flag. Actual source turns in all 167 files, including the 21 formerly skipped
///   option-bearing files, must retain their semantic content through contextual fragment parsing.
/// State: [parser-suite-main-and-utterance-roundtrip-state]
/// Concurrency: [parser-suite-main-and-utterance-roundtrip-isolation]
#[test]
fn reference_main_tiers_roundtrip_for_every_parser() -> Result<(), TestError> {
    let parser = TreeSitterParser::new()?;
    let corpus = ChatCorpus::reference()?;
    let mut turns = 0;
    for fixture in corpus.fixtures() {
        let file = fixture
            .parsed_tree_sitter(&parser)
            .expect("admitted reference");
        let context = FragmentSemanticContext::from_flags(file.option_flags());
        for utterance in file.utterances() {
            let source = utterance.main.to_chat();
            let observed = CleanFragment::observe(&source, |text, errors| {
                parser.parse_main_tier_with_context(text, 0, &context, errors)
            })?;
            assert!(
                utterance.main.semantic_eq(observed.value()),
                "{}: {source}",
                fixture.path().display()
            );
            turns += 1;
        }
    }
    assert!(turns > 0, "reference population contains actual turns");
    eprintln!("contextual reference main tiers: {turns}");
    Ok(())
}

/// Guards: Reference utterances preserve complete payload through fragment parsing
/// Kind: contract
/// Not a type: ChatFixture retains its exact source and a shared CleanTreeSitterFixture, which
///   privately admits zero native findings. Consumers borrow headers and tiers from that owner;
///   CleanFragment admits each distinct fragment operation with its own complete findings.
///   Main-tier context is derived from the originating file's typed options instead of raw text or
///   a skip flag. The five named reference files exercise actual main, dependent, timing and
///   interstitial-header associations in the public utterance API.
/// State: [parser-suite-main-and-utterance-roundtrip-state]
/// Concurrency: [parser-suite-main-and-utterance-roundtrip-isolation]
#[test]
fn reference_utterances_roundtrip_for_every_parser() -> Result<(), TestError> {
    let parser = TreeSitterParser::new()?;
    let corpus = ChatCorpus::reference()?;
    for relative in [
        "core/basic-conversation.cha",
        "core/headers-comments.cha",
        "content/media-bullets.cha",
        "tiers/multi-tier-utterance.cha",
        "tiers/mor-gra.cha",
    ] {
        let fixture = corpus
            .fixtures()
            .iter()
            .find(|fixture| fixture.path().ends_with(relative))
            .expect("registered utterance source");
        let file = fixture
            .parsed_tree_sitter(&parser)
            .expect("admitted reference");
        for utterance in file.utterances() {
            let source = utterance.to_chat();
            let observed = CleanFragment::observe(&source, |text, errors| {
                parser.parse_utterance(text, 0, errors)
            })?;
            assert!(
                utterance.semantic_eq(observed.value()),
                "{}: {source}",
                fixture.path().display()
            );
        }
    }
    Ok(())
}

/// Guards: CA omission bytes require context at the fragment boundary
/// Kind: policy
/// Not a type: ChatFixture retains its exact source and a shared CleanTreeSitterFixture, which
///   privately admits zero native findings. Consumers borrow headers and tiers from that owner;
///   CleanFragment admits each distinct fragment operation with its own complete findings.
///   Main-tier context is derived from the originating file's typed options instead of raw text or
///   a skip flag. The concrete parenthesized-word input must refuse context-free interpretation and
///   report an ordinary completed finding.
/// State: [parser-suite-main-and-utterance-roundtrip-state]
/// Concurrency: [parser-suite-main-and-utterance-roundtrip-isolation]
#[test]
fn main_tier_ca_omission_requires_file_context_for_every_parser() -> Result<(), TestError> {
    let input = "*CHI:\t(word) .";
    let parser = TreeSitterParser::new()?;
    let errors = ErrorCollector::new();
    let parsed = parser.parse_main_tier(input, 0, &errors);
    let completed = CompletedDiagnostics::admit(errors.into_vec()).expect("CA producer completed");
    assert!(
        matches!(parsed, ParseOutcome::Rejected),
        "CA shorthand needs context"
    );
    assert!(
        !completed.diagnostics().is_empty(),
        "context refusal reports an ordinary finding"
    );

    let context =
        FragmentSemanticContext::for_mode(talkbank_model::validation::ConversationMode::Ca);
    let admitted = CleanFragment::observe(input, |source, errors| {
        parser.parse_main_tier_with_context(source, 0, &context, errors)
    })?;
    assert_eq!(admitted.value().to_chat(), admitted.source());
    Ok(())
}
