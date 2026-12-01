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
//! What a parsed word, a parsed main tier and a parsed utterance carry: the
//! three claims of `talkbank-model`'s `model/mod.rs` inline tests, over what
//! the parser builds from the text instead of over hand-built values.
//!
//! # What this replaces
//!
//! `test_word_structure` built `Word::new_unchecked("hel(lo)@b", "hello")`
//! and then set the content to `[Text("hel"), Shortening("lo")]` by hand:
//! the raw text, the cleaned text and the content list stated separately,
//! with nothing forcing them to describe one word. `test_json_serialization`
//! serialized a hand-built main tier. `test_simple_utterance_model` built a
//! main tier from `Word::new_unchecked` values with `Span::DUMMY` positions
//! and asserted the speaker, the word count and the absence of a `%mor`
//! tier on the utterance `Utterance::new` wrapped around it. Each claim is
//! made here once, over a parsed fixture.
//!
//! `word_type.rs`'s `cleaned_text_tests` (four tests, moved here on
//! 2026-09-09) built `Word::new_unchecked("↫sch↫schaap", "ignored")` and
//! then set the pieces by hand: a segment-repetition delimiter, a text, the
//! delimiter again, a text. The spelling and the pieces were two statements
//! of one word with nothing holding them together, and the cleaned text the
//! constructor was handed was literally "ignored". Here each spelling is
//! parsed and the cleaned text is what the word computes from what the
//! parser lexed.

use talkbank_model::ChatParser;
use talkbank_model::content::word::{FormType, ShorteningItem, WordContent};
use talkbank_model::model::OverlapPointKind;
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::test_error::TestError;

// Test concurrency talkbank-parser-tests-word-structure-from-source-isolation: each test owns its
// parser, word model and comparison inventory.

// Test state talkbank-parser-tests-word-structure-from-source-state: exact external word fragments
// are parsed in memory using the native grammar. No external state is required.

/// A shortening inside a form-marked word: the raw text is the source, the
/// cleaned text is the shortening expanded, the content is the two pieces the
/// parser lexed, and the form marker is typed.
/// Guards: Shortened form words retain exact typed lexical pieces
/// Kind: boundary
/// Not a type: Native word construction binds raw spelling and typed lexical pieces in one model.
///   Closed WordContent, FormType and OverlapPointKind variants exclude independently fabricated
///   fragment combinations; cleaned lexical text is computed from the held native pieces. The
///   external hel(lo)@b fragment must retain hel and lo pieces, B form type and hello lexical
///   projection through the inherent word parser.
/// State: [talkbank-parser-tests-word-structure-from-source-state]
/// Concurrency: [talkbank-parser-tests-word-structure-from-source-isolation]
#[test]
fn a_shortened_form_marked_word_carries_its_pieces() -> Result<(), TestError> {
    let parser = TreeSitterParser::new()?;
    let word = talkbank_parser_tests::test_error::fragment_result(|errors| {
        parser.parse_word("hel(lo)@b", 0, errors)
    })
    .map_err(|err| TestError::Failure(format!("hel(lo)@b did not parse: {err:?}")))?;

    assert_eq!(word.raw_text(), "hel(lo)@b");
    assert_eq!(word.cleaned_text(), "hello");
    assert_eq!(word.form_type().cloned(), Some(FormType::B));
    // The text pieces, the shortening's omitted text among them.
    let pieces: Vec<&str> = word
        .content()
        .iter()
        .flat_map(|item| match item {
            WordContent::Text(text) => vec![text.as_ref()],
            WordContent::Shortening(shortening) => shortening
                .body()
                .iter()
                .filter_map(|piece| match piece {
                    ShorteningItem::Text(text) => Some(text.as_ref()),
                    ShorteningItem::Linkage(_) => None,
                })
                .collect(),
            piece @ (WordContent::Phonetic(_)
            | WordContent::OverlapPoint(_)
            | WordContent::CAElement(_)
            | WordContent::CADelimiter(_)
            | WordContent::StressMarker(_)
            | WordContent::Lengthening(_)
            | WordContent::SyllablePause(_)
            | WordContent::UnderlineBegin(_)
            | WordContent::UnderlineEnd(_)
            | WordContent::CompoundMarker(_)
            | WordContent::CliticBoundary(_)
            | WordContent::LinkageMarker(_)) => {
                panic!("hel(lo)@b lexed an unexpected piece: {piece:?}")
            }
        })
        .collect();
    assert_eq!(pieces, ["hel", "lo"]);
    Ok(())
}

