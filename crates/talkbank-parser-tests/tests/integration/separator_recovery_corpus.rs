//! Missing separator recovery must not manufacture punctuation in the model.

use talkbank_model::alignment::helpers::{ContentItem, walk_content};
use talkbank_model::{ErrorCode, WriteChat};

enum Expected {
    MissingContent,
    /// The terminator alone: lowered, then refused by the model's own
    /// empty-utterance rule (E306), with no fabricated word content.
    EmptyUtterance,
    AuthoredSeparatorOnly,
    Clean,
}

/// Guards: Only observed separator punctuation survives missing-token recovery
/// Kind: contract
/// Not a type: NativeCapture binds the actual source and origin to completed intrinsic diagnostics.
///   Consuming review retains the immutable native model and its computed findings. Raw input may
///   still describe invalid content; the fixture cannot manufacture an accepted model. Seven
///   committed source controls across three physical line endings require exact source spans turn
///   counts and E306/E253 cascade behavior.
/// State: Committed error fixtures are included read-only. Each iteration owns the native parser
///   result and completed review. There are no filesystem writes processes clocks or network
///   effects.
/// Concurrency: Parser state and source strings are local. Embedded fixture bytes are immutable.
#[test]
fn authored_empty_tiers_do_not_render_missing_separators() {
    let parser = talkbank_parser::TreeSitterParser::new().expect("parser");
    for (name, original, turns, expected_separators, expected) in [
        (
            "empty",
            include_str!("../../../../spec/rules/E306/terminator-alone.cha"),
            1,
            0,
            Expected::EmptyUtterance,
        ),
        (
            "empty-word",
            include_str!("../../../../spec/rules/E253/spaces-and-a-terminator-alone.cha"),
            1,
            0,
            Expected::EmptyUtterance,
        ),
        (
            "comma",
            include_str!(
                "../../../../spec/rules/E306/a-comma-alone-does-not-supply-utterance-content.cha"
            ),
            2,
            1,
            Expected::AuthoredSeparatorOnly,
        ),
        (
            "comma-with-dependent",
            include_str!(
                "../../../../spec/rules/E306/dependent-text-does-not-supply-missing-main-tier-content.cha"
            ),
            2,
            1,
            Expected::AuthoredSeparatorOnly,
        ),
        (
            "word",
            include_str!(
                "../../../../spec/rules/E306/lexical-content-before-the-terminator-is-legal.cha"
            ),
            1,
            0,
            Expected::Clean,
        ),
        (
            "empty-retrace",
            include_str!(
                "../../../../spec/rules/E342/delete-the-only-word-inside-a-retraced-group.cha"
            ),
            1,
            0,
            Expected::MissingContent,
        ),
        (
            "empty-explanation",
            include_str!(
                "../../../../spec/rules/E342/delete-the-only-word-inside-an-explained-group.cha"
            ),
            1,
            0,
            Expected::MissingContent,
        ),
    ] {
        for ending in ["\n", "\r\n", "\r"] {
            let source = original.replace('\n', ending);
            let captured = crate::source_capture::NativeCapture::observe(&parser, &source, 0)
                .review(talkbank_model::RuleSelection::new());
            let file = captured.document();
            let diagnostics: Vec<_> = captured.diagnostics().collect();
            match expected {
                // The terminator alone is one contents item now, so the tier
                // lowers and the model's own empty-utterance rule names it.
                Expected::EmptyUtterance => {
                    assert!(
                        diagnostics
                            .iter()
                            .any(|error| error.code == ErrorCode::EmptyUtterance),
                        "{name}: {diagnostics:?}"
                    );
                    assert!(
                        diagnostics
                            .iter()
                            .all(|error| error.code != ErrorCode::EmptyWordContent),
                        "{name}: no fabricated word-content cascade: {diagnostics:?}"
                    );
                }
                Expected::MissingContent => {
                    assert!(
                        diagnostics
                            .iter()
                            .any(|error| error.code == ErrorCode::MissingRequiredElement),
                        "{name}: {diagnostics:?}"
                    );
                    assert!(
                        diagnostics
                            .iter()
                            .all(|error| error.code != ErrorCode::EmptyWordContent
                                && error.code != ErrorCode::EmptyUtterance),
                        "{name}: no fabricated-content cascade: {diagnostics:?}"
                    );
                }
                Expected::AuthoredSeparatorOnly => {
                    for code in [ErrorCode::EmptyWordContent, ErrorCode::EmptyUtterance] {
                        assert!(
                            diagnostics.iter().any(|error| error.code == code),
                            "{name}: {diagnostics:?}"
                        );
                    }
                }
                Expected::Clean => assert!(diagnostics.is_empty(), "{name}: {diagnostics:?}"),
            }
            assert_eq!(
                file.utterances().count(),
                turns,
                "{name}: preserve turn ownership"
            );
            let mut separators = 0;
            for utterance in file.utterances() {
                walk_content(&utterance.main.content.content, None, &mut |item| {
                    if let ContentItem::Separator(separator) = item {
                        separators += 1;
                        let span = separator
                            .location()
                            .span()
                            .expect("parsed separator location");
                        assert_eq!(
                            captured.native_text(span),
                            Some(separator.to_chat_string().as_str()),
                            "{name}: a model separator must own observed punctuation, not a MISSING token; output={:?}; errors={:?}",
                            file.unvalidated_text().into_unvalidated_string(),
                            diagnostics
                        );
                    }
                });
            }
            assert_eq!(
                separators, expected_separators,
                "{name}: retain only authored separators"
            );
        }
    }
}
