// Unicode position conversion regression tests.

use crate::position_conversion::{assert_offset_to_position, assert_position_to_offset};

/// Verify conversion behavior around 4-byte emoji.
/// Guards: Byte offsets around an emoji project into UTF-16 columns.
/// Kind: boundary
/// Not a type: LineIndex borrows its exact source and protocol conversion resolves raw UTF-16
///   positions at the admission edge. Wire offsets and surrogate interiors remain external numeric
///   inputs with explicit rounding and clamping policy. The hello emoji world byte positions 0 6 10
///   and 11 must map to columns 0 6 8 and 9.
/// State: none
/// Concurrency: none
#[test]
fn test_emoji_offset_to_position() {
    let text = "hello 😀 world";

    for (offset, line, character) in [(0, 0, 0), (6, 0, 6), (10, 0, 8), (11, 0, 9)] {
        assert_offset_to_position(text, offset, line, character);
    }
}

/// Verify reverse conversion around emoji boundaries.
/// Guards: UTF-16 positions around an emoji recover exact UTF-8 byte boundaries.
/// Kind: boundary
/// Not a type: LineIndex borrows its exact source and protocol conversion resolves raw UTF-16
///   positions at the admission edge. Wire offsets and surrogate interiors remain external numeric
///   inputs with explicit rounding and clamping policy. The supplied columns 0 6 8 and 9 must
///   produce byte offsets 0 6 10 and 11.
/// State: none
/// Concurrency: none
#[test]
fn test_emoji_position_to_offset() {
    let text = "hello 😀 world";

    for (line, character, expected_offset) in [(0, 0, 0), (0, 6, 6), (0, 8, 10), (0, 9, 11)] {
        assert_position_to_offset(text, line, character, expected_offset);
    }
}

/// Verify conversion behavior around CJK characters.
/// Guards: Three-byte Chinese scalars each occupy one protocol column.
/// Kind: boundary
/// Not a type: LineIndex borrows its exact source and protocol conversion resolves raw UTF-16
///   positions at the admission edge. Wire offsets and surrogate interiors remain external numeric
///   inputs with explicit rounding and clamping policy. The hello Chinese source offsets 6 9 and 12
///   must project to columns 6 7 and 8.
/// State: none
/// Concurrency: none
#[test]
fn test_cjk_offset_to_position() {
    let text = "hello 中文 world";

    for (offset, line, character) in [(0, 0, 0), (6, 0, 6), (9, 0, 7), (12, 0, 8)] {
        assert_offset_to_position(text, offset, line, character);
    }
}

/// Verify reverse conversion around CJK boundaries.
/// Guards: Chinese protocol columns resolve through their actual three-byte encoding.
/// Kind: boundary
/// Not a type: LineIndex borrows its exact source and protocol conversion resolves raw UTF-16
///   positions at the admission edge. Wire offsets and surrogate interiors remain external numeric
///   inputs with explicit rounding and clamping policy. The supplied CJK columns 6 7 and 8 must
///   recover offsets 6 9 and 12.
/// State: none
/// Concurrency: none
#[test]
fn test_cjk_position_to_offset() {
    let text = "hello 中文 world";

    for (line, character, expected_offset) in [(0, 6, 6), (0, 7, 9), (0, 8, 12)] {
        assert_position_to_offset(text, line, character, expected_offset);
    }
}

/// Verify conversion behavior around two-byte accented characters.
/// Guards: An accented two-byte scalar occupies one UTF-16 unit.
/// Kind: boundary
/// Not a type: LineIndex borrows its exact source and protocol conversion resolves raw UTF-16
///   positions at the admission edge. Wire offsets and surrogate interiors remain external numeric
///   inputs with explicit rounding and clamping policy. The café source offsets zero three and five
///   must project to columns zero three and four.
/// State: none
/// Concurrency: none
#[test]
fn test_accented_offset_to_position() {
    let text = "café";

    for (offset, line, character) in [(0, 0, 0), (3, 0, 3), (5, 0, 4)] {
        assert_offset_to_position(text, offset, line, character);
    }
}

/// Verify reverse conversion around two-byte accented characters.
/// Guards: Accented protocol positions preserve the character boundary.
/// Kind: boundary
/// Not a type: LineIndex borrows its exact source and protocol conversion resolves raw UTF-16
///   positions at the admission edge. Wire offsets and surrogate interiors remain external numeric
///   inputs with explicit rounding and clamping policy. The café columns zero three and four must
///   resolve to byte offsets zero three and five.
/// State: none
/// Concurrency: none
#[test]
fn test_accented_position_to_offset() {
    let text = "café";

    for (line, character, expected_offset) in [(0, 0, 0), (0, 3, 3), (0, 4, 5)] {
        assert_position_to_offset(text, line, character, expected_offset);
    }
}

/// Verify mixed-width Unicode on a single line.
/// Guards: Mixed one two three and four-byte scalars share correct UTF-16 coordinates.
/// Kind: boundary
/// Not a type: LineIndex borrows its exact source and protocol conversion resolves raw UTF-16
///   positions at the admission edge. Wire offsets and surrogate interiors remain external numeric
///   inputs with explicit rounding and clamping policy. The actual a-é-Chinese-emoji-b source must
///   match its five explicitly listed byte-to-column landmarks.
/// State: none
/// Concurrency: none
#[test]
fn test_mixed_multibyte_offset_to_position() {
    let text = "a é 中 😀 b";

    for (offset, line, character) in [(0, 0, 0), (2, 0, 2), (5, 0, 4), (9, 0, 6), (14, 0, 9)] {
        assert_offset_to_position(text, offset, line, character);
    }
}
