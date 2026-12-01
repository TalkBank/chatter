//! Tests of this crate's native AST, which is crate-private: whole-file
//! parsing is public only through the shared funnel
//! (`parser::parse_chat_file_to_model`), so the AST these tests read is
//! reachable from nowhere else.

// Test code: the panic-family clippy lints are relaxed by policy
// (assertions and fixture unwraps are the testing idiom).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable
)]

mod fixture_entries;

mod fixtures;
mod golden;
mod lexer;
mod model;

/// The native AST of a whole file whose parse reports no error.
fn parse_clean(input: &str) -> crate::ast::ChatFile<'_> {
    let errors = talkbank_model::ErrorCollector::new();
    let file = crate::parser::parse_chat_file_streaming(input, &errors)
        .into_option()
        .expect("admitted lexer source");
    let reported = errors.into_vec();
    assert!(
        !reported.iter().any(talkbank_model::ParseError::is_error),
        "{reported:?}"
    );
    file
}

/// The native AST main tier of a file holding exactly one utterance line and
/// no dependent tier, parsed with every diagnostic collected. `None` when the
/// parse is refused, reports an error, or holds anything else.
fn ast_main_tier(input: &str) -> Option<crate::ast::MainTier<'_>> {
    let errors = talkbank_model::ErrorCollector::new();
    let file = crate::parser::parse_chat_file_streaming(input, &errors).into_option()?;
    if errors
        .into_vec()
        .iter()
        .any(talkbank_model::ParseError::is_error)
    {
        return None;
    }
    let lines = file.into_lines();
    let [crate::ast::Line::Utterance(utterance)] = lines.as_slice() else {
        return None;
    };
    utterance
        .dependent_tiers()
        .is_empty()
        .then(|| utterance.main_tier().tier().clone())
}

/// Read the native AST of one word, the only content item of a `*CHI:`
/// main tier around it. `None` when that tier does not hold exactly one
/// word.
fn with_ast_word<R>(
    word: &str,
    read: impl FnOnce(&crate::ast::WordWithAnnotations<'_>) -> R,
) -> Option<R> {
    let line = format!("*CHI:\t{word} .\n");
    let main = ast_main_tier(&line)?;
    let [crate::ast::ContentItem::Word(word)] = main.tier_body.contents.as_slice() else {
        return None;
    };
    Some(read(word))
}
