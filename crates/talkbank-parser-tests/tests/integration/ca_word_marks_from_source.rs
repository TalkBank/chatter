// Test code: the panic-family clippy lints are relaxed by policy
// (assertions and fixture unwraps are the testing idiom); the
// workspace [lints] table holds production code to deny.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo,
    clippy::unimplemented
)]
//! The two Greek capitals that were Conversation Analysis marks are
//! ordinary letters again, on both backends.
//!
//! The laugh element was U+1F29 and the yawn delimiter U+03AB until the CHAT
//! maintainer moved the marks to U+2368 and U+2365, which belong to no
//! alphabet. A Greek transcript that writes the old characters must get them
//! back as letters inside its words.
//!
//! Two existing checks cannot notice a backend that still reads them as
//! marks. The Greek example claims no diagnostics, and a word split into
//! text, a laugh element and more text is legal, so it would raise none
//! (`laugh-inside-a-word.cha` is exactly that). The backend equivalence
//! test over every legal specification example
//! (`equivalence_legal_specification_examples`, in the re2c crate) requires
//! only that the two backends agree, which they would if both kept the old
//! characters. This test states what each backend must build.

use talkbank_model::alignment::helpers::{WordItem, walk_words};
use talkbank_model::content::word::WordContent;
use talkbank_model::{ChatParser, ErrorCollector};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_re2c::Re2cParser;
use talkbank_parser_tests::repo_paths::SpecExamplePath;

/// The yawn delimiter until the marks moved: GREEK CAPITAL LETTER UPSILON
/// WITH DIALYTIKA.
const FORMER_YAWN_DELIMITER: char = '\u{03AB}';

/// The laugh element until the marks moved: GREEK CAPITAL LETTER ETA WITH
/// DASIA.
const FORMER_LAUGH_ELEMENT: char = '\u{1F29}';

/// A Greek (`ell`) transcript of two one-word utterances: the first word
/// carries the former yawn delimiter inside it, the second starts with the
/// former laugh element.
const GREEK_EXAMPLE: SpecExamplePath =
    SpecExamplePath::new("notation/ca-word-marks/greek-capitals-are-letters.cha");

/// How one backend read one word.
#[derive(Debug, PartialEq, Eq)]
enum Reading {
    /// The word's content is a single text item, holding this text.
    Plain(String),
    /// Anything else: the items the backend built, for the failure message.
    Structured(String),
}

/// Every word on the main tiers of `source`, in order, as `parser` read it.
/// The parse must report nothing: the example is legal.
fn readings(parser: &impl ChatParser, source: &str) -> Vec<Reading> {
    let errors = ErrorCollector::new();
    let file = parser
        .parse_chat_file(source, 0, &errors)
        .into_option()
        .expect("the Greek example parses");
    assert!(errors.to_vec().is_empty(), "{:?}", errors.to_vec());
    let mut readings = Vec::new();
    for utterance in file.utterances() {
        walk_words(&utterance.main.content.content, None, &mut |leaf| {
            if let WordItem::Word(word) = leaf {
                readings.push(match word.content() {
                    [WordContent::Text(_)] => Reading::Plain(word.cleaned_text().to_owned()),
                    content => Reading::Structured(format!("{content:?}")),
                });
            }
        });
    }
    readings
}

/// The words the example must yield, on one backend.
fn check(backend: &str, parser: &impl ChatParser) {
    let source = GREEK_EXAMPLE.read();
    let found = readings(parser, &source);
    let [Reading::Plain(first), Reading::Plain(second)] = found.as_slice() else {
        panic!("{backend}: expected two plain words, got {found:?}");
    };
    assert!(
        first.contains(FORMER_YAWN_DELIMITER),
        "{backend}: {first:?} lost the former yawn delimiter"
    );
    assert!(
        second.starts_with(FORMER_LAUGH_ELEMENT),
        "{backend}: {second:?} lost the former laugh element"
    );
}

/// Guards: U+03AB and U+1F29, the yawn and laugh marks until the CHAT
///   maintainer replaced them with U+2368 and U+2365, read as letters on
///   both backends: each word of the authored Greek example is one plain
///   text item that keeps the freed letter, with no CA element or delimiter.
/// Kind: contract
/// Not a type: `CAElementType` and `CADelimiterType` are closed and generated
///   from the symbol registry, so the model cannot name a mark the registry
///   lacks. Which characters each backend's lexer still treats as marks is
///   decided by its own token sets, and only lexing the authored bytes shows
///   it. The example's `nothing` claim cannot see a word split around a
///   laugh element, which is legal, and backend equivalence cannot see both
///   backends keeping the old characters.
/// State: reads one committed specification example and writes nothing; the
///   parsers and error collectors are local to the test
/// Concurrency: none
#[test]
fn former_ca_mark_characters_are_letters_on_both_backends() {
    check("tree-sitter", &TreeSitterParser::new().unwrap());
    check("re2c", &Re2cParser::new());
}
