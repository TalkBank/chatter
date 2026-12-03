// Test code: the panic-family clippy lints are relaxed by policy
// (assertions and fixture unwraps are the testing idiom); the
// workspace [lints] table holds production code to deny.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! The spoken-word selection (`SpokenWords`) over every content kind a valid
//! main tier can hold: which items were said, as one table per fixture.

use std::collections::BTreeSet;

use strum::{EnumIter, IntoEnumIterator};
use talkbank_model::alignment::helpers::{ContentItem, walk_content};
use talkbank_model::model::{LenientChatFile, Line, SpokenItem, SpokenReading, Utterance};
use talkbank_parser_tests::from_source::{Rules, parsed_document};

// The `[authored-constants]` state and `[own-parse]` concurrency tags are
// declared once for this test binary, in `overlap_queries.rs`: both
// fixtures below are reference-corpus files compiled in with `include_str!`.

/// Every content kind, one or a few per utterance.
const FIXTURE: &str = include_str!("../../../../corpus/reference/content/spoken-words.cha");

/// The two CA-only word kinds: a parenthesized omission and a word whose
/// material is all repeated.
const CA_FIXTURE: &str =
    include_str!("../../../../corpus/reference/ca/spoken-words-ca-omission.cha");

/// The selection of each main tier of [`FIXTURE`], in file order: a word by
/// its comparison key, an untranscribed placeholder as `<marker>`, a free
/// code as written. The fixture's own lines are the rows' keys.
const TABLE: &[&[&str]] = &[
    // Annotations do not unselect a word, `[e]` included.
    &["the", "dog", "ran"],
    // Retraced material was said.
    &["a", "dog", "a", "cat", "the", "mouse"],
    // Fillers, fragments, nonwords and phonetic words are words.
    &["um", "fr", "gaga", "bababa", "went"],
    // Untranscribed words hold their place, by kind.
    &["<xxx>", "and", "<yyy>"],
    &["<www>"],
    // An omission was not said.
    &["he", "going"],
    // A replaced word is the word as said, not its replacement.
    &["he", "goed", "home"],
    // A free code is a position between words.
    &["one", "[^ c]", "two"],
    // Events, another speaker's event, pauses and separators are not words.
    &["look", "here", "yes", "okay"],
    // An action is not a word.
    &[],
    // Overlap points are not words.
    &["big", "dog"],
    &["yes"],
    // An internal bullet is not a word.
    &["look", "here"],
    // Long feature and nonvocal marks, and the event inside a nonvocal
    // scope, are not words.
    &["deal", "with", "it"],
    // Underline marks are not words.
    &["a", "big", "boat"],
    // Quotations, phonological groups and sign groups are entered.
    &["he", "said", "hello", "there"],
    &["a", "b", "c", "d"],
];

/// The selection of each main tier of [`CA_FIXTURE`]: a parenthesized
/// omission was not said, and a word whose material is all repeated has no
/// key to compare.
const CA_TABLE: &[&[&str]] = &[&["the", "dog", "ran"]];

/// The selection of one utterance, as the table spells it.
fn selection(utterance: &Utterance) -> Vec<String> {
    let mut out = Vec::new();
    utterance.main.spoken_words().for_each(|item| {
        out.push(match item {
            SpokenItem::Word(word) => match word.reading() {
                SpokenReading::Lexical(key) => key.as_str().to_owned(),
                SpokenReading::Untranscribed(kind) => format!("<{}>", kind.canonical()),
            },
            SpokenItem::Code(code) => format!("[^ {}]", code.text().expect("a parsed code")),
        });
    });
    out
}

/// The fixture's utterances, parsed and validated: each must be valid CHAT.
fn utterances(source: &str) -> Vec<Utterance> {
    let file: LenientChatFile = parsed_document(source, &[], Rules::Default).expect("valid");
    file.lines()
        .iter()
        .filter_map(|line| match line {
            Line::Utterance(utterance) => Some(utterance.as_ref().clone()),
            Line::Header(_) | Line::Unreadable(_) | Line::Record(_) => None,
        })
        .collect()
}

/// Each main tier's selection is its row's, row by row in file order; a
/// failure names the fixture's line.
fn assert_table(source: &str, table: &[&[&str]]) {
    let tiers: Vec<&str> = source
        .lines()
        .filter(|line| line.starts_with('*'))
        .collect();
    let utterances = utterances(source);
    assert_eq!(tiers.len(), table.len(), "one row per main tier");
    assert_eq!(utterances.len(), table.len(), "one utterance per main tier");
    for ((tier, utterance), expected) in tiers.iter().zip(&utterances).zip(table) {
        assert_eq!(selection(utterance), *expected, "{tier:?}");
    }
}

