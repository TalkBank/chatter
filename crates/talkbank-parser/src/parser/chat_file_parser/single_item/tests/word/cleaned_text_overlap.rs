//! Semantic checks for overlap markers in parsed word fragments.

use crate::model::{OverlapPointKind, WordContent};

use super::helpers::parse_word;

/// Guards: Interleaved overlap points retain their exact kind, index and source
///   while leaving the surrounding lexical text in order.
/// Kind: contract
/// Not a type: The lexer and visitor must assign these authored multibyte
///   glyphs and selective decimal suffixes to the right leaves and spans.
/// State: The linked grammar parses the embedded UTF-8 fragments.
/// Concurrency: Every case owns its model.
#[test]
fn overlap_markers_keep_their_source_during_lexical_projection() {
    use OverlapPointKind::{BottomOverlapBegin, BottomOverlapEnd, TopOverlapBegin, TopOverlapEnd};
    for (source, clean, expected) in [
        ("⌊hello", "hello", &[(BottomOverlapBegin, None, "⌊")][..]),
        (
            "ye⌉2⌊3:s",
            "yes",
            &[
                (TopOverlapEnd, Some(2), "⌉2"),
                (BottomOverlapBegin, Some(3), "⌊3"),
            ][..],
        ),
        (
            "w⌈or⌉d⌊te⌋st",
            "wordtest",
            &[
                (TopOverlapBegin, None, "⌈"),
                (TopOverlapEnd, None, "⌉"),
                (BottomOverlapBegin, None, "⌊"),
                (BottomOverlapEnd, None, "⌋"),
            ][..],
        ),
        (
            "Yeah⌋⌈2:",
            "Yeah",
            &[
                (BottomOverlapEnd, None, "⌋"),
                (TopOverlapBegin, Some(2), "⌈2"),
            ][..],
        ),
    ] {
        let word = parse_word(source).expect("authored overlap word");
        let markers: Vec<_> = word
            .content()
            .iter()
            .filter_map(|part| {
                let WordContent::OverlapPoint(point) = part else {
                    return None;
                };
                let span = point.location.span().expect("overlap came from the source");
                Some((
                    point.kind,
                    point.index.map(|index| index.get()),
                    &source[span.to_range()],
                ))
            })
            .collect();
        assert_eq!(markers, expected, "{source}");
        assert_eq!(word.cleaned_text(), clean, "{source}");
        assert_eq!(word.to_chat(), source);
    }
}
