//! Test module for shortening in `talkbank-chat`.
//!
//! These tests document expected behavior and regressions.

use super::helpers::{parse_word, snapshot};

/// Guards: Parenthesized runs remain ordered and contribute to cleaned spelling.
/// Kind: contract
/// Not a type: The original parentheses must lower to the exact ordered
///   omitted runs (text between a shortening's parentheses) in the linked grammar.
/// State: The parser reads two embedded fragments.
/// Concurrency: Each parse owns its resulting word.
#[test]
fn shortened_runs_preserve_order_and_cleaned_spelling() {
    use talkbank_model::model::content::word::LexicalContribution;
    for (source, expected) in [("hel(lo)", &["lo"][..]), ("h(e)l(lo)", &["e", "lo"][..])] {
        let word = parse_word(source).expect("authored shortening parses");
        // Each shortening's text is an omitted contribution.
        let runs: Vec<_> = word
            .lexical_parts()
            .filter_map(|part| {
                if let LexicalContribution::Omitted(run) = part.contribution() {
                    Some(run)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(runs, expected);
        assert_eq!(word.cleaned_text(), "hello");
        assert_eq!(word.to_chat(), source);
    }
}

/// Rejects unclosed shortening spans.
/// Guards: An unclosed shortening retains its precise fragment rejection.
/// Kind: contract
/// Not a type: Word parsing admits actual source-bound token structure before exposing raw and
///   cached cleaned projections. The hel-open-parenthesis-lo bytes must yield the recorded
///   diagnostic result and location.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn error_unclosed_shortening() {
    let result = parse_word("hel(lo");

    snapshot("word_parsing_tests__error_unclosed_shortening", &result);
}
