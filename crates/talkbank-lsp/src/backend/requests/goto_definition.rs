//! Goto-definition logic for CHAT files.
//!
//! Supports two cross-tier jumps:
//! - Speaker code (`*CHI:`) → `@Participants` header definition
//! - `%mor` / `%gra` item → aligned main-tier word (via `AlignmentSet`)

// Design rule 3, enforced by the compiler rather than by prose: a `_` arm over
// a content enum means a future variant compiles clean and answers wrong.
// The workspace lint table now denies it in every file; this file-level
// deny predates that and is kept as the local statement of the rule.
#![deny(clippy::wildcard_enum_match_arm)]

use talkbank_parser::node_types::{GRA_DEPENDENT_TIER, MOR_DEPENDENT_TIER, SPEAKER};
use tower_lsp::lsp_types::*;
use tree_sitter::Node;

use crate::alignment::view::{
    GraView, Morphology, NativeUtteranceView, SourceCursor, TierView, UtteranceView,
};
use crate::backend::features::speaker_occurrence::{SpeakerOccurrence, SpeakerRole};

/// Handles goto definition.
pub(crate) fn goto_definition(
    syntax: &crate::backend::diagnostics::SyntaxAnalysis<'_>,
    uri: &Url,
    position: Position,
) -> Option<GotoDefinitionResponse> {
    let cursor = SourceCursor::select(syntax, position);
    let tree = cursor.root_node();
    let doc = cursor.source();
    let node = cursor.node()?;
    if let Some(speaker_node) = find_ancestor_kind(node, SPEAKER)
        && let Ok(speaker_text) = speaker_node.utf8_text(doc.as_bytes())
        && let Some(location) =
            find_participant_definition_in_tree(tree, uri, &cursor.line_index(), speaker_text)
    {
        return Some(GotoDefinitionResponse::Scalar(location));
    }
    let source_view = UtteranceView::from_cursor(cursor.into_utterance()?);
    find_aligned_definition(&source_view, uri, node).map(GotoDefinitionResponse::Scalar)
}

// ---------------------------------------------------------------------------
// Tree-sitter node utilities (used across request handlers)
// ---------------------------------------------------------------------------

/// Finds ancestor kind.
pub(crate) fn find_ancestor_kind<'a>(node: Node<'a>, kind: &str) -> Option<Node<'a>> {
    let mut current = Some(node);
    while let Some(node) = current {
        if node.kind() == kind {
            return Some(node);
        }
        current = node.parent();
    }
    None
}

/// Walks nodes depth-first, returning the first `Some` value from the callback.
pub(crate) fn walk_nodes<'a, T>(
    root: Node<'a>,
    mut f: impl FnMut(Node<'a>) -> Option<T>,
) -> Option<T> {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if let Some(result) = f(node) {
            return Some(result);
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            stack.push(child);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Speaker definition lookup
// ---------------------------------------------------------------------------

/// Find the @Participants definition for a speaker.
fn find_participant_definition_in_tree(
    root: Node<'_>,
    uri: &Url,
    index: &crate::backend::utils::LineIndex<'_>,
    speaker: &str,
) -> Option<Location> {
    walk_nodes(root, |node| {
        let occurrence = SpeakerOccurrence::read(node, index)?;
        match occurrence.role() {
            SpeakerRole::Declaration if occurrence.code() == speaker => Some(Location {
                uri: uri.clone(),
                range: occurrence.range(),
            }),
            SpeakerRole::Declaration | SpeakerRole::Reference => None,
        }
    })
}

// ---------------------------------------------------------------------------
// Alignment-based definition lookup
// ---------------------------------------------------------------------------

/// Find the aligned main tier word for a dependent tier position.
fn find_aligned_definition(
    source_view: &NativeUtteranceView<'_>,
    uri: &Url,
    node: Node<'_>,
) -> Option<Location> {
    let span = if find_ancestor_kind(node, MOR_DEPENDENT_TIER).is_some() {
        let view = TierView::<Morphology, _>::new(source_view)?;
        view.at_target()?.source()?.location().span()?
    } else if find_ancestor_kind(node, GRA_DEPENDENT_TIER).is_some() {
        let view = GraView::new(source_view)?;
        view.at_target()?.host()?.source().location().span()?
    } else {
        return None;
    };
    let lines = source_view.cursor().line_index();
    Some(Location {
        uri: uri.clone(),
        range: Range {
            start: lines.offset_to_position(span.start()),
            end: lines.offset_to_position(span.end()),
        },
    })
}

#[cfg(test)]
mod tests;
