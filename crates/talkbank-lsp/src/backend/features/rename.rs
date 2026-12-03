//! Speaker code rename support.
//!
//! Implements `textDocument/rename` and `textDocument/prepareRename` for CHAT
//! speaker codes. Renaming a speaker code updates all occurrences:
//! - `@Participants` header entries
//! - `@ID` header speaker fields
//! - `*SPEAKER:` main tier prefixes
//! - `@Birth of SPEAKER`, `@L1 of SPEAKER` headers

use talkbank_transform::speaker_id::{SpeakerRename, SpeakerRenameDecision, SpeakerRenameError};
use tower_lsp::lsp_types::*;
use tree_sitter::Node;

use super::super::utils;
use crate::backend::capabilities::VersionedEdits;
use crate::backend::diagnostics::{RevisionDiagnostics, SyntaxAnalysis, SyntaxRevisionDiagnostics};
use crate::backend::documents::content_modified;
use crate::backend::requests::{find_ancestor_kind, walk_nodes};
use crate::backend::state::Backend;

use talkbank_parser::node_types::{ID_SPEAKER, SPEAKER};

/// Validates that the cursor is on a renameable speaker code and returns
/// its range and current text. Used for `textDocument/prepareRename`.
pub(crate) fn prepare_rename(
    syntax: &SyntaxAnalysis<'_>,
    position: Position,
) -> Option<PrepareRenameResponse> {
    if syntax.root_node().has_error() {
        return None;
    }
    let (range, text) = find_speaker_at_position(syntax, position)?;
    Some(PrepareRenameResponse::RangeWithPlaceholder {
        range,
        placeholder: text,
    })
}

/// Proposed speaker edits bound to the exact open revision that produced them.
/// Only a current-revision capability and negotiated client support can turn
/// these proposals into edits an editor may apply.
pub(crate) struct PreparedRename<'a> {
    revision: &'a RevisionDiagnostics,
    outcome: Result<Option<Vec<TextEdit>>, RenameRefusal>,
}

impl PreparedRename<'_> {
    /// Admit this owner's completed edit, no-op or refusal against its actual session.
    pub(crate) fn finish(
        self,
        backend: &Backend,
        _support: &VersionedEdits,
    ) -> tower_lsp::jsonrpc::Result<Option<WorkspaceEdit>> {
        let revision = self.revision;
        revision
            .with_current(backend, |_| {
                let edits = self.outcome.map_err(|error| {
                    tower_lsp::jsonrpc::Error::invalid_params(error.to_string())
                })?;
                Ok(edits.map(|edits| WorkspaceEdit {
                    document_changes: Some(DocumentChanges::Edits(vec![TextDocumentEdit {
                        text_document: OptionalVersionedTextDocumentIdentifier {
                            uri: revision.uri().clone(),
                            version: Some(revision.version()),
                        },
                        edits: edits.into_iter().map(OneOf::Left).collect(),
                    }])),
                    ..Default::default()
                }))
            })
            .ok_or_else(content_modified)?
    }
}

/// Refusal to produce a complete identity-preserving edit.
#[derive(Debug, thiserror::Error)]
pub(crate) enum RenameRefusal {
    #[error("repair syntax errors before renaming: speaker references may be hidden")]
    IncompleteSyntax,
    #[error("speaker source cannot be read from this syntax tree")]
    UnreadableSource,
    #[error(transparent)]
    Admission(#[from] SpeakerRenameError),
}

/// Prepare edits from one revision; this does not authorize publication.
pub(crate) fn prepare_rename_edit<'a>(
    syntax: SyntaxRevisionDiagnostics<'a>,
    position: Position,
    new_name: &str,
) -> PreparedRename<'a> {
    let revision = syntax.snapshot();
    let outcome = rename_edits(syntax.view(), position, new_name);
    PreparedRename { revision, outcome }
}

fn rename_edits(
    syntax: &SyntaxAnalysis<'_>,
    position: Position,
    new_name: &str,
) -> Result<Option<Vec<TextEdit>>, RenameRefusal> {
    let index = syntax.line_index();
    let doc = index.source();
    if syntax.root_node().has_error() {
        return Err(RenameRefusal::IncompleteSyntax);
    }
    let Some((_range, old_name)) = find_speaker_at_position(syntax, position) else {
        return Ok(None);
    };
    let mut occurrences = Vec::new();
    if let Some(error) = walk_nodes(syntax.root_node(), |node| {
        if matches!(node.kind(), SPEAKER | ID_SPEAKER) {
            match node.utf8_text(doc.as_bytes()) {
                Ok(text) => occurrences.push((text, node_to_range(node, &index))),
                Err(_) => return Some(RenameRefusal::UnreadableSource),
            }
        }
        None
    }) {
        return Err(error);
    }
    match SpeakerRename::admit(
        &old_name,
        new_name,
        occurrences.iter().map(|(text, _)| *text),
    )? {
        SpeakerRenameDecision::Unchanged => Ok(None),
        SpeakerRenameDecision::Rename(rename) => Ok(Some(
            occurrences
                .into_iter()
                .filter(|(text, _)| *text == rename.original())
                .map(|(_, range)| TextEdit {
                    range,
                    new_text: rename.replacement().to_owned(),
                })
                .collect(),
        )),
    }
}

