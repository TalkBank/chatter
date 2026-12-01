//! Counting classification must not remove authored MOR/GRA chunks.

use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::repo_paths::workspace_root;

/// Guards: Punctuation classification retains actual MOR clitic and GRA chunk positions
/// Kind: policy
/// Not a type: Canonical ChatFixture retains its actual source and completed clean native parse.
///   Existing morphology chunks and domain-specific graph indices distinguish lexical counting from
///   retained dependency positions. The test borrows those immutable artifacts.  The independent
///   reference contains cm/comma punct/tag and lexical witnesses. Actual classifier output and
///   terminator-inclusive chunk cardinality must agree with the unchanged parsed graph. Typed
///   positions cannot choose these source-specific spelling and membership semantics.
/// State: [spec-registry-inputs]
/// Concurrency: [spec-registry-inputs-isolation]
#[test]
fn reference_punctuation_classification_preserves_dependency_chunks() {
    let corpus =
        talkbank_parser_tests::chat_corpus::ChatCorpus::reference().expect("reference corpus");
    let fixture = corpus
        .fixture(&workspace_root().join("corpus/reference/word-features/morphology-partitions.cha"))
        .expect("authored punctuation reference");
    let parser = TreeSitterParser::new().expect("parser");
    let file = fixture
        .parsed_tree_sitter(&parser)
        .expect("reference parses");
    let mut comma = 0;
    let mut punctuation = 0;
    let mut lexical = 0;
    for utterance in file.utterances() {
        let Some(mor) = utterance.mor_tier() else {
            continue;
        };
        let gra = utterance.gra_tier().expect("reference pairs MOR and GRA");
        let mut word_chunks = 0;
        for item in mor.items() {
            for word in std::iter::once(&item.main).chain(&item.post_clitics) {
                word_chunks += 1;
                let expected = match (word.pos.as_str(), word.lemma.as_str()) {
                    ("cm", "cm") => {
                        comma += 1;
                        true
                    }
                    ("punct", "‡") => {
                        punctuation += 1;
                        true
                    }
                    _ => {
                        lexical += 1;
                        false
                    }
                };
                assert_eq!(word.is_punctuation_marker(), expected);
            }
        }
        // This reference has a terminator in every MOR tier. All words,
        // including punctuation and post-clitics, retain a GRA position.
        assert_eq!(mor.count_chunks(), word_chunks + 1);
        assert_eq!(mor.count_chunks(), gra.relations().len());
    }
    assert!(comma > 0 && punctuation > 0 && lexical > 0);
}
