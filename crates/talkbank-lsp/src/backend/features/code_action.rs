//! Quick-fix code actions derived from diagnostics.
//!
//! Scope admission reads the typed repair route on a current producer finding.
//! Every offered edit comes from the shared source-bound fix catalog.

use talkbank_model::RuleSelection;
use talkbank_model::model::TranscriptName;
use talkbank_parser::TreeSitterParser;
use talkbank_transform::splice::{CatalogResolution, FixDiagnosis, FixKind, SpliceEdit};
use tower_lsp::lsp_types::{
    CodeAction, CodeActionKind, CodeActionOrCommand, Diagnostic, DocumentChanges, OneOf,
    OptionalVersionedTextDocumentIdentifier, Position, Range, TextDocumentEdit, TextEdit,
    WorkspaceEdit,
};

use crate::backend::capabilities::VersionedEdits;
use crate::backend::diagnostics::{CatalogAction, CatalogFinding, RevisionDiagnostics};
use crate::backend::documents::content_modified;
use crate::backend::state::Backend;
use crate::backend::utils::LineIndex;

/// A fix policy's proposal has no URI or version and is not a workspace edit.
#[derive(Debug)]
struct ProposedQuickFix {
    title: String,
    edit: TextEdit,
    diagnostic: Diagnostic,
}

impl ProposedQuickFix {
    /// Attach the current revision to a previously admitted coordinate range.
    fn into_action(self, revision: &RevisionDiagnostics) -> CodeActionOrCommand {
        CodeActionOrCommand::CodeAction(CodeAction {
            title: self.title,
            kind: Some(CodeActionKind::QUICKFIX),
            diagnostics: Some(vec![self.diagnostic]),
            edit: Some(WorkspaceEdit {
                document_changes: Some(DocumentChanges::Edits(vec![TextDocumentEdit {
                    text_document: OptionalVersionedTextDocumentIdentifier {
                        uri: revision.uri().clone(),
                        version: Some(revision.version()),
                    },
                    edits: vec![OneOf::Left(self.edit)],
                }])),
                ..Default::default()
            }),
            ..Default::default()
        })
    }
}

/// Proposals remain bound to the revision used by their actual producers.
pub(crate) struct PreparedQuickFixes<'a> {
    revision: &'a RevisionDiagnostics,
    proposals: Vec<ProposedQuickFix>,
}

impl PreparedQuickFixes<'_> {
    pub(crate) fn finish(
        self,
        backend: &Backend,
        _support: &VersionedEdits,
    ) -> tower_lsp::jsonrpc::Result<Option<Vec<CodeActionOrCommand>>> {
        let revision = self.revision;
        revision
            .with_current(backend, |_| {
                let actions: Vec<_> = self
                    .proposals
                    .into_iter()
                    .map(|proposal| proposal.into_action(revision))
                    .collect();
                (!actions.is_empty()).then_some(actions)
            })
            .ok_or_else(content_modified)
    }
}

/// Current diagnostics selected by an admitted editor range and action kind.
/// Client diagnostic payloads are hints, never authority for an edit.
pub(crate) struct QuickFixScope<'a> {
    revision: &'a RevisionDiagnostics,
    selected: Vec<CatalogFinding<'a>>,
}

impl<'a> QuickFixScope<'a> {
    pub(crate) fn admit(
        revision: &'a RevisionDiagnostics,
        range: Range,
        only: Option<&[CodeActionKind]>,
    ) -> Option<Self> {
        if only.is_some_and(|kinds| {
            !kinds
                .iter()
                .any(|kind| kind.as_str().is_empty() || *kind == CodeActionKind::QUICKFIX)
        }) {
            return None;
        }
        let key = |position: Position| (position.line, position.character);
        if key(range.start) > key(range.end) {
            return None;
        }
        let index = revision.line_index();
        for position in [range.start, range.end] {
            if index.offset_to_position(index.position_to_offset(position)) != position {
                return None;
            }
        }
        let selected = revision
            .quick_fixes()
            .filter(|finding| {
                let other = finding.protocol().range;
                // Cursor requests and point diagnostics include their boundary.
                // Two nonempty ranges must share actual selected text.
                if range.start == range.end || other.start == other.end {
                    key(range.start) <= key(other.end) && key(other.start) <= key(range.end)
                } else {
                    key(range.start) < key(other.end) && key(other.start) < key(range.end)
                }
            })
            .collect();
        Some(Self { revision, selected })
    }
}

