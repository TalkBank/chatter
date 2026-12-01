//! `%x...` bullet-content serialization tests.
//!
//! These tests protect roundtrip formatting of inline timing bullets, picture
//! markers, and continuation boundaries in free-form dependent-tier text.

use super::{BulletContent, BulletContentSegment};

/// Serializes plain text with no embedded bullets.
/// Guards: A plain bullet-content segment writes its text exactly.
/// Kind: wire
/// Not a type: Typed segment variants separate raw text from media picture and continuation
///   structure. The serializer must preserve hello world without adding structural delimiters.
/// State: none
/// Concurrency: none
#[test]
fn test_plain_text() -> Result<(), Box<dyn std::error::Error>> {
    let content = BulletContent::from_text("hello world")
        .map_err(|error| format!("physical-line text: {error:?}"))?;
    assert_eq!(content.to_chat_string(), "hello world");
    Ok(())
}

/// Serializes mixed text and one embedded timing bullet.
///
/// Spaces are canonical delimiters that the model does not store inside text
/// runs (see `write_chat`): a text segment carries no leading/trailing
/// delimiter space, and the serializer re-inserts exactly one space between
/// consecutive content items. The input segments therefore hold no boundary
/// spaces; the canonical single-space output is unchanged.
/// Guards: Text surrounding one media bullet receives canonical delimiter spaces.
/// Kind: wire
/// Not a type: Typed segment variants separate raw text from media picture and continuation
///   structure. The typed segments must serialize exact NAK delimiters and the `1000_2000` interval.
/// State: none
/// Concurrency: none
#[test]
fn test_text_with_bullet() -> Result<(), Box<dyn std::error::Error>> {
    let content = BulletContent::new(vec![
        BulletContentSegment::text("text before")
            .map_err(|error| format!("physical-line text: {error:?}"))?,
        BulletContentSegment::bullet(1000, 2000),
        BulletContentSegment::text("text after")
            .map_err(|error| format!("physical-line text: {error:?}"))?,
    ]);
    assert_eq!(
        content.to_chat_string(),
        "text before \u{0015}1000_2000\u{0015} text after"
    );
    Ok(())
}

/// Serializes mixed text with multiple embedded timing bullets.
///
/// Text runs carry no boundary delimiter spaces (see `test_text_with_bullet`);
/// the serializer joins each content item with one canonical space.
/// Guards: Several media bullets retain sequence and canonical spacing.
/// Kind: wire
/// Not a type: Typed segment variants separate raw text from media picture and continuation
///   structure. Two distinct long timestamp intervals must survive text interleaving in order.
/// State: none
/// Concurrency: none
#[test]
fn test_multiple_bullets() -> Result<(), Box<dyn std::error::Error>> {
    let content = BulletContent::new(vec![
        BulletContentSegment::text("this is junk")
            .map_err(|error| format!("physical-line text: {error:?}"))?,
        BulletContentSegment::bullet(2_051_689, 2_052_652),
        BulletContentSegment::text("and more")
            .map_err(|error| format!("physical-line text: {error:?}"))?,
        BulletContentSegment::bullet(2_062_689, 2_063_652),
    ]);
    assert_eq!(
        content.to_chat_string(),
        "this is junk \u{0015}2051689_2052652\u{0015} and more \u{0015}2062689_2063652\u{0015}"
    );
    Ok(())
}

/// Serializes `%pic` picture references inside bullet content.
///
/// The text run carries no trailing delimiter space; the serializer inserts
/// the single canonical space before the picture marker.
/// Guards: A picture segment writes quoted filename syntax after text.
/// Kind: wire
/// Not a type: Typed segment variants separate raw text from media picture and continuation
///   structure. The photo.jpg payload must emit the exact percent-pic wrapper and NAK bytes.
/// State: none
/// Concurrency: none
#[test]
fn test_picture_reference() -> Result<(), Box<dyn std::error::Error>> {
    let content = BulletContent::new(vec![
        BulletContentSegment::text("see image:")
            .map_err(|error| format!("physical-line text: {error:?}"))?,
        BulletContentSegment::picture("photo.jpg")
            .map_err(|error| format!("picture filename: {error:?}"))?,
    ]);
    assert_eq!(
        content.to_chat_string(),
        "see image: \u{0015}%pic:\"photo.jpg\"\u{0015}"
    );
    Ok(())
}

/// Preserves continuation newlines and tab indentation markers.
/// Guards: Continuation segments write newline and tab between text runs.
/// Kind: wire
/// Not a type: Typed segment variants separate raw text from media picture and continuation
///   structure. The first-line and second-line payloads require one LF-tab transition without an
///   extra space.
/// State: none
/// Concurrency: none
#[test]
fn test_continuation_preserved() -> Result<(), Box<dyn std::error::Error>> {
    let content = BulletContent::new(vec![
        BulletContentSegment::text("first line")
            .map_err(|error| format!("physical-line text: {error:?}"))?,
        BulletContentSegment::continuation(),
        BulletContentSegment::text("second line")
            .map_err(|error| format!("physical-line text: {error:?}"))?,
    ]);
    assert_eq!(content.to_chat_string(), "first line\n\tsecond line");
    Ok(())
}

/// Emptiness is what the content writes, judged by the header-content rule:
/// whitespace and continuations are not content, so a `%com` holding only a
/// continuation is empty (E756), exactly as an `@Comment` holding it is
/// blank; a bullet or a picture writes a visible delimiter and is content.
/// Guards: Content emptiness agrees with the projected header-content classifier.
/// Kind: contract
/// Not a type: Typed segment variants separate raw text from media picture and continuation
///   structure. Empty whitespace continuation bullet and picture populations must agree with their
///   observable written text.
/// State: none
/// Concurrency: none
#[test]
fn emptiness_is_what_the_content_writes() -> Result<(), Box<dyn std::error::Error>> {
    use crate::model::HeaderContent;
    let empty = [
        BulletContent::empty(),
        BulletContent::from_text("").map_err(|error| format!("physical-line text: {error:?}"))?,
        BulletContent::from_text(" \t")
            .map_err(|error| format!("physical-line text: {error:?}"))?,
        BulletContent::new(vec![BulletContentSegment::continuation()]),
        BulletContent::new(vec![
            BulletContentSegment::continuation(),
            BulletContentSegment::continuation(),
        ]),
    ];
    let content = [
        BulletContent::from_text("x").map_err(|error| format!("physical-line text: {error:?}"))?,
        BulletContent::new(vec![BulletContentSegment::bullet(0, 10)]),
        BulletContent::new(vec![
            BulletContentSegment::picture("a.jpg")
                .map_err(|error| format!("picture filename: {error:?}"))?,
        ]),
        BulletContent::new(vec![
            BulletContentSegment::continuation(),
            BulletContentSegment::text("late")
                .map_err(|error| format!("physical-line text: {error:?}"))?,
        ]),
    ];
    for payload in empty {
        let written = payload.to_chat_string();
        assert!(payload.is_empty(), "{written:?}");
        assert_eq!(HeaderContent::classify(&written), HeaderContent::Blank);
    }
    for payload in content {
        let written = payload.to_chat_string();
        assert!(!payload.is_empty(), "{written:?}");
        assert!(matches!(
            HeaderContent::classify(&written),
            HeaderContent::Text(_)
        ));
    }
    Ok(())
}
