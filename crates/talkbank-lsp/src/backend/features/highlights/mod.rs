//! Bidirectional alignment highlights on click.
//!
//! When the user clicks a word on the main tier, all aligned items across
//! dependent tiers (`%mor`, `%pho`, `%mod`, `%sin`) are highlighted. Clicking
//! on a dependent-tier item highlights the main-tier word *and* corresponding
//! items on sibling tiers. This gives annotators an instant visual check of
//! cross-tier alignment without leaving the source buffer.
//!
//! Tier-specific presentation lives in [`tier_handlers`]. Canonical membership
//! and selected native geometry belong to [`crate::alignment::view`].

use tower_lsp::lsp_types::*;

mod tier_handlers;
use crate::alignment::view::{
    AlignmentTarget, ModelPhonology, Morphology, Phonology, Sign, UtteranceCursor, UtteranceView,
};
use tier_handlers::{
    highlights_from_dependent, highlights_from_gra_tier, highlights_from_main_tier,
};

/// Generate document highlights for aligned items across tiers
pub(crate) fn document_highlights(
    syntax: &crate::backend::diagnostics::SyntaxAnalysis<'_>,
    position: Position,
) -> Option<Vec<DocumentHighlight>> {
    let cursor = UtteranceCursor::select(syntax, position)?;
    let source_view = UtteranceView::from_cursor(cursor);
    match source_view.cursor().alignment_target() {
        AlignmentTarget::Main => highlights_from_main_tier(&source_view),
        AlignmentTarget::Morphology => highlights_from_dependent::<Morphology>(&source_view),
        AlignmentTarget::Phonology => highlights_from_dependent::<Phonology>(&source_view),
        AlignmentTarget::ModelPhonology => {
            highlights_from_dependent::<ModelPhonology>(&source_view)
        }
        AlignmentTarget::Sign => highlights_from_dependent::<Sign>(&source_view),
        AlignmentTarget::Grammar => highlights_from_gra_tier(&source_view),
        AlignmentTarget::ModelSyllables
        | AlignmentTarget::PhoneSyllables
        | AlignmentTarget::PhoneAlignment
        | AlignmentTarget::Unsupported => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_fixtures::{QuietAnalysis, anonymous_analysis};

    enum Expected {
        LocalWord,
        Unavailable,
    }

    /// Guards: Header punctuation comments and out-of-document protocol cursors cannot acquire
    ///   alignment highlights, while a local lexical selection retains its exact text range.
    /// Kind: contract
    /// Not a type: SyntaxAnalysis binds the native source model and CST, and EditorTarget carries
    ///   selected geometry. The actual byte locations of a Languages header, hello word, period,
    ///   COM text and absent line still determine whether admission succeeds.
    /// State: One diagnostic-free native analysis supplies all cursor observations and shares its
    ///   completed parse and validation. There are no computed tier relationships in this source.
    /// Concurrency: The immutable analysis and response buffers are test-local. No editor process
    ///   filesystem network or clock is involved.
    #[test]
    fn native_selection_preserves_local_geometry_and_refuses_non_targets() {
        let source = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Child\n@ID:\teng|corpus|CHI|||||Child|||\n*CHI:\thello .\n%com:\tthis is a comment\n@End\n";
        let analysis = QuietAnalysis::admit(anonymous_analysis(source))
            .unwrap_or_else(|refused| panic!("{:?}", refused.diagnostics()));
        let syntax = analysis.syntax().expect("native syntax");
        for (position, expected) in [
            (Position::new(2, 5), Expected::Unavailable),
            (Position::new(100, 0), Expected::Unavailable),
            (Position::new(5, 6), Expected::LocalWord),
            (Position::new(5, 12), Expected::Unavailable),
            (Position::new(6, 8), Expected::Unavailable),
        ] {
            let result = document_highlights(&syntax, position);
            match expected {
                Expected::Unavailable => assert!(result.is_none(), "{position:?}"),
                Expected::LocalWord => assert_eq!(
                    result,
                    Some(vec![DocumentHighlight {
                        range: Range::new(Position::new(5, 6), Position::new(5, 11)),
                        kind: Some(DocumentHighlightKind::TEXT),
                    }])
                ),
            }
        }
    }
}
