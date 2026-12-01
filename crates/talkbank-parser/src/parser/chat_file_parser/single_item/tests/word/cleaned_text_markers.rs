//! Test module for cleaned text markers in `talkbank-chat`.
//!
//! These tests document expected behavior and regressions.

use super::helpers::parse_word;

/// Verifies form-type suffixes are excluded from cleaned text.
/// Guards: Form suffix bytes are absent from the lexical projection.
/// Kind: contract
/// Not a type: Word parsing admits actual source-bound token structure before exposing raw and
///   cached cleaned projections. The gumma-at-c token must retain its raw spelling and produce
///   exactly gumma.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn form_type_excluded_from_cleaned_text() {
    let result = parse_word("gumma@c");

    let word = result.as_ref().expect("valid word specimen parses");
    assert_eq!(word.raw_text(), "gumma@c");
    assert_eq!(
        word.cleaned_text(),
        "gumma",
        "Form type marker @c should be excluded from cleaned_text"
    );
    assert!(!word.cleaned_text().contains('@'));
}

/// Verifies compound markers are excluded from cleaned text.
/// Guards: Compound structure joins lexical leaves without the plus marker.
/// Kind: contract
/// Not a type: Word parsing admits actual source-bound token structure before exposing raw and
///   cached cleaned projections. The ice-plus-cream token must retain raw syntax and produce
///   exactly icecream.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn compound_markers_excluded_from_cleaned_text() {
    let result = parse_word("ice+cream");

    let word = result.as_ref().expect("valid word specimen parses");
    assert_eq!(word.raw_text(), "ice+cream");
    assert_eq!(
        word.cleaned_text(),
        "icecream",
        "Compound marker + should be excluded from cleaned_text"
    );
    assert!(!word.cleaned_text().contains('+'));
}

/// Verifies prosodic lengthening markers are excluded from cleaned text.
/// Guards: Prosodic lengthening leaves no colon in lexical text.
/// Kind: contract
/// Not a type: Word parsing admits actual source-bound token structure before exposing raw and
///   cached cleaned projections. The bana-colon-nas token must retain raw syntax and produce
///   exactly bananas.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn lengthening_excluded_from_cleaned_text() {
    let result = parse_word("bana:nas");

    let word = result.as_ref().expect("valid word specimen parses");
    assert_eq!(word.raw_text(), "bana:nas");
    assert_eq!(
        word.cleaned_text(),
        "bananas",
        "Lengthening colon should be excluded from cleaned_text"
    );
    assert!(!word.cleaned_text().contains(':'));
}