/// A content kind a valid main tier can hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumIter)]
enum ValidKind {
    Word,
    ReplacedWord,
    Separator,
    Event,
    Pause,
    Action,
    OverlapPoint,
    OtherSpokenEvent,
    Freecode,
    InternalBullet,
    LongFeatureBegin,
    LongFeatureEnd,
    UnderlineBegin,
    UnderlineEnd,
    NonvocalBegin,
    NonvocalEnd,
    NonvocalSimple,
}

/// The kind of each item the walker yields, exhaustively, so a new kind
/// fails to compile here until the fixture shows it and the table decides
/// it. `None` for the two kinds only invalid input builds, which a validated
/// fixture cannot hold.
const fn kind(item: &ContentItem<'_>) -> Option<ValidKind> {
    Some(match item {
        ContentItem::Word(_) => ValidKind::Word,
        ContentItem::ReplacedWord(_) => ValidKind::ReplacedWord,
        ContentItem::Separator(_) => ValidKind::Separator,
        ContentItem::Event(_) => ValidKind::Event,
        ContentItem::Pause(_) => ValidKind::Pause,
        ContentItem::Action(_) => ValidKind::Action,
        ContentItem::OverlapPoint(_) => ValidKind::OverlapPoint,
        ContentItem::OtherSpokenEvent(_) => ValidKind::OtherSpokenEvent,
        ContentItem::Freecode(_) => ValidKind::Freecode,
        ContentItem::InternalBullet(_) => ValidKind::InternalBullet,
        ContentItem::LongFeatureBegin(_) => ValidKind::LongFeatureBegin,
        ContentItem::LongFeatureEnd(_) => ValidKind::LongFeatureEnd,
        ContentItem::UnderlineBegin(_) => ValidKind::UnderlineBegin,
        ContentItem::UnderlineEnd(_) => ValidKind::UnderlineEnd,
        ContentItem::NonvocalBegin(_) => ValidKind::NonvocalBegin,
        ContentItem::NonvocalEnd(_) => ValidKind::NonvocalEnd,
        ContentItem::NonvocalSimple(_) => ValidKind::NonvocalSimple,
        ContentItem::OrphanAnnotation(_) | ContentItem::Unreadable(_) => return None,
    })
}

/// Guards: The spoken-word selection offers exactly the words that were said, in document order,
///   for every content kind a valid main tier holds: retraced, `[e]` and grouped words, fillers,
///   fragments, nonwords and phonetic words are words; a replaced word is the word as said;
///   `xxx`, `yyy` and `www` stay as placeholders by kind; an omission (`0is`, CA `(big)`) and a
///   word that spells nothing are not offered; free codes are positions;
///   events, actions, pauses, separators, overlap points, bullets and scope marks yield nothing.
///   A consumer matching transcript words against recognizer words reported that an omission
///   was offered.
/// Kind: policy
/// Not a type: The closed item and reading types make every selected item say what it is, and
///   the exhaustive matches force a decision for each kind and role; which decision each gets is
///   the policy itself, and this table, over CLAN-checked fixtures, is its statement.
/// State: [authored-constants]
/// Concurrency: [own-parse]
#[test]
// ANCHOR: book_spoken_words
fn the_selection_offers_the_words_that_were_said() {
    assert_table(FIXTURE, TABLE);
    assert_table(CA_FIXTURE, CA_TABLE);
}
// ANCHOR_END: book_spoken_words

/// Guards: The fixture shows every content kind valid CHAT can hold, so the selection table
///   decides each one on real parser output rather than on a kind no row reaches.
/// Kind: contract
/// Not a type: Whether an authored file exercises a kind is a fact about the file; the closed kind
///   enum and its exhaustive match make a new kind a compile error, and this checks the file
///   shows every kind the enum lists.
/// State: [authored-constants]
/// Concurrency: [own-parse]
#[test]
fn the_fixture_shows_every_valid_content_kind() {
    let mut seen = BTreeSet::new();
    for utterance in utterances(FIXTURE) {
        walk_content(&utterance.main.content.content, None, &mut |item| {
            seen.extend(kind(&item));
        });
    }
    assert_eq!(seen, ValidKind::iter().collect::<BTreeSet<_>>());
}
