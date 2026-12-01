//! Cross-layer behavior: full lexer extents must survive AST lowering and rebasing.
#![allow(clippy::unwrap_used, clippy::panic)]

use talkbank_model::alignment::helpers::{ContentItem, walk_content};
use talkbank_model::{ChatParser, ErrorCollector, Span};

/// Guards: Both backends retain all pause extents through groups transports and origins.
/// Kind: contract
/// Not a type: Pause variants carry admitted source extent and fragment coordinates through
///   lowering, while validation consumes the resulting shared model. Four exact pause spellings
///   including minute time after café exercise real grammar geometry at zero and 200.
/// State: none
/// Concurrency: none
#[test]
fn pause_extents_survive_lowering_and_fragment_rebasing() {
    fn check(parser: &impl ChatParser) {
        use talkbank_model::model::WriteChat;
        for fixture in [
            "*CHI:\tcafé (.) (..) (...) (1:02.5) .\n",
            "*CHI:\t<café (.) (..) (...) (1:02.5)> [!] .\n",
        ] {
            for newline in ["\n", "\r\n", "\r"] {
                let input = fixture.replace('\n', newline);
                for offset in [0, 200] {
                    let errors = ErrorCollector::new();
                    let main = parser
                        .parse_main_tier(&input, offset, &errors)
                        .into_option()
                        .unwrap();
                    let mut spans = Vec::new();
                    let mut emitted = Vec::new();
                    walk_content(main.content.content.as_slice(), None, &mut |item| {
                        if let ContentItem::Pause(pause) = item {
                            spans.push(pause.location);
                            emitted.push(pause.to_chat_string());
                        }
                    });
                    let forms = ["(.)", "(..)", "(...)", "(1:02.5)"];
                    let expected: Vec<_> = forms
                        .into_iter()
                        .map(|text| {
                            let start = input.find(text).unwrap() + offset;
                            talkbank_model::Location::Located(Span::new(start, start + text.len()))
                        })
                        .collect();
                    assert_eq!(spans, expected, "{input:?} at {offset}");
                    assert_eq!(emitted, forms);
                    assert!(errors.is_empty());
                }
            }
        }
    }
    check(&crate::Re2cParser::new());
    check(&talkbank_parser::TreeSitterParser::new().unwrap());
}
