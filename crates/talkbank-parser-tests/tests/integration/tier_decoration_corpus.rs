//! Typed decoration editing using canonical parsed payloads.

use talkbank_model::{SemanticEq, Span};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::{chat_corpus::ChatCorpus, test_error::strict_parse};

/// Guards: Decoration relocation preserves content and exact inverse geometry
/// Kind: contract
/// Not a type: The parsed owner lends original decorations, and an independent raw editing copy
///   owns shifted geometry. SpanShift changes only that copy. The original source association stays
///   with its immutable owner and JSON intentionally omits source geometry. Actual reference
///   linkers and postcodes must shift by one byte, retain semantic and JSON output, and recover
///   exact original ordering and spans after inverse shift.
/// State: Committed reference source bytes are read-only. Shifted raw content is test-owned and
///   never promoted to a new source-provenance proof.
/// Concurrency: No shared mutable model or external resources.
#[test]
fn reference_decoration_edits_shift_locations_without_changing_content() {
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("reference");
    let mut witnessed = [0; 2];
    for fixture in corpus.fixtures() {
        let file =
            strict_parse(parser.parse_chat_file(fixture.source())).expect("reference parses");
        for utterance in file.utterances() {
            let original = &utterance.main.content;
            let mut edited = original.clone();
            for linker in &mut edited.linkers {
                let before = linker.location;
                assert_ne!(
                    before,
                    talkbank_model::Location::Unlocated,
                    "reference linker must have source coordinates"
                );
                *linker = talkbank_parser_tests::span_offset::shifted(*linker, 0, 1);
                assert_eq!(
                    linker.location,
                    before.map(|span| Span::new(span.start() + 1, span.end() + 1))
                );
                witnessed[0] += 1;
            }
            for postcode in edited.ending.postcodes_mut().into_iter().flatten() {
                let before = postcode.location;
                assert_ne!(
                    before,
                    talkbank_model::Location::Unlocated,
                    "reference postcode must have source coordinates"
                );
                *postcode = talkbank_parser_tests::span_offset::shifted(postcode.clone(), 0, 1);
                assert_eq!(
                    postcode.location,
                    before.map(|span| Span::new(span.start() + 1, span.end() + 1))
                );
                witnessed[1] += 1;
            }
            assert!(edited.semantic_eq(original));
            assert_eq!(edited.to_content_string(), original.to_content_string());
            assert_eq!(
                serde_json::to_value(&edited).unwrap(),
                serde_json::to_value(original).unwrap()
            );
            for linker in &mut edited.linkers {
                *linker = talkbank_parser_tests::span_offset::shifted(*linker, 0, -1);
            }
            for postcode in edited.ending.postcodes_mut().into_iter().flatten() {
                *postcode = talkbank_parser_tests::span_offset::shifted(postcode.clone(), 0, -1);
            }
            assert_eq!(
                &edited, original,
                "restoration includes exact spans and ordering"
            );
        }
    }
    assert!(witnessed.into_iter().all(|count| count > 0));
    eprintln!("reference decoration relocation witnesses: {witnessed:?}");
}
