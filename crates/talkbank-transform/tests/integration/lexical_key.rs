// Test code: the panic-family clippy lints are relaxed by policy
// (assertions and fixture unwraps are the testing idiom); the
// workspace [lints] table holds production code to deny.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

//! The one word comparison key, from a transcript word and from a token
//! outside CHAT (a recognizer's word): the two sides of a lab-to-ASR match.

use talkbank_model::model::{
    LexicalKey, NoLexicalKey, NonEmptyStr, UntranscribedStatus, UtteranceContent,
};
use talkbank_parser_tests::from_source::SingleSpeaker;

// The `[authored-constants]` state and `[own-parse]` concurrency tags are
// declared once for this test binary, in `overlap_queries.rs`.

/// The comparison key of each word on a fixture's one main tier, in order; a
/// replaced word is keyed by its original word. The fixture is parsed AND
/// validated, so every word it keys is admitted CHAT.
fn transcript_keys(fixture: SingleSpeaker<'_>) -> Vec<Result<LexicalKey, NoLexicalKey>> {
    let utterance = fixture.utterance(&[]).expect("a valid fixture");
    utterance
        .main
        .content
        .content
        .iter()
        .map(|item| {
            if let UtteranceContent::ReplacedWord(replaced) = item {
                return replaced.word.lexical_key();
            }
            let UtteranceContent::Word(word) = item else {
                panic!("the fixture tiers hold words only, not {item:?}");
            };
            word.lexical_key()
        })
        .collect()
}

fn key(text: &str) -> LexicalKey {
    LexicalKey::from_external_token(NonEmptyStr::new(text).expect("a nonempty token"))
        .expect("a word")
}

fn external(text: &str) -> Result<LexicalKey, UntranscribedStatus> {
    LexicalKey::from_external_token(NonEmptyStr::new(text).expect("a nonempty token"))
}

/// Guards: A transcript word and a recognizer token key equal exactly when they are the same
///   word under the one rule: case and Unicode composition folded, a category prefix, a
///   compound marker and a shortening's parentheses read as the cleaned spelling, a curly
///   apostrophe read as CHAT's, and every spelling Chatter reads as an untranscribed marker
///   (`xxx`, `XXX`; not the misspelled `xx`) left without a key on both sides.
/// Kind: policy
/// Not a type: Which characters fold and which spellings are markers is the comparison
///   policy itself; the key type makes the two sides share it, and these pairs are the policy.
/// State: [authored-constants]
/// Concurrency: [own-parse]
#[test]
// ANCHOR: book_lexical_key
fn transcript_words_and_recognizer_tokens_share_one_key() {
    let keys = transcript_keys(SingleSpeaker::english(
        "*CHI:\tOh &-um (be)cause don't ice+cream Santa_Claus caf\u{e9} xxx .",
    ));
    let expected: Vec<Result<LexicalKey, NoLexicalKey>> = vec![
        Ok(key("oh")),
        Ok(key("UM")),
        Ok(key("because")),
        // A recognizer's curly apostrophe is CHAT's apostrophe.
        Ok(key("don\u{2019}t")),
        Ok(key("icecream")),
        Ok(key("santa_claus")),
        // Decomposed `e` + U+0301 composes to the transcript's `é`.
        Ok(key("cafe\u{301}")),
        Err(NoLexicalKey::Untranscribed(
            UntranscribedStatus::Unintelligible,
        )),
    ];
    assert_eq!(keys, expected);

    // Every marker spelling Chatter recognizes has no key from outside CHAT
    // either; `xx` is not one of them (in a transcript it is a misspelled
    // marker, E241, read as a word), so it keys as a word on both sides; and
    // a word glued to punctuation is not the word.
    for marker in ["xxx", "XXX", "yyy", "www", "Www"] {
        assert!(external(marker).is_err(), "{marker}");
    }
    assert_eq!(key("xx").as_str(), "xx");
    assert_ne!(key("oh,"), key("oh"));
}
// ANCHOR_END: book_lexical_key

/// Guards: The key is Unicode's canonical caseless match, not lowercasing: a letter that is
///   precomposed only in lowercase keys alike written either way (`J` + U+030C and `ǰ`), and
///   full case folding matches `Straße` with `STRASSE`; a replaced word keys by its original
///   word; and a valid CA word whose material is all repeated spells nothing, so has no key.
/// Kind: policy
/// Not a type: Which code points fold to which is Unicode's data, carried by the case-folding
///   and normalization crates; these pairs pin that the key applies that rule on both sides.
/// State: [authored-constants]
/// Concurrency: [own-parse]
#[test]
fn the_key_is_the_canonical_caseless_match_and_reads_replaced_and_empty_words() {
    assert_eq!(key("J\u{30c}"), key("\u{1f0}"));
    assert_eq!(key("STRASSE"), key("Stra\u{df}e"));
    assert_eq!(key("\u{1e9e}"), key("ss"));

    let keys = transcript_keys(SingleSpeaker::english("*CHI:\tStra\u{df}e dog [: doggy] ."));
    assert_eq!(keys, vec![Ok(key("strasse")), Ok(key("dog"))]);

    let keys = transcript_keys(SingleSpeaker {
        options: Some("CA"),
        ..SingleSpeaker::english("*CHI:\tbook &-\u{21ab}w-w-w\u{21ab} .")
    });
    assert_eq!(
        keys,
        vec![Ok(key("book")), Err(NoLexicalKey::SpellsNothing)]
    );
}
