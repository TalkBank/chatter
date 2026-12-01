//! Picture field admission, wire admission and explicit line wrapping.

use super::{
    BulletContent, BulletContentPicture, BulletContentSegment, InvalidPictureFilename,
    PictureFilename,
};
use crate::model::{CommentContent, Header};

/// Guards: Picture filenames retain admitted case punctuation paths and exact wire spelling.
/// Kind: wire
/// Not a type: `PictureFilename` privately admits the grammar alphabet and typed segments carry it
///   through mutation. Five raw filename spellings must survive scalar segment and CHAT
///   serialization without normalization.
/// State: none
/// Concurrency: none
#[test]
fn picture_filename_preserves_the_existing_grammar_and_wire()
-> Result<(), Box<dyn std::error::Error>> {
    for spelling in ["a", "7", "Photo.JPG", "images/frame-01.png", "a_b.c'd/e-9"] {
        let filename = PictureFilename::new(spelling)
            .map_err(|error| format!("picture filename: {error:?}"))?;
        assert_eq!(filename.as_str(), spelling);
        assert_eq!(serde_json::to_value(&filename)?, spelling);
        assert_eq!(
            serde_json::from_value::<PictureFilename>(serde_json::json!(spelling))?,
            filename,
        );
        let segment = BulletContentSegment::from_picture_filename(filename);
        let wire = serde_json::json!({"type": "picture", "filename": spelling});
        assert_eq!(serde_json::to_value(&segment)?, wire);
        assert_eq!(
            serde_json::from_value::<BulletContentSegment>(wire)?,
            segment
        );
        assert_eq!(
            BulletContent::new(vec![segment]).to_chat_string(),
            format!("\u{15}%pic:\"{spelling}\"\u{15}"),
        );
    }
    Ok(())
}

/// Guards: Every containing picture route refuses empty and structurally unsafe filenames.
/// Kind: wire
/// Not a type: `PictureFilename` privately admits the grammar alphabet and typed segments carry it
///   through mutation. External JSON and constructor strings include leading punctuation quotes
///   controls NAK and physical line injection.
/// State: none
/// Concurrency: none
#[test]
fn picture_filename_rejects_delimiters_at_every_admission_boundary() {
    for spelling in [
        "",
        "/image.jpg",
        ".hidden",
        "-image",
        "_image",
        "'image",
        "é.jpg",
        "a b.jpg",
        "a\\b.jpg",
        "a\tb.jpg",
        "a\"b.jpg",
        "a\u{15}b.jpg",
        "a\rb.jpg",
        "a\nb.jpg",
        "a\r\nb.jpg",
        "a.jpg\n",
    ] {
        assert!(PictureFilename::new(spelling).is_err(), "{spelling:?}");
        assert!(
            BulletContentSegment::picture(spelling).is_err(),
            "{spelling:?}"
        );
        let picture = serde_json::json!({"filename": spelling});
        let segment = serde_json::json!({"type": "picture", "filename": spelling});
        let body = serde_json::json!({"segments": [segment]});
        let header = serde_json::json!({"type": "comment", "content": body});
        assert!(serde_json::from_value::<PictureFilename>(serde_json::json!(spelling)).is_err());
        assert!(serde_json::from_value::<BulletContentPicture>(picture).is_err());
        assert!(serde_json::from_value::<BulletContentSegment>(segment).is_err());
        assert!(serde_json::from_value::<BulletContent>(body).is_err());
        assert!(serde_json::from_value::<Header>(header).is_err());
    }
    assert_eq!(PictureFilename::new(""), Err(InvalidPictureFilename::Empty));
    assert_eq!(
        PictureFilename::new("a\nb.jpg"),
        Err(InvalidPictureFilename::InvalidCharacter {
            character: '\n',
            byte_offset: 1
        }),
    );
}

/// Guards: Replacing a picture with an admitted filename preserves multiline serialization.
/// Kind: wire
/// Not a type: `PictureFilename` privately admits the grammar alphabet and typed segments carry it
///   through mutation. The second.jpg and third.jpg payloads must survive header JSON and a typed
///   continuation.
/// State: none
/// Concurrency: none
#[test]
fn picture_mutation_and_continuation_keep_admitted_fields() -> Result<(), Box<dyn std::error::Error>>
{
    let mut picture = BulletContentPicture {
        filename: PictureFilename::new("first.jpg")
            .map_err(|error| format!("picture filename: {error:?}"))?,
    };
    picture.filename = PictureFilename::new("second.jpg")
        .map_err(|error| format!("replacement filename: {error:?}"))?;
    let header = Header::Comment {
        content: CommentContent::try_from_bullets(BulletContent::new(vec![
            BulletContentSegment::Picture(picture),
            BulletContentSegment::Continuation,
            BulletContentSegment::picture("third.jpg")
                .map_err(|error| format!("picture filename: {error:?}"))?,
        ]))
        .map_err(|error| format!("visible picture content: {error:?}"))?,
    };
    let wire = serde_json::to_value(&header)?;
    assert_eq!(serde_json::from_value::<Header>(wire)?, header);
    assert_eq!(
        header.to_chat(),
        "@Comment:\t\u{15}%pic:\"second.jpg\"\u{15}\n\t\u{15}%pic:\"third.jpg\"\u{15}",
    );
    Ok(())
}
