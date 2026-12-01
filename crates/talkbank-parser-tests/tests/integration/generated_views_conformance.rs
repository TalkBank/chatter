//! Agreement between the generated views and Chatter's native grammar.

use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::chat_corpus::ChatCorpus;

/// Guards: Every rule view agrees with its native node throughout the authored reference corpus.
/// Kind: contract
/// Not a type: The typed views admit source and kind before placement. The native parser and
///   generated tables are separate products of the same grammar. Their correspondence on the
///   child sequences in authored CHAT must still be observed, including rules not lowered by
///   Chatter's model.
/// State: Committed reference bytes and the linked native grammar are the inputs. The parser owns
///   each reference tree while the generated tables report any disagreed nodes.
/// Concurrency: Reference files and the shared generated tables are read-only; the parser and
///   disagreement buffer are local to this test.
#[test]
fn generated_views_agree_with_native_reference_trees() {
    let corpus = ChatCorpus::reference().expect("authored reference corpus");
    let parser = TreeSitterParser::new().expect("CHAT grammar");
    let mut discrepancies = Vec::new();
    for fixture in corpus.fixtures() {
        let parsed = parser.parse_source(fixture.source()).expect("native parse");
        let agreement = parsed.root_node().agreement();
        discrepancies.extend(agreement.disagreements.into_iter().map(|node| {
            format!(
                "{}: {} {:?}",
                fixture.path().display(),
                node.node().kind(),
                node.node().byte_range()
            )
        }));
    }
    assert!(discrepancies.is_empty(), "{}", discrepancies.join("\n"));
}
