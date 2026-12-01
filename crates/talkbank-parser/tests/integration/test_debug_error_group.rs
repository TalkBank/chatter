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

//! Test module for test debug error group in `talkbank-chat`.
//!
//! These tests document expected behavior and regressions.

use talkbank_model::model::{BracketedItem, UtteranceContent};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::test_error::ParseProductTestExt;

/// Verifies `<...> [*]` error groups parse as annotated groups with inner words.
/// Guards: Error-annotated source groups retain their actual inner word sequence.
/// Kind: boundary
/// Not a type: Error-free parser admission retains an immutable actual model. Slice patterns then
///   admit the observed word and group shapes before field access. The literal hello-one-two-three
///   annotated-group document must parse cleanly as one utterance with one word and a three-word
///   group retaining all original inner spellings.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn error_marker_group_words_are_parsed() {
    let content = "@UTF8\n@Begin\n@Languages:\thrv\n@Participants:\tPAR Participant\n@ID:\thrv|test|PAR|||||Participant|||\n*PAR:\thello <one two three> [*] .\n%mor:\tn|hello n|one n|two n|three .\n@End\n";

    let parser = TreeSitterParser::new().expect("grammar loads");
    let chat_file = parser.parse_chat_file(content).expect_error_free();
    let mut utterances = chat_file.utterances();
    let utterance = utterances.next().expect("one source utterance");
    assert!(utterances.next().is_none(), "one authored utterance only");
    let [
        UtteranceContent::Word(_),
        UtteranceContent::AnnotatedGroup(group),
    ] = utterance.main.content.content.as_slice()
    else {
        panic!("the source lowers to one word and one annotated group");
    };
    let [
        BracketedItem::Word(one),
        BracketedItem::Word(two),
        BracketedItem::Word(three),
    ] = group.inner.content.content.as_slice()
    else {
        panic!("the annotated source group has exactly three words");
    };
    assert_eq!(
        [one.raw_text(), two.raw_text(), three.raw_text()],
        ["one", "two", "three"]
    );
}
