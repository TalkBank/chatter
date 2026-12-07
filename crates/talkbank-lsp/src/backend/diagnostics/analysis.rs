//! An analysis owns its exact source, parse admission and validation outcome.

use std::sync::{Arc, OnceLock};
use talkbank_model::model::{ChatFile, ChatFileRef, LenientChatFile};
use talkbank_model::validation::SharedValidChatFile;
use talkbank_model::{ParseDiagnosticRefusal, SharedParsedValidation, UnreportedParse};
use talkbank_parser::TreeSitterParser;
use tower_lsp::lsp_types::{Diagnostic, Url};

use crate::backend::utils::{LineIndex, SourceCoordinates};

mod cursor_ranges;
mod graphs;
mod parse;
mod syntax;
use crate::backend::LspBackendError;
pub(crate) use parse::{CatalogAction, CatalogFinding};
use parse::{EditorDiagnostic, ParsedAnalysis};
use syntax::RevisionSlot;
pub(crate) use syntax::{LoweredRevision, Superseded, SyntaxAnalysis};

/// Source, admission, computed model and findings from one immutable revision.
/// Rejected parsing retains its actual model for healthy-region readers.
pub(crate) struct DocumentAnalysis {
    /// This revision's text and tree, until a later revision takes them as
    /// its baseline.
    revision: RevisionSlot,
    coordinates: Arc<SourceCoordinates>,
    model: AnalysisModel,
    diagnostics: Vec<EditorDiagnostic>,
    graphs: OnceLock<Box<graphs::GraphCache>>,
    cursor_ranges: OnceLock<cursor_ranges::UtteranceRanges>,
}

enum AnalysisModel {
    Parsed(SharedParsedValidation),
    Refused(Box<ParseRejection>),
}

impl AnalysisModel {
    fn document(&self) -> ChatFileRef<'_> {
        match self {
            Self::Parsed(file) => ChatFileRef::from(file.document()),
            Self::Refused(refused) => refused.document(),
        }
    }
}

/// An analysis's shared model, read-only either way: an admitted parse's,
/// or a refused parse's model, which may hold recovered content and is held
/// as the parse's read-only [`LenientChatFile`] so no reader can unwrap it
/// into an editable file.
#[derive(Clone, Debug)]
pub(crate) enum SharedDocument {
    /// The model of an admitted parse.
    Admitted(AdmittedDocument),
    /// The model of a refused parse.
    Refused(Arc<LenientChatFile>),
}

/// The shared model of a parse that admission accepted: made only from the
/// admission's own [`SharedParsedValidation`], so no route can label a
/// refused or hand-built model as admitted.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AdmittedDocument(Arc<ChatFile>);

impl AdmittedDocument {
    /// The admitted parse's shared model, from its admission proof.
    fn of(admitted: &SharedParsedValidation) -> Self {
        Self(admitted.shared_document())
    }

    /// The shared model itself, for identity checks.
    #[cfg(test)]
    pub(crate) const fn shared(&self) -> &Arc<ChatFile> {
        &self.0
    }
}

impl std::ops::Deref for AdmittedDocument {
    type Target = ChatFile;

    fn deref(&self) -> &ChatFile {
        &self.0
    }
}

impl SharedDocument {
    /// The model, borrowed read-only: an admitted file or a refused parse's
    /// view. Never a `&ChatFile` for a refused parse, so no reader can copy
    /// or serialize it into a whole file missing the parse's record.
    pub(crate) fn file(&self) -> ChatFileRef<'_> {
        match self {
            Self::Admitted(file) => ChatFileRef::from(&**file),
            Self::Refused(file) => ChatFileRef::from(file.as_ref()),
        }
    }
}

/// Two shared documents are equal when they have the same standing and
/// equal models; a refused parse compares with its file-level record.
impl PartialEq for SharedDocument {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Admitted(left), Self::Admitted(right)) => left == right,
            (Self::Refused(left), Self::Refused(right)) => left == right,
            (Self::Admitted(_), Self::Refused(_)) | (Self::Refused(_), Self::Admitted(_)) => false,
        }
    }
}

enum ParseRejection {
    Findings {
        file: Arc<LenientChatFile>,
        findings: ParseDiagnosticRefusal,
    },
    Unreported(UnreportedParse<Arc<LenientChatFile>>),
}