impl CatalogAction {
    const fn label(self) -> &'static str {
        match self {
            Self::Terminator => "Insert missing terminator",
            Self::EmptyUtterance => "Delete empty utterance",
            Self::EndHeader => "Insert '@End' at end of file",
            Self::Utf8Header => "Insert '@UTF8' at start of file",
            Self::Comma => "Remove comma after non-spoken content",
        }
    }

    fn matches_location(
        self,
        location: talkbank_model::DiagnosticLocation,
        diagnostic: &Diagnostic,
        index: &LineIndex<'_>,
    ) -> bool {
        match self {
            // Whole-file missing-header facts do not require a located token.
            // The current source, code and message still come from diagnosis.
            Self::EndHeader | Self::Utf8Header => true,
            Self::Terminator | Self::EmptyUtterance | Self::Comma => {
                location.span().is_some_and(|span| {
                    Range::new(
                        index.offset_to_position(span.start()),
                        index.offset_to_position(span.end()),
                    ) == diagnostic.range
                })
            }
        }
    }
}

/// Parse catalog evidence before acquiring the current-revision map guard.
pub(crate) fn prepare_code_actions<'a>(
    scope: QuickFixScope<'a>,
    parser: &TreeSitterParser,
) -> PreparedQuickFixes<'a> {
    let QuickFixScope { revision, selected } = scope;
    let index = revision.line_index();
    if selected.is_empty() {
        return PreparedQuickFixes {
            revision,
            proposals: Vec::new(),
        };
    }
    let path = revision
        .uri()
        .to_file_path()
        .ok()
        .filter(|path| path.extension().is_some_and(|ext| ext == "cha"));
    let diagnosis = FixDiagnosis::observe(
        parser,
        revision.source(),
        talkbank_model::validation::ReportCoverage::new(
            RuleSelection::new(),
            talkbank_model::validation::AlignmentValidation::IncludeTierAlignment,
        ),
        path.as_deref()
            .map_or(TranscriptName::Anonymous, TranscriptName::for_path),
    );
    let mut proposals = Vec::new();
    for selected in selected {
        let diagnostic = selected.protocol();
        let action = selected.action();
        for finding in diagnosis.findings().filter(|finding| {
            finding.code == action.code()
                && finding.message == diagnostic.message
                && action.matches_location(finding.location, diagnostic, &index)
        }) {
            if let CatalogResolution::Offered(fix) = finding.catalog() {
                match fix.into_kind() {
                    FixKind::Alternatives(choices) => {
                        for choice in choices {
                            proposals.extend(catalog_proposal(
                                choice.label,
                                choice.edits,
                                diagnostic,
                                revision.source(),
                                &index,
                            ));
                        }
                    }
                    FixKind::Semantic(edits) | FixKind::Mechanical(edits) => {
                        proposals.extend(catalog_proposal(
                            action.label().into(),
                            edits,
                            diagnostic,
                            revision.source(),
                            &index,
                        ));
                    }
                }
            }
        }
    }
    PreparedQuickFixes {
        revision,
        proposals,
    }
}

/// The selected catalog rules offer single edits. Never split a multi-edit
/// proposal into independently applicable actions if that contract changes.
fn catalog_proposal(
    title: String,
    edits: Vec<SpliceEdit>,
    diagnostic: &Diagnostic,
    source: &str,
    index: &LineIndex<'_>,
) -> Option<ProposedQuickFix> {
    let [edit]: [SpliceEdit; 1] = edits.try_into().ok()?;
    let start = edit.target().start_offset();
    let end = edit.target().end_offset();
    if start > end || !source.is_char_boundary(start) || !source.is_char_boundary(end) {
        return None;
    }
    let range = Range::new(
        index.offset_to_position(start),
        index.offset_to_position(end),
    );
    if index.position_to_offset(range.start) != start || index.position_to_offset(range.end) != end
    {
        return None;
    }
    Some(ProposedQuickFix {
        title,
        edit: TextEdit {
            range,
            new_text: edit.into_replacement_text(),
        },
        diagnostic: diagnostic.clone(),
    })
}
