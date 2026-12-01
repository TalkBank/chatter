// CHAT-specific position conversion regression tests.

use crate::position_conversion::assert_offset_to_position;

/// Verify offsets inside a CHAT line containing emoji.
/// Guards: CHAT prefixes and tabs contribute correctly to an emoji-bearing editor line.
/// Kind: boundary
/// Not a type: LineIndex borrows its exact source and protocol conversion resolves raw UTF-16
///   positions at the admission edge. Wire offsets and surrogate interiors remain external numeric
///   inputs with explicit rounding and clamping policy. The actual CHI hello-emoji line must match
///   four explicit source-byte and UTF-16 landmarks.
/// State: none
/// Concurrency: none
#[test]
fn test_chat_file_with_emoji() {
    let text = "@UTF8\n@Begin\n*CHI:\thello 😀 world .\n@End\n";

    for (offset, line, character) in [(13, 2, 0), (19, 2, 6), (25, 2, 12), (29, 2, 14)] {
        assert_offset_to_position(text, offset, line, character);
    }
}

/// Verify offsets inside a CHAT line containing CJK characters.
/// Guards: Chinese speech follows CHAT tier-prefix coordinates without byte-column confusion.
/// Kind: boundary
/// Not a type: LineIndex borrows its exact source and protocol conversion resolves raw UTF-16
///   positions at the admission edge. Wire offsets and surrogate interiors remain external numeric
///   inputs with explicit rounding and clamping policy. The actual CHI Chinese source must map its
///   line start and two lexical boundaries to the listed protocol columns.
/// State: none
/// Concurrency: none
#[test]
fn test_chat_file_with_cjk() {
    let text = "@UTF8\n*CHI:\t中文 .\n";

    for (offset, line, character) in [(6, 1, 0), (12, 1, 6), (15, 1, 7)] {
        assert_offset_to_position(text, offset, line, character);
    }
}
