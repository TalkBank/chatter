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

//! Unified Offset Parameter Tests
//!
//! Source-coordinate contracts for the tree-sitter fragment entry points.
//! These tests verify that parsers correctly handle the offset parameter, which indicates
//! where a fragment starts in a larger document.
//!
//! **Testing Strategy:**
//! - Run on TreeSitterParser directly
//! - Verify spans are document-absolute (include offset)
//! - Verify error locations are offset-adjusted
//! - Verify roundtrip stability with offsets
//! - Verify UTF-8 multi-byte character handling
//!
//! Diagnostic and morphology snapshots supplement the semantic fragment checks.

use talkbank_model::ChatParser;
use talkbank_model::ErrorCollector;
use talkbank_model::{SemanticEq, WriteChat};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::test_error::TestError;

// ============================================================================
// Parser Setup
// ============================================================================

/// Builds the parser used for offset assertions.
fn make_parser() -> Result<TreeSitterParser, TestError> {
    TreeSitterParser::new().map_err(|err| TestError::ParserInit(err.to_string()))
}

// ============================================================================
// Word Parsing with Offsets
// ============================================================================

// Test concurrency talkbank-parser-tests-offset-tests-isolation: snapshot names isolate cases.
// Qualification runs without snapshot-update mode, so differing observations fail instead of
// replacing the stored oracle.

// Test state talkbank-parser-tests-offset-tests-state: each transcript control reads its committed
// Insta snapshot through the normal snapshot adapter. Source inputs parser state produced models
// and diagnostic collectors are local. No transcript file or environment variable is mutated.

/// Guards: Reusing a parser for word fragments retains each word's own byte origin.
/// Kind: contract
/// Not a type: Admission ties a fragment to its input and offset. The native
///   lexer must still locate the exact UTF-8 bytes and keep each authored suffix.
/// State: The linked parser reads embedded UTF-8 fragments in order.
/// Concurrency: The parser and every observation are test-local.
#[test]
fn word_fragment_keeps_its_authored_suffix_and_byte_range() -> Result<(), TestError> {
    use talkbank_model::{FormType, Span, WordLanguageMarker, WordSuffix};

    let parser = make_parser()?;
    for (source, offset, end, expected) in [
        ("hello", 0, 5, None),
        ("world", 100, 105, None),
        ("dog@c", 500, 505, Some(WordSuffix::Form(FormType::C))),
        ("你好", 700, 706, None),
        ("hello😊world", 1000, 1014, None),
        (
            "hello@s",
            100,
            107,
            Some(WordSuffix::Language(WordLanguageMarker::Shortcut)),
        ),
    ] {
        let errors = ErrorCollector::new();
        let word = parser
            .parse_word(source, offset, &errors)
            .into_option()
            .ok_or_else(|| TestError::Failure(format!("refused {source:?}")))?;
        assert!(errors.is_empty(), "{source}: {:?}", errors.into_vec());
        assert_eq!(word.location.span(), Some(Span::new(offset, end)));
        assert_eq!(word.suffix(), expected.as_ref());
        assert_eq!(word.to_chat(), source);
    }
    Ok(())
}

/// Guards: A main-tier fragment assigns positions to its words and retains
///   that geometry when re-parsing its canonical CHAT output.
/// Kind: contract
/// Not a type: Valid coordinate ranges do not establish whether the parser
///   found the authored speaker prefix or the two lexical words at the right offsets.
/// State: The linked parser reads and writes embedded main-tier fragments.
/// Concurrency: Each parse owns its model and diagnostic collector.
#[test]
fn main_tier_roundtrip_preserves_each_origin_and_word_span() -> Result<(), TestError> {
    use talkbank_model::{Span, UtteranceContent};

    let parser = make_parser()?;
    let input = "*CHI:\thello world .";
    for offset in [0, 200] {
        let errors = ErrorCollector::new();
        let main = parser
            .parse_main_tier(input, offset, &errors)
            .into_option()
            .ok_or_else(|| TestError::Failure(format!("refused tier at {offset}")))?;
        assert!(errors.is_empty(), "{offset}");
        assert_eq!(main.speaker.as_str(), "CHI");
        let [
            UtteranceContent::Word(first),
            UtteranceContent::Word(second),
        ] = main.content.content.as_slice()
        else {
            return Err(TestError::Failure("expected both authored words".into()));
        };
        assert_eq!(
            first.location.span(),
            Some(Span::new(offset + 6, offset + 11))
        );
        assert_eq!(
            second.location.span(),
            Some(Span::new(offset + 12, offset + 17))
        );
        let rendered = main.to_chat_string();
        assert_eq!(rendered.trim_end_matches('\n'), input);
        let reparse_errors = ErrorCollector::new();
        let reparsed = parser
            .parse_main_tier(&rendered, offset, &reparse_errors)
            .into_option()
            .ok_or_else(|| TestError::Failure("writer output refused".into()))?;
        assert!(reparse_errors.is_empty(), "{offset}");
        assert!(main.semantic_eq(&reparsed));
        assert_eq!(main.location, reparsed.location);
    }
    Ok(())
}

