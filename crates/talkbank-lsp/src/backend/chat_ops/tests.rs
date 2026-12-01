//! Unit tests for chat execute-command helpers.

use serde_json::json;

use super::format_bullet::handle_format_bullet_line;
use super::scoped_find::{test_build_matcher, test_find_matches_in_span, test_make_match};
use crate::backend::execute_commands::FormatBulletLineRequest;

/// Guards: Literal search projects an actual hit with its tier and speaker metadata.
/// Kind: boundary
/// Not a type: SearchDocument retains its exact source index and admits slice coordinates before
///   matching. Literal and regex matchers are distinct closed variants, and match projection
///   preserves the observed source offsets. The hello source must yield a line-zero main CHI match
///   after range admission.
/// State: none
/// Concurrency: none
#[test]
/// Plain-text scoped-find should produce a match on the expected line and tier.
fn scoped_find_plain_text() {
    let matcher = test_build_matcher("hello", false).unwrap();
    let text = "*CHI:\thello world .\n%mor:\tn|hello n|world .\n";
    let hits = test_find_matches_in_span(text, 0, text.len(), &matcher);
    assert!(!hits.is_empty());
    let (offset, len) = hits[0];
    let m = test_make_match(offset, len, "main", "CHI", text);
    let (range, tier, speaker) = m.expect("source-bound search match");
    assert_eq!(range.start.line, 0);
    assert_eq!(tier, "main");
    assert_eq!(speaker, "CHI");
}

/// Guards: Regex search preserves its actual matched source extent.
/// Kind: boundary
/// Not a type: SearchDocument retains its exact source index and admits slice coordinates before
///   matching. Literal and regex matchers are distinct closed variants, and match projection
///   preserves the observed source offsets. The hel-plus-o pattern over hello world must yield
///   exactly offset zero length five.
/// State: none
/// Concurrency: none
#[test]
/// Regex scoped-find should return the expected match span.
fn scoped_find_regex() {
    let matcher = test_build_matcher(r"hel+o", true).unwrap();
    let hits = test_find_matches_in_span("hello world", 0, 11, &matcher);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0], (0, 5));
}

/// Guards: Literal search follows adopted case-insensitive matching.
/// Kind: boundary
/// Not a type: SearchDocument retains its exact source index and admits slice coordinates before
///   matching. Literal and regex matchers are distinct closed variants, and match projection
///   preserves the observed source offsets. The HELLO query must find the mixed-case Hello source
///   once.
/// State: none
/// Concurrency: none
#[test]
/// Plain-text matching should be case-insensitive.
fn scoped_find_case_insensitive() {
    let matcher = test_build_matcher("HELLO", false).unwrap();
    let hits = test_find_matches_in_span("Hello World", 0, 11, &matcher);
    assert_eq!(hits.len(), 1);
}

/// Guards: An absent literal query returns an empty match population.
/// Kind: boundary
/// Not a type: SearchDocument retains its exact source index and admits slice coordinates before
///   matching. Literal and regex matchers are distinct closed variants, and match projection
///   preserves the observed source offsets. The zzzzz query over hello world must yield no matches
///   after valid span admission.
/// State: none
/// Concurrency: none
#[test]
/// Queries with no hits should return an empty match list.
fn scoped_find_no_matches() {
    let matcher = test_build_matcher("zzzzz", false).unwrap();
    let hits = test_find_matches_in_span("hello world", 0, 11, &matcher);
    assert!(hits.is_empty());
}

/// Guards: An admitted empty search range returns no literal matches.
/// Kind: boundary
/// Not a type: SearchDocument retains its exact source index and admits slice coordinates before
///   matching. Literal and regex matchers are distinct closed variants, and match projection
///   preserves the observed source offsets. The hello query restricted to source offset five
///   through five must yield an empty result.
/// State: none
/// Concurrency: none
#[test]
/// Empty spans should never produce matches.
fn scoped_find_empty_span() {
    let matcher = test_build_matcher("hello", false).unwrap();
    let hits = test_find_matches_in_span("hello", 5, 5, &matcher);
    assert!(hits.is_empty());
}

/// Guards: Literal search retains ordered repeated occurrences.
/// Kind: boundary
/// Not a type: SearchDocument retains its exact source index and admits slice coordinates before
///   matching. Literal and regex matchers are distinct closed variants, and match projection
///   preserves the observed source offsets. The two the occurrences must return exact offsets zero
///   and twelve with length three.
/// State: none
/// Concurrency: none
#[test]
/// Scoped-find should report repeated matches in left-to-right order.
fn scoped_find_multiple_matches() {
    let matcher = test_build_matcher("the", false).unwrap();
    let hits = test_find_matches_in_span("the cat and the dog", 0, 19, &matcher);
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0], (0, 3));
    assert_eq!(hits[1], (12, 3));
}

/// Guards: A match outside the admitted search slice remains absent.
/// Kind: boundary
/// Not a type: SearchDocument retains its exact source index and admits slice coordinates before
///   matching. Literal and regex matchers are distinct closed variants, and match projection
///   preserves the observed source offsets. The world query restricted to hello-space bytes zero
///   through six must yield no match.
/// State: none
/// Concurrency: none
#[test]
/// Search ranges should not leak beyond the end byte supplied to the matcher.
fn scoped_find_respects_span_boundary() {
    let matcher = test_build_matcher("world", false).unwrap();
    let hits = test_find_matches_in_span("hello world", 0, 6, &matcher);
    assert!(hits.is_empty());
}

