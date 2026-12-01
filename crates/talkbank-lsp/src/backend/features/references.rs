//! Find all references for speaker codes.
//!
//! Implements `textDocument/references`, when the cursor is on a speaker code,
//! returns parsed occurrences of that speaker code in the document:
//! - `@Participants` entries when `includeDeclaration` is enabled
//! - `@ID` header speaker fields
//! - `*SPEAKER:` main tier prefixes
//! - `@Birth of SPEAKER`, `@L1 of SPEAKER` headers

use tower_lsp::lsp_types::*;
use tree_sitter::Node;

use super::super::utils;
use super::speaker_occurrence::{SpeakerOccurrence, SpeakerRole};
use crate::backend::requests::{find_ancestor_kind, walk_nodes};
use talkbank_parser::node_types::{ID_SPEAKER, SPEAKER};

/// Finds all references to the speaker code at the given position.
pub(crate) fn references(
    syntax: &crate::backend::diagnostics::SyntaxAnalysis<'_>,
    uri: &Url,
    position: Position,
    include_declaration: bool,
) -> Option<Vec<Location>> {
    let tree = syntax.root_node();
    let index = syntax.line_index();
    let scope = match include_declaration {
        true => ReferenceScope::WithDeclaration,
        false => ReferenceScope::ReferencesOnly,
    };
    let speaker = find_speaker_at_position(tree, &index, position)?;
    let locations = collect_speaker_locations(tree, uri, &index, speaker.code(), scope);
    if locations.is_empty() {
        None
    } else {
        Some(locations)
    }
}

/// Wire inclusion is admitted once; consumers exhaustively match the scope.
#[derive(Clone, Copy)]
enum ReferenceScope {
    ReferencesOnly,
    WithDeclaration,
}

impl ReferenceScope {
    fn includes(self, role: SpeakerRole) -> bool {
        match (self, role) {
            (Self::ReferencesOnly, SpeakerRole::Declaration) => false,
            (Self::ReferencesOnly, SpeakerRole::Reference)
            | (Self::WithDeclaration, SpeakerRole::Declaration | SpeakerRole::Reference) => true,
        }
    }
}

fn find_speaker_at_position<'tree, 'source, 'index>(
    root: Node<'tree>,
    index: &'index utils::LineIndex<'source>,
    position: Position,
) -> Option<SpeakerOccurrence<'tree, 'source, 'index>> {
    let offset = index.position_to_offset(position);
    let node = root.descendant_for_byte_range(offset, offset)?;
    let speaker =
        find_ancestor_kind(node, SPEAKER).or_else(|| find_ancestor_kind(node, ID_SPEAKER))?;
    SpeakerOccurrence::read(speaker, index)
}

/// Collects all locations of a speaker code in the document.
fn collect_speaker_locations(
    root: Node<'_>,
    uri: &Url,
    index: &utils::LineIndex<'_>,
    speaker_name: &str,
    scope: ReferenceScope,
) -> Vec<Location> {
    let mut locations = Vec::new();
    walk_nodes(root, |node| {
        if let Some(occurrence) = SpeakerOccurrence::read(node, index)
            && occurrence.code() == speaker_name
            && scope.includes(occurrence.role())
        {
            locations.push(Location {
                uri: uri.clone(),
                range: occurrence.range(),
            });
        }
        None::<()>
    });

    locations
}
