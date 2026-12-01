// ASCII-only position conversion regression tests.

use crate::position_conversion::{assert_offset_to_position, assert_position_to_offset};

/// Verify byte-to-position conversion on a single ASCII line.
/// Guards: ASCII single-line byte positions retain their identical protocol columns.
/// Kind: boundary
/// Not a type: LineIndex borrows its exact source and protocol conversion resolves raw UTF-16
///   positions at the admission edge. Wire offsets and surrogate interiors remain external numeric
///   inputs with explicit rounding and clamping policy. The hello-world offsets zero five and six
///   must remain on line zero with those same columns.
/// State: none
/// Concurrency: none
#[test]
fn test_ascii_single_line_offset_to_position() {
    let text = "hello world";

    for (offset, line, character) in [(0, 0, 0), (5, 0, 5), (6, 0, 6)] {
        assert_offset_to_position(text, offset, line, character);
    }
}

/// Verify byte-to-position conversion across ASCII newlines.
/// Guards: ASCII line transitions map byte offsets onto the correct zero-based lines.
/// Kind: boundary
/// Not a type: LineIndex borrows its exact source and protocol conversion resolves raw UTF-16
///   positions at the admission edge. Wire offsets and surrogate interiors remain external numeric
///   inputs with explicit rounding and clamping policy. The line1 line2 line3 source must match all
///   five explicit newline and interior-word landmarks.
/// State: none
/// Concurrency: none
#[test]
fn test_ascii_multiline_offset_to_position() {
    let text = "line1\nline2\nline3";

    for (offset, line, character) in [(0, 0, 0), (5, 0, 5), (6, 1, 0), (9, 1, 3), (12, 2, 0)] {
        assert_offset_to_position(text, offset, line, character);
    }
}

/// Verify position-to-byte conversion across ASCII-only content.
/// Guards: ASCII multiline incoming positions recover exact source offsets.
/// Kind: boundary
/// Not a type: LineIndex borrows its exact source and protocol conversion resolves raw UTF-16
///   positions at the admission edge. Wire offsets and surrogate interiors remain external numeric
///   inputs with explicit rounding and clamping policy. The five listed line-column pairs across
///   three lines must return offsets zero five six nine and twelve.
/// State: none
/// Concurrency: none
#[test]
fn test_ascii_position_to_offset() {
    let text = "line1\nline2\nline3";

    for (line, character, expected_offset) in
        [(0, 0, 0), (0, 5, 5), (1, 0, 6), (1, 3, 9), (2, 0, 12)]
    {
        assert_position_to_offset(text, line, character, expected_offset);
    }
}
