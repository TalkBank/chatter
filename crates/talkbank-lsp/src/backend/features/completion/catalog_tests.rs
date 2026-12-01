//! Pure candidate-catalog presentation contracts.

use super::*;

// Test concurrency completion-catalog-tests-isolation: none. Each contract owns its candidate
// vector.

// Test state completion-catalog-tests-state: none. Candidate rendering consumes pure completion-
// site values.

/// Guards: The annotation catalog cannot offer retired triple-quote syntax.
/// Kind: boundary
/// Not a type: Completion sites restrict edit extents. Catalog spelling remains an authored
///   language-policy choice. Rendered labels must exclude the retired three-quotation spelling.
/// State: [completion-catalog-tests-state]
/// Concurrency: [completion-catalog-tests-isolation]
#[test]
fn bracket_annotation_catalog_excludes_unsupported_quotation_syntax() {
    let annotations = complete_bracket_annotation(Range::default());
    assert!(!annotations.iter().any(|item| item.label.contains("\"\"\"")));
}

/// Guards: Tier completion emits known labels with complete percent-prefixed edits.
/// Kind: boundary
/// Not a type: Completion sites distinguish token edits from drafts. Offered tier spellings
///   and edit payloads remain presentation policy. MOR and GRA must be offered, and every
///   rendered edit must retain its percent prefix.
/// State: [completion-catalog-tests-state]
/// Concurrency: [completion-catalog-tests-isolation]
#[test]
fn complete_tier_type_returns_tier_names() {
    let items = complete_tier_type(PrefixCompletionSite::Token(Range::default()));
    assert!(
        items.iter().any(|i| i.label == "mor"),
        "Expected mor in tier completions"
    );
    assert!(
        items.iter().any(|i| i.label == "gra"),
        "Expected gra in tier completions"
    );
    // Only the prefix is replaced; the existing colon/tab is not duplicated.
    for item in &items {
        let Some(CompletionTextEdit::Edit(edit)) = &item.text_edit else {
            panic!("tier completion needs an edit");
        };
        assert_eq!(edit.new_text, format!("%{}", item.label));
    }
}