// ============================================================================
// Dependent Tier Parsing with Offsets
// ============================================================================

/// Tests parse mor tier offset zero.
/// Guards: A MOR fragment retains origin-zero morphology structure and findings.
/// Kind: transcript
/// Not a type: Fragment admission binds source slices and admitted origins before rebasing its
///   produced model/findings. These public raw-byte entry points still need an independent
///   stored-output oracle for lexical decisions and exact document coordinates; a valid range type
///   cannot choose that oracle. The literal pro-I v-want tier at origin zero must match its
///   reviewed morphology/terminator snapshot.
/// State: [talkbank-parser-tests-offset-tests-state]
/// Concurrency: [talkbank-parser-tests-offset-tests-isolation]
#[test]
fn test_parse_mor_tier_offset_zero() -> Result<(), TestError> {
    let parser = make_parser()?;
    let errors = ErrorCollector::new();
    let mor = parser
        .parse_mor_tier("pro|I v|want .", 0, &errors)
        .into_option();

    insta::with_settings!({
        snapshot_suffix => "TreeSitter"
    }, {
        insta::assert_debug_snapshot!((mor, errors.into_vec()));
    });
    Ok(())
}

/// Tests parse mor tier with offset.
/// Guards: A nonzero MOR origin shifts the supplied tier's locations.
/// Kind: transcript
/// Not a type: Fragment admission binds source slices and admitted origins before rebasing its
///   produced model/findings. These public raw-byte entry points still need an independent
///   stored-output oracle for lexical decisions and exact document coordinates; a valid range type
///   cannot choose that oracle. The literal pro-I v-want tier at origin three hundred must match
///   its complete reviewed model/finding snapshot.
/// State: [talkbank-parser-tests-offset-tests-state]
/// Concurrency: [talkbank-parser-tests-offset-tests-isolation]
#[test]
fn test_parse_mor_tier_with_offset() -> Result<(), TestError> {
    let parser = make_parser()?;
    let errors = ErrorCollector::new();
    let mor = parser
        .parse_mor_tier("pro|I v|want .", 300, &errors)
        .into_option();

    insta::with_settings!({
        snapshot_suffix => "TreeSitter"
    }, {
        insta::assert_debug_snapshot!((mor, errors.into_vec()));
    });
    Ok(())
}

// ============================================================================
// Error Offset Tests
// ============================================================================

/// Tests error offset in word.
/// Guards: Malformed word findings retain their actual fragment origin.
/// Kind: transcript
/// Not a type: Fragment admission binds source slices and admitted origins before rebasing its
///   produced model/findings. These public raw-byte entry points still need an independent
///   stored-output oracle for lexical decisions and exact document coordinates; a valid range type
///   cannot choose that oracle. The literal hello@@ at origin one hundred must emit a located
///   finding at or after that origin and retain its full reviewed result snapshot.
/// State: [talkbank-parser-tests-offset-tests-state]
/// Concurrency: [talkbank-parser-tests-offset-tests-isolation]
#[test]
fn test_error_offset_in_word() -> Result<(), TestError> {
    let parser = make_parser()?;
    let errors = ErrorCollector::new();
    let word = parser.parse_word("hello@@", 100, &errors).into_option();

    // Require a real diagnostic before checking its document coordinates.
    let error_vec = errors.into_vec();
    let first = error_vec
        .first()
        .expect("the authored malformed fragment must report a diagnostic");
    let start = first.location.span().expect("located diagnostic").start();
    assert!(start >= 100, "diagnostic before fragment origin: {start}");
    insta::with_settings!({
        snapshot_suffix => "TreeSitter"
    }, {
        insta::assert_debug_snapshot!((word, error_vec));
    });
    Ok(())
}

/// Tests error offset in main tier.
/// Guards: Malformed main-tier findings retain their actual fragment origin.
/// Kind: transcript
/// Not a type: Fragment admission binds source slices and admitted origins before rebasing its
///   produced model/findings. These public raw-byte entry points still need an independent
///   stored-output oracle for lexical decisions and exact document coordinates; a valid range type
///   cannot choose that oracle. The supplied CHI tier containing an unmatched closing brace at
///   origin five hundred must retain located findings and the full reviewed result snapshot.
/// State: [talkbank-parser-tests-offset-tests-state]
/// Concurrency: [talkbank-parser-tests-offset-tests-isolation]
#[test]
fn test_error_offset_in_main_tier() -> Result<(), TestError> {
    let parser = make_parser()?;
    let errors = ErrorCollector::new();
    let main = parser
        .parse_main_tier("*CHI:\thello } .", 500, &errors)
        .into_option();

    // Require a real diagnostic before checking its document coordinates.
    let error_vec = errors.into_vec();
    let first = error_vec
        .first()
        .expect("the authored malformed fragment must report a diagnostic");
    let start = first.location.span().expect("located diagnostic").start();
    assert!(start >= 500, "diagnostic before fragment origin: {start}");
    insta::with_settings!({
        snapshot_suffix => "TreeSitter"
    }, {
        insta::assert_debug_snapshot!((main, error_vec));
    });
    Ok(())
}
