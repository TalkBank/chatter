//! Whole-file and header-fragment agreement over selected reference sources.
use super::observation::CleanFragment;
use talkbank_model::ChatParser;
use talkbank_model::model::{Header, Line, SemanticEq};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::chat_corpus::ChatCorpus;
use talkbank_parser_tests::test_error::TestError;

fn headers(file: &talkbank_model::ChatFile) -> impl Iterator<Item = &Header> {
    file.lines().iter().flat_map(|line| match line {
        Line::Header(header) => std::slice::from_ref(header.as_ref()).iter(),
        Line::Utterance(utterance) => utterance.preceding_headers.iter(),
        Line::Record(record) => panic!("a test fixture holds a file record: {record:?}"),
        Line::Unreadable(line) => {
            panic!(
                "a test fixture holds an unreadable line: {:?}",
                line.bytes()
            )
        }
    })
}

/// Guards: Reference headers preserve structure across actual fragment entry points
/// Kind: contract
/// Not a type: ChatFixture retains its exact source and a shared CleanTreeSitterFixture, which
///   privately admits zero native findings. Consumers borrow headers and tiers from that owner;
///   CleanFragment admits each distinct fragment operation with its own complete findings. Headers
///   including interstitial Comment values from the three named reference files must retain
///   semantic fields after real fragment parsing.
/// State: Three selected files from the immutable admitted reference snapshot and one native
///   parser. These actual header spellings exercise whole-file versus fragment behavior.
/// Concurrency: OnceLock shares read-only native models; each fragment observation owns its model
///   and findings.
#[test]
fn reference_headers_roundtrip_for_every_parser() -> Result<(), TestError> {
    let parser = TreeSitterParser::new()?;
    let corpus = ChatCorpus::reference()?;
    let mut header_count = 0;
    for relative in [
        "core/headers-comments.cha",
        "core/headers-media.cha",
        "core/headers-speaker-info.cha",
    ] {
        let fixture = corpus
            .fixtures()
            .iter()
            .find(|fixture| fixture.path().ends_with(relative))
            .expect("registered header source");
        let file = fixture
            .parsed_tree_sitter(&parser)
            .expect("admitted header source");
        for header in headers(file) {
            header_count += 1;
            let source = header.to_chat();
            let observed = CleanFragment::observe(&source, |text, errors| {
                parser.parse_header(text, 0, errors)
            })?;
            assert!(
                header.semantic_eq(observed.value()),
                "{}: {source}",
                fixture.path().display()
            );
        }
    }
    eprintln!("borrowed reference headers: {header_count}");
    Ok(())
}