/// Guards: Malformed regex syntax fails matcher admission.
/// Kind: boundary
/// Not a type: SearchDocument retains its exact source index and admits slice coordinates before
///   matching. Literal and regex matchers are distinct closed variants, and match projection
///   preserves the observed source offsets. The external open-bracket pattern must return an error
///   before searching source.
/// State: none
/// Concurrency: none
#[test]
/// Invalid regex input should be surfaced as an error.
fn scoped_find_invalid_regex_returns_error() {
    let result = test_build_matcher("[invalid", true);
    assert!(result.is_err());
}

/// Guards: Search result coordinates account for earlier multibyte text.
/// Kind: boundary
/// Not a type: SearchDocument retains its exact source index and admits slice coordinates before
///   matching. Literal and regex matchers are distinct closed variants, and match projection
///   preserves the observed source offsets. The byte-six hello match after café must project to
///   UTF-16 columns five through ten.
/// State: none
/// Concurrency: none
#[test]
/// BMP source characters occupy one UTF-16 unit even when UTF-8 uses more.
fn make_match_utf8_char_offset() {
    let text = "café hello\n";
    let m = test_make_match(6, 5, "main", "CHI", text);
    let (range, _, _) = m.expect("UTF-8 search match");
    assert_eq!(range.start.line, 0);
    assert_eq!(range.start.character, 5);
    assert_eq!(range.end.line, 0);
    assert_eq!(range.end.character, 10);
}

/// Guards: Bullet formatting preserves the typed timing request in its JSON representation.
/// Kind: boundary
/// Not a type: SearchDocument retains its exact source index and admits slice coordinates before
///   matching. Literal and regex matchers are distinct closed variants, and match projection
///   preserves the observed source offsets. The actual 1000-to-2500 CHI JSON request must render
///   the timing spelling and escaped speaker tab.
/// State: none
/// Concurrency: none
#[test]
/// Bullet formatting should preserve the timestamp range and speaker prefix.
fn format_bullet_output() {
    let request = serde_json::from_value::<FormatBulletLineRequest>(json!({
        "prev_ms": 1000,
        "current_ms": 2500,
        "speaker": "CHI",
    }))
    .unwrap();
    let result = handle_format_bullet_line(&request).unwrap();
    let output = serde_json::to_string(&result).unwrap();
    assert!(output.contains("1000_2500"));
    assert!(output.contains("*CHI:\\t"));
}

/// Guards: Case-insensitive literal matching preserves original Unicode byte spans and overlaps.
/// Kind: boundary
/// Not a type: SearchDocument retains its exact source index and admits slice coordinates before
///   matching. Literal and regex matchers are distinct closed variants, and match projection
///   preserves the observed source offsets. The accented dotted-I Kelvin overlapping-banana
///   literal-dot and empty-query cases must match their independent source-span tables.
/// State: none
/// Concurrency: none
#[test]
fn scoped_find_unicode_source_spans() {
    for (source, query, expected) in [
        ("éé", "é", vec![(0, 2), (2, 2)]),
        ("İ hello", "hello", vec![(3, 5)]),
        ("K", "k", vec![(0, 3)]),
        ("banana", "ana", vec![(1, 3), (3, 3)]),
        ("a.b", ".", vec![(1, 1)]),
        ("😀", "", vec![]),
    ] {
        let matcher = test_build_matcher(query, false).unwrap();
        assert_eq!(
            test_find_matches_in_span(source, 0, source.len(), &matcher),
            expected,
            "source={source:?}, query={query:?}"
        );
    }
}

/// Guards: Search selection projects a supplementary-plane hit through UTF-16.
/// Kind: boundary
/// Not a type: SearchDocument retains its exact source index and admits slice coordinates before
///   matching. Literal and regex matchers are distinct closed variants, and match projection
///   preserves the observed source offsets. The final emoji bytes eleven through fifteen must map
///   to columns eight through ten.
/// State: none
/// Concurrency: none
#[test]
fn scoped_find_utf16_selection() {
    let text = "😀 café 😀";
    let result = test_make_match(11, 4, "main", "CHI", text).unwrap();
    assert_eq!(result.0.start, tower_lsp::lsp_types::Position::new(0, 8));
    assert_eq!(result.0.end, tower_lsp::lsp_types::Position::new(0, 10));
}

/// Guards: Explicit empty regex retains real zero-width scalar-boundary matches.
/// Kind: boundary
/// Not a type: SearchDocument retains its exact source index and admits slice coordinates before
///   matching. Literal and regex matchers are distinct closed variants, and match projection
///   preserves the observed source offsets. The x-emoji source must yield exactly zero-width
///   matches at bytes zero one and five.
/// State: none
/// Concurrency: none
#[test]
fn scoped_find_explicit_regex_preserves_zero_width_matches() {
    let matcher = test_build_matcher("", true).unwrap();
    assert_eq!(
        test_find_matches_in_span("x😀", 0, 5, &matcher),
        vec![(0, 0), (1, 0), (5, 0)]
    );
}
