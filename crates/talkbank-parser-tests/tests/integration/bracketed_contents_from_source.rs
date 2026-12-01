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

//! What survives inside a bracketed construct: the contents of an angle
//! group, a quotation, a pho group and a sin group are the one `contents`
//! grammar rule, and every item that rule admits (a word, an overlap
//! marker, a separator, a nested group) is kept and written back byte for
//! byte.
//!
//! # Why this table exists
//!
//! Until 2026-09-08 the bracketed constructs walked their `contents`
//! through a hand-written dispatcher (`group/nested.rs`) that handed each
//! child to a second walk over the CHILD's children. An `overlap_point` is
//! a single token with no children, so `<hello ⌈ there ⌉> [/] hello there .`
//! parsed clean, validated clean, and wrote back as `<hello there> [/]
//! hello there .`: both overlap markers were dropped from the model, and no
//! test noticed because the construct tests assert a clean parse and the
//! spec examples never put an overlap marker inside a group. The typed
//! walker keeps them; these rows are the pin.
//!
//! Every fixture here is valid CHAT apart from its lone overlap marks, which
//! the rows state (`W347`), so the byte-exact
//! roundtrip is the whole assertion: a construct that dropped an item would
//! write back shorter.

use talkbank_model::ReadChatFile as _;
use talkbank_model::model::{BracketedItem, LenientChatFile, UtteranceContent};
use talkbank_parser_tests::from_source::{Rules, SingleSpeaker, parsed_document};
use talkbank_parser_tests::test_error::TestError;

struct BracketedSource {
    file: LenientChatFile,
    source: String,
}

impl BracketedSource {
    fn parse(utterance: &str, codes: &[&str]) -> Result<Self, TestError> {
        let lines = format!("*CHI:\t{utterance}");
        let source = SingleSpeaker::english(&lines).source();
        let file = parsed_document(&source, codes, Rules::Default)?;
        Ok(Self { file, source })
    }

    fn first_items(&self) -> &[BracketedItem] {
        self.file
            .utterances()
            .next()
            .expect("one utterance")
            .main
            .content
            .content
            .iter()
            .find_map(|item| {
                if let UtteranceContent::Retrace(retrace) = item {
                    Some(retrace.content.content.as_slice())
                } else if let UtteranceContent::Group(group) = item {
                    Some(group.content.content.as_slice())
                } else if let UtteranceContent::Quotation(quotation) = item {
                    Some(quotation.content.content.as_slice())
                } else if let UtteranceContent::PhoGroup(pho) = item {
                    Some(pho.content.content.as_slice())
                } else if let UtteranceContent::SinGroup(sin) = item {
                    Some(sin.content.content.as_slice())
                } else {
                    None
                }
            })
            .expect("a bracketed construct")
    }
}

/// Each row: the utterance, and the kinds of item its first construct holds.
/// Each row: the utterance, the codes it reports, and its first construct's
/// item kinds.
const ROWS: &[(&str, &[&str], &[&str])] = &[
    (
        "<hello \u{2308} there \u{2309}> [/] hello there .",
        &["W347"],
        &["word", "overlap_point", "word", "overlap_point"],
    ),
    (
        "\u{201c}hello \u{2308} there \u{2309}\u{201d} .",
        &["W347"],
        &["word", "overlap_point", "word", "overlap_point"],
    ),
    (
        "\u{2039}hello \u{2308} there \u{2309}\u{203a} .",
        &["W347"],
        &["word", "overlap_point", "word", "overlap_point"],
    ),
    (
        "\u{3014}hello \u{2308} there \u{2309}\u{3015} .",
        &["W347"],
        &["word", "overlap_point", "word", "overlap_point"],
    ),
    (
        "<hello , there> [/] hello there .",
        &[],
        &["word", "separator", "word"],
    ),
    (
        "<hello <there> [/] there> [//] hello there .",
        &[],
        &["word", "retrace", "word"],
    ),
];

/// The kind of one bracketed item, for the row table.
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "the row table names only the four kinds it asserts on; every other item is deliberately the tag \"other\""
)]
fn kind(item: &BracketedItem) -> &'static str {
    match item {
        BracketedItem::Word(_) => "word",
        BracketedItem::OverlapPoint(_) => "overlap_point",
        BracketedItem::Separator(_) => "separator",
        BracketedItem::Retrace(_) => "retrace",
        _ => "other",
    }
}

/// Every item the grammar admits inside a construct is in the model, in
/// order, and the file writes back byte for byte.
/// Guards: Bracketed constructs preserve every authored item in order
/// Kind: wire
/// Not a type: BracketedSource binds one constructed source to its completed native method fixture.
///   The constructor uses that exact source once and checks the full parse/validation verdict.
///   Interior item slices borrow from the held model, removing detached cloned content lists. Six
///   retrace, quotation, PHO and SIN source rows containing overlap markers, commas and nested
///   retraces must retain their actual item sequence and byte-exact CHAT output.
/// State: Actual native in-memory fixtures carry complete expected diagnostic admission. No
///   external resources are required.
/// Concurrency: Each source/model owner lends immutable item slices for its invocation.
#[test]
fn bracketed_contents_keep_every_item_and_roundtrip() -> Result<(), TestError> {
    for (utterance, codes, expected) in ROWS {
        let observed = BracketedSource::parse(utterance, codes)?;
        let items = observed.first_items();
        let kinds: Vec<&str> = items.iter().map(kind).collect();
        assert_eq!(
            &kinds, expected,
            "items inside the construct of {utterance:?}"
        );
        assert_eq!(
            observed.file.unvalidated_text().into_unvalidated_string(),
            observed.source,
            "byte-exact roundtrip of {utterance:?}"
        );
    }
    Ok(())
}
