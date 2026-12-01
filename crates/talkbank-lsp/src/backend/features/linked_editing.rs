//! Linked editing range for speaker codes.
//!
//! When the cursor is on a speaker code, returns all occurrences of that
//! speaker in the document so the editor can highlight them for simultaneous
//! editing. Reuses the same CST walk as the rename feature.

use crate::backend::diagnostics::SyntaxAnalysis;
use tower_lsp::lsp_types::*;

use crate::backend::requests::find_ancestor_kind;
use talkbank_parser::node_types::{ID_SPEAKER, SPEAKER};

/// Find all linked editing ranges for the speaker code under the cursor.
pub(crate) fn linked_editing_ranges(
    syntax: &SyntaxAnalysis<'_>,
    position: Position,
) -> Option<LinkedEditingRanges> {
    let index = syntax.line_index();
    let offset = index.position_to_offset(position);
    let root = syntax.root_node();
    let node = root.descendant_for_byte_range(offset, offset)?;

    // Only activate on speaker nodes.
    let speaker_node =
        find_ancestor_kind(node, SPEAKER).or_else(|| find_ancestor_kind(node, ID_SPEAKER))?;
    let speaker_name = match speaker_node.utf8_text(index.source().as_bytes()) {
        Ok(text) => text.trim(),
        Err(err) => {
            // UTF-8 decode failure on a CST node byte range typically
            // means the tree got out of sync with the document text
            // (e.g. incremental-parse regression). Log so operators
            // can correlate with other incremental-parse symptoms
            // instead of assuming linked editing is just broken.
            tracing::warn!(
                start = speaker_node.start_byte(),
                end = speaker_node.end_byte(),
                error = %err,
                "linked editing: UTF-8 decode failure on speaker node",
            );
            return None;
        }
    };

    if speaker_name.is_empty() {
        return None;
    }

    let mut ranges = Vec::new();

    collect_speaker_ranges(root, speaker_name, &index, &mut ranges);

    if ranges.is_empty() {
        return None;
    }

    Some(LinkedEditingRanges {
        ranges,
        word_pattern: None,
    })
}

/// Recursively collect ranges of all speaker/id_speaker nodes matching the given name.
fn collect_speaker_ranges(
    node: tree_sitter::Node,
    speaker_name: &str,
    index: &crate::backend::utils::LineIndex,
    ranges: &mut Vec<Range>,
) {
    if (node.kind() == SPEAKER || node.kind() == ID_SPEAKER)
        && let Ok(text) = node.utf8_text(index.source().as_bytes())
        && text.trim() == speaker_name
    {
        let start = index.offset_to_position(node.start_byte());
        let end = index.offset_to_position(node.end_byte());
        ranges.push(Range { start, end });
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_speaker_ranges(child, speaker_name, index, ranges);
    }
}
