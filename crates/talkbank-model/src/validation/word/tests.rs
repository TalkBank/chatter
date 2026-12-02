//! Word-level validation for states NO PARSE PRODUCES.
//!
//! # Why the rest of this file left
//!
//! It held thirty-odd tests that built a `Word` by hand and asserted a rule
//! against it: a raw text `"+word"` beside a content list
//! `[CompoundMarker, Text("word")]`, with nothing forcing the two to agree.
//! That is the input stated twice, and the coverage it produced was
//! fabrication-backed: the validator ran, the regions counted as covered, and
//! no CHAT text was ever read. Those rules now run over words the PARSER built,
//! in `talkbank-parser-tests`. Not because a test here cannot parse: an
//! integration test under `tests/` with a dev-dependency cycle can, as
//! `talkbank-derive` does. A `#[cfg(test)] mod` in `src/` cannot, because the
//! lib-test target is a second instantiation of this crate, and that is where
//! these were.
//!
//! Migrating them found two things no hand-built version could:
//!
//! - `+word` does not parse as a word under the CANONICAL parser, by either
//!   route, so there E232 fires only on a `Word` a test made; the re2c backend
//!   builds it and reports E232. That matches what `UNDEMONSTRATED` records,
//!   and is now measured rather than remembered. E232's message is pinned in
//!   `talkbank-parser-tests` through the re2c backend over a whole file, the
//!   one route from CHAT text to it; the `insta` snapshot over a hand-built
//!   `Word` that used to pin it here is gone.
//! - `:test` does not reach E246. A leading `:` is a separator glued to what
//!   follows, which is E765, as `spec/rules/E246` records in its first
//!   example since 2026-09-05. The deleted test asserted the older reading,
//!   and could keep doing so because it built a `Word` carrying a leading
//!   `Lengthening` that no parse produces.
//! - `Word::simple("un+do")` carries no `CompoundMarker`, so the deleted
//!   `test_valid_compound` never reached the check it was named for.
//!
//! # What is left, and why it belongs here
//!
//! These rules guard `Word` values that no parser can build, so no parse-backed
//! test can reach them and there is nothing to migrate:
//!
//! - E243: word TEXT carrying a space, tab, newline or bullet byte. Whitespace
//!   is what separates words, so a parsed `Word` never contains it; this rule
//!   exists for the `%wor` export path and for deserialization.
//! - E251/E253: a `Word` with an EMPTY content list. A parse always produces
//!   content; the reachable route is `serde`, which is how the E251 test builds
//!   its fixture.
//!
//! These stay hand-built ON PURPOSE, and that is the difference between the
//! fabrication that left and the fabrication that remains: the state under test
//! is genuinely unreachable from CHAT, so building it is the only way to reach
//! the rule at all.
//!
//! CHAT references:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Words>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Word_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Compounds>
//! - <https://talkbank.org/0info/manuals/CHAT.html#PrimaryStress_Element>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Lengthening_Marker>
//! - <https://talkbank.org/0info/manuals/CHAT.html#WordInternalPause_Marker>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Language_Switching>

use crate::model::{LanguageCode, Word, WordContent, WordContents};
use crate::validation::{Validate, ValidationContext};
use crate::{ErrorCollector, ParseError};
use serde_json;

/// Validates one word under a caller-controlled language/CA context.
///
/// Tests use this helper to keep fixtures focused on token structure instead of
/// repeating `ValidationContext` and sink wiring.
fn run_word_validation(
    word: &Word,
    tier_language: Option<&LanguageCode>,
    declared_languages: &[LanguageCode],
    ca_mode: crate::validation::ConversationMode,
) -> Vec<ParseError> {
    let context = ValidationContext::builder()
        .with_languages(crate::model::DeclaredLanguages::new(
            declared_languages.to_vec(),
        ))
        .with_conversation_mode(ca_mode)
        .build()
        .with_tier_language(tier_language.cloned());
    let errors = ErrorCollector::new();
    word.validate(&context, &errors);
    errors.into_vec()
}

/// Rejects words whose parsed content list is unexpectedly empty.
///
/// `E253` protects downstream logic that assumes each word has at least one
/// semantic element.
/// Guards: An empty raw content list reports missing word structure.
/// Kind: boundary
/// Not a type: Raw and imported Word values precede contextual validation and intentionally retain
///   malformed input for diagnostics. Public mutation can replace content with an empty recovery
///   list before validation.
/// State: none
/// Concurrency: none
#[test]
fn test_e253_empty_word_content_list() -> Result<(), crate::model::WrittenWordRefusal> {
    let word = Word::new(
        crate::Location::Unlocated,
        crate::WordText::from(crate::word_text!("test")),
    )
    .with_content(WordContents::default())?;
    let errors = run_word_validation(
        &word,
        None,
        &[],
        crate::validation::ConversationMode::Standard,
    );

    assert!(
        errors.iter().any(|e| e.code.as_str() == "E253"),
        "Expected E253 error for empty word content list, got: {errors:#?}"
    );
    Ok(())
}

/// Deserialization admits empty text; validation must reject both textual
/// content variants, while accepting their non-empty counterparts. A
/// shortening's text is a `text` item between its parentheses.
/// Guards: Imported empty textual variants report E251 and nonempty counterparts pass.
/// Kind: wire
/// Not a type: Raw and imported Word values precede contextual validation and intentionally retain
///   malformed input for diagnostics. JSON empty strings cross text and phonetic recovery
///   admission before contextual validation.
/// State: none
/// Concurrency: none
#[test]
fn test_e251_deserialized_word_content() -> Result<(), serde_json::Error> {
    for kind in ["text", "phonetic"] {
        for text in ["", "test"] {
            let content: WordContent = serde_json::from_value(serde_json::json!({
                "type": kind,
                "content": text,
            }))?;
            let errors = ErrorCollector::new();
            content.validate(&ValidationContext::new(), &errors);
            let codes: Vec<_> = errors.into_vec().into_iter().map(|e| e.code).collect();
            let expected = if text.is_empty() {
                vec![crate::ErrorCode::EmptyWordContentText]
            } else {
                vec![]
            };
            assert_eq!(codes, expected, "{kind} content {text:?}");
        }
    }
    Ok(())
}