impl ParseRejection {
    fn document(&self) -> ChatFileRef<'_> {
        match self {
            Self::Findings { file, .. } => ChatFileRef::from(file.as_ref()),
            Self::Unreported(refused) => ChatFileRef::from(refused.document()),
        }
    }

    fn shared_document(&self) -> Arc<LenientChatFile> {
        match self {
            Self::Findings { file, .. } => Arc::clone(file),
            Self::Unreported(refused) => refused.shared_document(),
        }
    }

    fn writer_error(&self) -> LspBackendError {
        match self {
            Self::Findings {
                findings: ParseDiagnosticRefusal::Errors(errors),
                ..
            } => LspBackendError::DocumentHasParseErrors {
                count: errors.error_count().get(),
                first_message: Some(errors.first_error().message.clone()),
            },
            Self::Findings {
                findings: ParseDiagnosticRefusal::Internal(failure),
                ..
            } => LspBackendError::ParseFailure {
                count: failure.diagnostics().len(),
                first_message: failure
                    .diagnostics()
                    .first()
                    .map(|finding| finding.message.clone()),
            },
            Self::Unreported(refused) => {
                LspBackendError::UnreportedRecovery(refused.recovery().clone())
            }
        }
    }
}

/// Parsed writer capability tied to its producing analysis's prepared geometry.
/// Only analysis admission can construct this immutable pair.
pub(crate) struct WriterSource {
    file: SharedParsedValidation,
    coordinates: Arc<SourceCoordinates>,
}
impl std::fmt::Debug for WriterSource {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("WriterSource")
            .finish_non_exhaustive()
    }
}
impl WriterSource {
    pub(crate) fn file(&self) -> &SharedParsedValidation {
        &self.file
    }
    pub(crate) fn source(&self) -> &str {
        self.coordinates.source()
    }
    pub(crate) fn line_index(&self) -> LineIndex<'_> {
        self.coordinates.index()
    }
}

impl DocumentAnalysis {
    /// Parse and admit the owned source, then retain either completed validation outcome.
    pub(crate) fn parse(
        parser: &TreeSitterParser,
        uri: &Url,
        source: Arc<SourceCoordinates>,
        previous: Option<Superseded<'_>>,
    ) -> Self {
        let completed = match ParsedAnalysis::parse(parser, uri, source, previous).admit() {
            Ok(parsed) => parsed.validate(),
            Err(refused) => refused.reject(),
        };
        completed.into_analysis()
    }

    /// This analysis, when it can stand for a revision of `source`: the
    /// bytes are identical, and no later revision took its tree.
    pub(crate) fn reusable_for(&self, source: &str) -> Option<&Self> {
        self.for_source(source)
            .filter(|analysis| analysis.revision.is_whole())
    }

    /// Reuse is admitted only for identical source bytes.
    pub(crate) fn for_source(&self, source: &str) -> Option<&Self> {
        (self.coordinates.source() == source).then_some(self)
    }

    pub(crate) fn source(&self) -> &str {
        self.coordinates.source()
    }
    pub(crate) fn line_index(&self) -> LineIndex<'_> {
        self.coordinates.index()
    }
    /// Cursor affinity first tries the byte itself, then its preceding byte.
    /// The model and coordinates both belong to this immutable analysis.
    pub(crate) fn utterance_at_position(
        &self,
        position: tower_lsp::lsp_types::Position,
    ) -> Option<&talkbank_model::model::Utterance> {
        let offset = self.line_index().position_to_offset(position);
        self.document().utterance_containing(offset).or_else(|| {
            self.document()
                .utterance_containing(offset.saturating_sub(1))
        })
    }

    pub(crate) fn document(&self) -> ChatFileRef<'_> {
        self.model.document()
    }
    pub(crate) fn file(&self) -> SharedDocument {
        match &self.model {
            AnalysisModel::Parsed(file) => SharedDocument::Admitted(AdmittedDocument::of(file)),
            AnalysisModel::Refused(refused) => SharedDocument::Refused(refused.shared_document()),
        }
    }
    pub(crate) fn accepted(&self) -> Option<SharedValidChatFile> {
        match &self.model {
            AnalysisModel::Parsed(file) => match file.validation_result() {
                Ok(valid) => Some(valid.clone()),
                Err(_) => None,
            },
            AnalysisModel::Refused(_) => None,
        }
    }
    pub(crate) fn writer(&self) -> Result<WriterSource, LspBackendError> {
        match &self.model {
            AnalysisModel::Parsed(file) => Ok(WriterSource {
                file: file.clone(),
                coordinates: Arc::clone(&self.coordinates),
            }),
            AnalysisModel::Refused(refused) => Err(refused.writer_error()),
        }
    }
    pub(crate) fn diagnostics_for_client(&self) -> Vec<Diagnostic> {
        self.diagnostics
            .iter()
            .map(|finding| finding.protocol().clone())
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn diagnostics(&self) -> &[EditorDiagnostic] {
        &self.diagnostics
    }

    pub(crate) fn quick_fixes(&self) -> impl Iterator<Item = CatalogFinding<'_>> {
        self.diagnostics
            .iter()
            .filter_map(EditorDiagnostic::catalog_finding)
    }
    pub(crate) fn is_parsed(&self) -> bool {
        match &self.model {
            AnalysisModel::Parsed(file) => match file.validation_result() {
                Ok(_) => true,
                Err(rejected) => !rejected.has_incomplete_parse(),
            },
            AnalysisModel::Refused(_) => false,
        }
    }
}
