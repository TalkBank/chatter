// Roundtrip byte-offset and position conversion tests.

use crate::position_conversion::assert_roundtrip_offsets;

/// Verify roundtrip conversion on ASCII text.
/// Guards: Selected ASCII boundaries survive outgoing and incoming protocol conversion.
/// Kind: boundary
/// Not a type: LineIndex borrows its exact source and protocol conversion resolves raw UTF-16
///   positions at the admission edge. Wire offsets and surrogate interiors remain external numeric
///   inputs with explicit rounding and clamping policy. The actual three-line hello source must
///   preserve each of its eight supplied source offsets through both public APIs.
/// State: none
/// Concurrency: none
#[test]
fn test_roundtrip_ascii() {
    let text = "hello world\nline two\nline three";
    assert_roundtrip_offsets(text, &[0, 5, 6, 11, 12, 20, 21, 31]);
}

/// Verify roundtrip conversion around emoji boundaries.
/// Guards: Supplementary-plane boundaries remain invertible across multiple lines.
/// Kind: boundary
/// Not a type: LineIndex borrows its exact source and protocol conversion resolves raw UTF-16
///   positions at the admission edge. Wire offsets and surrogate interiors remain external numeric
///   inputs with explicit rounding and clamping policy. The actual hello and triple-emoji lines
///   must preserve eleven selected valid byte boundaries through UTF-16 conversion.
/// State: none
/// Concurrency: none
#[test]
fn test_roundtrip_emoji() {
    let text = "hello 😀 world\n😀😀😀\nend";
    assert_roundtrip_offsets(text, &[0, 6, 10, 11, 16, 17, 21, 25, 29, 30, 33]);
}

/// Verify roundtrip conversion around CJK boundaries.
/// Guards: Chinese boundaries remain invertible before and after ASCII lines.
/// Kind: boundary
/// Not a type: LineIndex borrows its exact source and protocol conversion resolves raw UTF-16
///   positions at the admission edge. Wire offsets and surrogate interiors remain external numeric
///   inputs with explicit rounding and clamping policy. The actual Chinese-test hello world source
///   must preserve its ten selected valid byte boundaries through both public conversions.
/// State: none
/// Concurrency: none
#[test]
fn test_roundtrip_cjk() {
    let text = "中文测试\nhello\n世界";
    assert_roundtrip_offsets(text, &[0, 3, 6, 9, 12, 13, 18, 19, 22, 25]);
}
