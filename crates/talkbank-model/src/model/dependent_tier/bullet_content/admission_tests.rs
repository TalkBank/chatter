//! Constructor and wire boundaries for plain text within bullet-aware content.
use super::{
    BulletContent, BulletContentSegment, BulletContentText, BulletTextLiteral, InvalidBulletText,
};
use crate::model::{CommentContent, CommentTextError, Header, HeaderContent};

/// Guards: Every text constructor rejects the first structural byte at its byte offset.
/// Kind: boundary
/// Not a type: Private physical-line text admission excludes line breaks and media delimiters
///   before structural composition. Raw LF CR CRLF multibyte and NAK specimens must select the same
///   precise rejection before ownership.
/// State: none
/// Concurrency: none
#[test]
fn bullet_text_constructors_refuse_structural_bytes() -> Result<(), Box<dyn std::error::Error>> {
    for (text, expected) in [
        (
            "note\n*CHI:\tfoo .",
            InvalidBulletText::LineBreak { byte_offset: 4 },
        ),
        (
            "note\rnext",
            InvalidBulletText::LineBreak { byte_offset: 4 },
        ),
        (
            "note\r\nnext",
            InvalidBulletText::LineBreak { byte_offset: 4 },
        ),
        ("é\nnext", InvalidBulletText::LineBreak { byte_offset: 2 }),
        (
            "note \u{15}0_10\u{15}",
            InvalidBulletText::MediaDelimiter { byte_offset: 5 },
        ),
        (
            "note \u{15}%pic:\"a.jpg\"\u{15}",
            InvalidBulletText::MediaDelimiter { byte_offset: 5 },
        ),
        (
            "é\u{15}\nnext",
            InvalidBulletText::MediaDelimiter { byte_offset: 2 },
        ),
    ] {
        let error = BulletContentText::new(text)
            .err()
            .ok_or("expected an error, found a success")?;
        assert_eq!(error, expected);
        assert_eq!(error.byte_offset(), expected.byte_offset());
        assert_eq!(BulletTextLiteral::new(text), Err(expected));
        assert_eq!(BulletContentSegment::text(text), Err(expected));
        assert_eq!(BulletContent::from_text(text), Err(expected));
        assert_eq!(
            CommentContent::try_from_text(text),
            Err(CommentTextError::Text(expected))
        );
        assert_eq!(
            CommentContent::from_content(
                HeaderContent::admit(text).map_err(|error| format!("nonblank: {error:?}"))?
            ),
            Err(expected)
        );
    }
    Ok(())
}

/// Guards: Recursive JSON admission rejects text that injects CHAT structure.
/// Kind: wire
/// Not a type: Private physical-line text admission excludes line breaks and media delimiters
///   before structural composition. External segment body and comment-header objects must all honor
///   physical-line text admission.
/// State: none
/// Concurrency: none
#[test]
fn text_wire_refuses_structural_bytes_at_every_containing_boundary() {
    for text in [
        "note\n*CHI:\tfoo .",
        "note\rnext",
        "note\r\nnext",
        "note\n",
        "note\r",
        "note \u{15}0_10\u{15}",
        "note \u{15}%pic:\"a.jpg\"\u{15}",
        "note\u{15}",
    ] {
        let raw = serde_json::json!({"text": text});
        let segment = serde_json::json!({"type": "text", "text": text});
        let body = serde_json::json!({"segments": [segment]});
        let header = serde_json::json!({"type": "comment", "content": body});
        assert!(serde_json::from_value::<BulletContentText>(raw).is_err());
        assert!(serde_json::from_value::<BulletContentSegment>(segment).is_err());
        assert!(serde_json::from_value::<BulletContent>(body).is_err());
        assert!(serde_json::from_value::<Header>(header).is_err());
    }
}

/// Guards: Admitted Unicode tabs and literal escapes retain exact text and JSON shape.
/// Kind: wire
/// Not a type: Private physical-line text admission excludes line breaks and media delimiters
///   before structural composition. Raw strings containing escaped notation must remain lexical
///   while whitespace-only comments still fail blank admission.
/// State: none
/// Concurrency: none
#[test]
fn bullet_text_admission_preserves_text_and_wire_shape() -> Result<(), Box<dyn std::error::Error>> {
    const STATIC_TEXT: BulletContentText =
        BulletContentText::from_literal(match BulletTextLiteral::new("note\\ncontinued") {
            Ok(text) => text,
            Err(_) => panic!("literal contains no structural CHAT byte"),
        });
    assert_eq!(STATIC_TEXT.as_str(), "note\\ncontinued");
    for text in [
        "",
        " \t",
        "café",
        "note\\n*CHI:\\tfoo .",
        "one\ttwo",
        "note\\u0015",
    ] {
        let admitted =
            BulletContentText::new(text).map_err(|error| format!("plain text: {error:?}"))?;
        assert_eq!(admitted.as_str(), text);
        let wire = serde_json::to_value(&admitted)
            .map_err(|error| format!("serialize text: {error:?}"))?;
        assert_eq!(wire, serde_json::json!({"text": text}));
        assert_eq!(
            serde_json::from_value::<BulletContentText>(wire)
                .map_err(|error| format!("read text: {error:?}"))?,
            admitted
        );
        let content = BulletContent::from_text_content(admitted);
        assert_eq!(content.to_chat_string(), text);
    }
    assert!(matches!(
        CommentContent::try_from_text(" \t"),
        Err(CommentTextError::Blank(_))
    ));
    Ok(())
}

/// Guards: Typed comment segments preserve timing pictures and physical continuation through JSON.
/// Kind: wire
/// Not a type: Private physical-line text admission excludes line breaks and media delimiters
///   before structural composition. The combined serializer must retain both NAK wrappers and the
///   LF-tab boundary.
/// State: none
/// Concurrency: none
#[test]
fn typed_media_and_continuation_survive_comment_wire_admission()
-> Result<(), Box<dyn std::error::Error>> {
    let content = CommentContent::try_from_bullets(BulletContent::new(vec![
        BulletContentSegment::text("first").map_err(|error| format!("plain text: {error:?}"))?,
        BulletContentSegment::bullet(0, 10),
        BulletContentSegment::picture("a.jpg")
            .map_err(|error| format!("picture filename: {error:?}"))?,
        BulletContentSegment::Continuation,
        BulletContentSegment::text("second").map_err(|error| format!("plain text: {error:?}"))?,
    ]))
    .map_err(|error| format!("visible content: {error:?}"))?;
    let wire =
        serde_json::to_value(&content).map_err(|error| format!("serialize comment: {error:?}"))?;
    let restored: CommentContent = serde_json::from_value(wire)
        .map_err(|error| format!("admit typed structure: {error:?}"))?;
    assert_eq!(restored, content);
    assert_eq!(
        restored.as_bullet_content().to_chat_string(),
        "first \u{15}0_10\u{15} \u{15}%pic:\"a.jpg\"\u{15}\n\tsecond"
    );
    Ok(())
}
