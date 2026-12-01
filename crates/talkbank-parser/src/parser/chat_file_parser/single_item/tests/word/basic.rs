//! Test module for basic in `talkbank-chat`.
//!
//! These tests document expected behavior and regressions.

use crate::model::{FormType, WordLanguageMarker};

use super::helpers::{parse_word, snapshot};

/// A CA prosody arrow immediately before `@s` must not corrupt the
/// language-marker parse, `@s` here is `Shortcut`, not Explicit.
/// `@s` is a language marker, not a form-type, so `form_type` stays None.
/// Guards: CA prosody before at-s preserves shortcut-language identity.
/// Kind: contract
/// Not a type: Word parsing admits actual source-bound token structure before exposing raw and
///   cached cleaned projections. The dona up-arrow at-s bytes must yield Shortcut with no form-type
///   suffix.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn dona_with_ca_arrow_at_s_parses_as_shortcut_language_marker() {
    let result = parse_word("dona↑@s");

    let word = match &result {
        Ok(w) => w,
        Err(errors) => panic!("expected parse success for 'dona↑@s', got errors: {errors:?}"),
    };

    assert_eq!(
        word.language_marker().cloned(),
        Some(WordLanguageMarker::Shortcut)
    );
    assert_eq!(word.form_type().cloned(), None);
}

/// Rejects empty input as an invalid word.
/// Guards: An empty word fragment produces its recorded rejection.
/// Kind: contract
/// Not a type: Word parsing admits actual source-bound token structure before exposing raw and
///   cached cleaned projections. The zero-byte word input must retain the precise diagnostic
///   boundary result.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn error_empty_word() {
    let result = parse_word("");

    snapshot("word_parsing_tests__error_empty_word", &result);
}

/// Parses a standard form-type marker (for example `@b`) and keeps cleaned text lexical.
/// Guards: A standard form suffix preserves raw text and lexical cleaning.
/// Kind: contract
/// Not a type: Word parsing admits actual source-bound token structure before exposing raw and
///   cached cleaned projections. The hello-at-b bytes must yield FormType B with cleaned hello and
///   no language marker.
/// State: An embedded word fragment is parsed by the linked grammar.
/// Concurrency: The parser and word are local.
#[test]
fn word_with_form_type() {
    let result = parse_word("hello@b");

    let word = result.as_ref().expect("valid word specimen parses");
    assert_eq!(word.raw_text(), "hello@b");
    assert_eq!(word.cleaned_text(), "hello");
    assert_eq!(word.form_type().cloned(), Some(FormType::B));

    assert!(word.language_marker().is_none());
}

/// Rejects unknown form-type markers.
/// Guards: An unknown form suffix retains its exact rejection.
/// Kind: contract
/// Not a type: Word parsing admits actual source-bound token structure before exposing raw and
///   cached cleaned projections. The hello-at-z bytes must report the recorded InvalidFormType
///   finding and extent.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn error_invalid_form_type() {
    let result = parse_word("hello@z");

    snapshot("word_parsing_tests__error_invalid_form_type", &result);
}

/// Rejects dangling `@` markers with no form-type payload.
/// Guards: A dangling form sigil retains its exact rejection.
/// Kind: contract
/// Not a type: Word parsing admits actual source-bound token structure before exposing raw and
///   cached cleaned projections. The hello-at-sign bytes must preserve missing-payload diagnostics
///   at the source boundary.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn error_missing_form_type() {
    let result = parse_word("hello@");

    snapshot("word_parsing_tests__error_missing_form_type", &result);
}

/// Parses user-defined form markers and preserves the custom label.
/// Guards: Custom form admission retains its exact checked label.
/// Kind: contract
/// Not a type: Word parsing admits actual source-bound token structure before exposing raw and
///   cached cleaned projections. The is-at-z-colon-foo spelling must create the typed custom foo
///   payload.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn user_defined_form_preserves_label() {
    let result = parse_word("is@z:foo");

    match &result {
        Ok(word) => {
            assert_eq!(
                word.form_type().cloned(),
                Some(FormType::UserDefined(
                    talkbank_model::FormLabel::new("foo").unwrap()
                ))
            );
        }
        Err(errors) => {
            panic!("Expected parse success for @z:foo, got errors: {errors:?}");
        }
    }
}