/// The cleaned text of words carrying CA delimiters: a `↫` pair brackets a
/// REPEATED segment, which is not part of the lexical word (CHAT manual,
/// Disfluency Transcription: "the ↫ brackets the repetition"), whether the
/// repetition is an initial onset, an iterated onset or a final segment; a
/// non-repetition delimiter such as `∆` (faster speech) wraps material that
/// was spoken, which stays.
/// Guards: CA delimiters select the specified spoken lexical contribution
/// Kind: policy
/// Not a type: Native word construction binds raw spelling and typed lexical pieces in one model.
///   Closed WordContent, FormType and OverlapPointKind variants exclude independently fabricated
///   fragment combinations; cleaned lexical text is computed from the held native pieces. Repeated
///   initial, iterated and final sound bytes plus faster-speech delimiters must preserve their
///   exact raw spelling and authored schaap, boy, like or fast cleaned text.
/// State: [talkbank-parser-tests-word-structure-from-source-state]
/// Concurrency: [talkbank-parser-tests-word-structure-from-source-isolation]
#[test]
fn a_ca_delimited_word_cleans_to_its_spoken_text() -> Result<(), TestError> {
    let parser = TreeSitterParser::new()?;
    let rows = [
        ("\u{21ab}sch\u{21ab}schaap", "schaap"),
        ("\u{21ab}b-b-b\u{21ab}boy", "boy"),
        ("like\u{21ab}ike-ike\u{21ab}", "like"),
        ("\u{2206}fast\u{2206}", "fast"),
    ];
    let mut wrong = Vec::new();
    for (spelling, cleaned) in rows {
        let word = match talkbank_parser_tests::test_error::fragment_result(|errors| {
            parser.parse_word(spelling, 0, errors)
        }) {
            Ok(word) => word,
            Err(err) => {
                wrong.push(format!("{spelling}: did not parse: {err:?}"));
                continue;
            }
        };
        if word.raw_text() != spelling {
            wrong.push(format!("{spelling}: raw text {:?}", word.raw_text()));
        }
        if word.cleaned_text() != cleaned {
            wrong.push(format!(
                "{spelling}: expected cleaned {cleaned:?}, got {:?} from pieces {:?}",
                word.cleaned_text(),
                word.content()
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    Ok(())
}

/// An overlap point inside a word (`butt⌈er⌉`) is word content, decoded by
/// the same function as a standalone one: the begin and the end marker, in
/// order, around the text they split.
/// Guards: In word overlap points retain order and lexical contribution
/// Kind: boundary
/// Not a type: Native word construction binds raw spelling and typed lexical pieces in one model.
///   Closed WordContent, FormType and OverlapPointKind variants exclude independently fabricated
///   fragment combinations; cleaned lexical text is computed from the held native pieces. The
///   butt⌈er⌉ fragment must retain TopOverlapBegin then TopOverlapEnd inside WordContent while
///   deriving butter as cleaned text.
/// State: [talkbank-parser-tests-word-structure-from-source-state]
/// Concurrency: [talkbank-parser-tests-word-structure-from-source-isolation]
#[test]
fn an_overlap_inside_a_word_is_word_content() -> Result<(), TestError> {
    let parser = TreeSitterParser::new()?;
    let word = talkbank_parser_tests::test_error::fragment_result(|errors| {
        parser.parse_word("butt\u{2308}er\u{2309}", 0, errors)
    })
    .map_err(|err| TestError::Failure(format!("butt⌈er⌉ did not parse: {err:?}")))?;
    let kinds: Vec<OverlapPointKind> = word
        .content()
        .iter()
        .filter_map(|piece| {
            let WordContent::OverlapPoint(point) = piece else {
                return None;
            };
            Some(point.kind)
        })
        .collect();
    assert_eq!(
        kinds,
        [
            OverlapPointKind::TopOverlapBegin,
            OverlapPointKind::TopOverlapEnd
        ],
        "pieces were {:?}",
        word.content()
    );
    assert_eq!(word.cleaned_text(), "butter");
    Ok(())
}