/// Finds the speaker code node at the given cursor position and returns its
/// LSP range and text content. Returns `None` if the cursor is not on a
/// speaker code.
fn find_speaker_at_position(
    syntax: &SyntaxAnalysis<'_>,
    position: Position,
) -> Option<(Range, String)> {
    let tree = syntax.root_node();
    let index = syntax.line_index();
    let offset = index.position_to_offset(position);
    if index.offset_to_position(offset) != position {
        return None;
    }
    let node = tree.descendant_for_byte_range(offset, offset)?;
    let speaker =
        find_ancestor_kind(node, SPEAKER).or_else(|| find_ancestor_kind(node, ID_SPEAKER))?;
    let text = speaker.utf8_text(index.source().as_bytes()).ok()?;
    Some((node_to_range(speaker, &index), text.to_owned()))
}

/// Converts a tree-sitter node to an LSP `Range`.
fn node_to_range(node: Node, index: &utils::LineIndex<'_>) -> Range {
    Range {
        start: index.offset_to_position(node.start_byte()),
        end: index.offset_to_position(node.end_byte()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_fixtures::has_syntax_error;

    /// Guards: Rename, linked editing and references cover source-owned speaker headers and
    ///   interposed spoken-event identities.
    /// Kind: boundary
    /// Not a type: SpeakerRename admission checks actual observed identities and a valid target
    ///   token before issuing edits. The CST supplies only speaker occurrences while protocol
    ///   ranges bind each proposed replacement to source. The three reference populations must
    ///   issue exact edit counts for six legal target spellings and remain native-syntax clean after
    ///   application. The same source-owned view must prepare only actual speaker tokens, refuse
    ///   header and ordinary-word cursors, and replace only the observed original identity.
    ///   Linked editing and references share those exact populations and source slices. Excluding
    ///   declarations removes exactly the Participants occurrence, while ID-header selection
    ///   retains the complete linked population.
    /// State: Each case owns a real native syntax tree and source; the edit-application matrix
    ///   reparses each changed source to observe actual grammar acceptance.
    /// Concurrency: All edits apply to owned strings in descending offset order. Parser and tree
    ///   owners are isolated without filesystem or editor state.
    #[test]
    fn speaker_features_share_source_owned_header_and_event_contracts() {
        for (source, original, expected) in [
            (
                include_str!("../../../../../corpus/reference/core/headers-speaker-info.cha"),
                "MOT",
                5,
            ),
            (
                include_str!("../../../../../corpus/reference/core/headers-speaker-info.cha"),
                "F_A_T",
                4,
            ),
            (
                include_str!(
                    "../../../../../corpus/reference/edge-cases/other-spoken-event-no-terminator-space.cha"
                ),
                "INV",
                12,
            ),
        ] {
            let analysis = crate::test_fixtures::document_analysis(
                &Url::parse("file:///rename-source.cha").unwrap(),
                source,
            );
            let syntax = analysis.syntax().expect("native syntax");
            let index = syntax.line_index();
            let position = index.offset_to_position(source.find(original).unwrap());
            let selected = prepare_rename(&syntax, position).expect("selected native speaker");
            assert!(
                matches!(selected, PrepareRenameResponse::RangeWithPlaceholder { ref placeholder, .. } if placeholder == original)
            );
            let linked = super::super::linked_editing::linked_editing_ranges(&syntax, position)
                .expect("selected speaker has linked ranges");
            assert_eq!(linked.ranges.len(), expected);
            let uri = Url::parse("file:///speaker-features.cha").unwrap();
            let references = super::super::references::references(&syntax, &uri, position, true)
                .expect("selected speaker has references");
            assert_eq!(references.len(), expected);
            let references_only =
                super::super::references::references(&syntax, &uri, position, false)
                    .expect("source has non-declaration references");
            assert_eq!(references_only.len(), expected - 1);
            for range in linked
                .ranges
                .iter()
                .chain(references.iter().map(|location| &location.range))
            {
                assert_eq!(
                    &source[index.position_to_offset(range.start)
                        ..index.position_to_offset(range.end)],
                    original
                );
            }
            for negative in [Position::new(0, 0), Position::new(2, 1)] {
                assert!(prepare_rename(&syntax, negative).is_none());
                assert!(
                    super::super::linked_editing::linked_editing_ranges(&syntax, negative)
                        .is_none()
                );
                assert!(
                    super::super::references::references(&syntax, &uri, negative, true).is_none()
                );
            }
            // Every ID-header speaker also selects the same linked population.
            for location in &references {
                let offset = index.position_to_offset(location.range.start);
                let line = source[..offset].rsplit(['\n', '\r']).next().unwrap();
                if line.starts_with("@ID:") {
                    assert_eq!(
                        super::super::linked_editing::linked_editing_ranges(
                            &syntax,
                            location.range.start
                        )
                        .expect("ID speaker selects linked ranges")
                        .ranges
                        .len(),
                        expected
                    );
                }
            }
            // Ordinary main-tier words remain outside the speaker-selection edge.
            for utterance in analysis.document().utterances() {
                talkbank_model::alignment::helpers::walk_words(
                    &utterance.main.content.content,
                    None,
                    &mut |item| {
                        use talkbank_model::alignment::helpers::WordItem;
                        let word = match item {
                            WordItem::Word(word) => word,
                            WordItem::ReplacedWord(replaced) => &replaced.word,
                            WordItem::Separator(_) => return,
                        };
                        let span = word.location.span().expect("native source word");
                        let position = index.offset_to_position(span.start());
                        assert!(prepare_rename(&syntax, position).is_none());
                        assert!(
                            super::super::linked_editing::linked_editing_ranges(&syntax, position)
                                .is_none()
                        );
                        assert!(
                            super::super::references::references(&syntax, &uri, position, true)
                                .is_none()
                        );
                    },
                );
            }

            // E307: a speaker code is ASCII letters, digits, `_` or `'`, so a
            // rename to a code with `+` or `-` is refused before any edit.
            for refused in ["A+B", "A-B"] {
                assert!(rename_edits(&syntax, position, refused).is_err());
            }
            for target in ["A_B", "A'B", "kid", "123"] {
                let mut edits = rename_edits(&syntax, position, target).unwrap().unwrap();
                assert_eq!(edits.len(), expected);
                edits.sort_by_key(|edit| {
                    std::cmp::Reverse(utils::position_to_offset(source, edit.range.start))
                });
                let mut applied = source.to_owned();
                for edit in edits {
                    let range = utils::position_to_offset(source, edit.range.start)
                        ..utils::position_to_offset(source, edit.range.end);
                    assert_eq!(&source[range.clone()], original);
                    applied.replace_range(range, &edit.new_text);
                }
                assert!(!has_syntax_error(&applied), "{target}");
            }
        }
    }

    /// Guards: a prepared rename cannot be applied after an equal-text close/reopen.
    /// Kind: boundary
    /// Not a type: immutable revisions retain valid source facts, but later editor notifications can select a different session before edit admission.
    /// State: one local backend, embedded CHAT reference, negotiated edit capability and the real rename projector exercise its revision-bound output.
    /// Concurrency: session replacement is synchronous and local, with no files or child processes.
    #[test]
    fn prepared_rename_cannot_cross_open_document_instances() {
        use crate::backend::diagnostics::document_diagnostics;
        use crate::backend::documents::OpenDocument;
        use crate::backend::state::Backend;
        use std::sync::Arc;
        let (service, _socket) = tower_lsp::LspService::new(Backend::new);
        let backend = service.inner();
        let uri = Url::parse("file:///rename-revision.cha").unwrap();
        let source: Arc<str> =
            include_str!("../../../../../corpus/reference/core/basic-conversation.cha").into();
        let position = utils::offset_to_position(&source, source.find("*CHI:").unwrap() + 1);
        let capabilities = serde_json::from_value(serde_json::json!({
            "workspace":{"workspaceEdit":{"documentChanges":true}}
        }))
        .unwrap();
        let support = VersionedEdits::negotiate(&capabilities).unwrap();
        backend.documents.insert(
            uri.clone(),
            crate::backend::documents::DocumentSession::Synchronized(Arc::new(OpenDocument::new(
                uri.clone(),
                Arc::clone(&source),
                1,
            ))),
        );
        let original = document_diagnostics(backend, &uri).unwrap().unwrap();
        let prepared = prepare_rename_edit(original.syntax().unwrap(), position, "KID");
        assert!(prepared.finish(backend, &support).unwrap().is_some());
        let stale = prepare_rename_edit(original.syntax().unwrap(), position, "KID");
        backend.documents.remove(&uri);
        backend.documents.insert(
            uri.clone(),
            crate::backend::documents::DocumentSession::Synchronized(Arc::new(OpenDocument::new(
                uri.clone(),
                source,
                1,
            ))),
        );
        assert!(original.with_current(backend, |_| ()).is_none());
        let _reopened = document_diagnostics(backend, &uri).unwrap().unwrap();
        assert_eq!(
            stale.finish(backend, &support).unwrap_err().code,
            tower_lsp::jsonrpc::ErrorCode::ContentModified
        );
    }
}
