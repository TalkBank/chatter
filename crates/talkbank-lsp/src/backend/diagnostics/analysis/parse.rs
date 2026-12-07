//! Consuming native parse, diagnostic admission and validation phases.

use std::sync::{Arc, OnceLock};
use talkbank_model::model::TranscriptName;
use talkbank_model::{
    BuiltParseRefusal, BuiltSourceParse, ErrorFreeChatFile, NullErrorSink, SourceChatFile,
};
use talkbank_parser::{ParsedRevision, RefusedRevision, TreeSitterParser};
use tower_lsp::lsp_types::Url;

use super::syntax::RevisionSlot;
use super::{AnalysisModel, DocumentAnalysis, ParseRejection, Superseded};
use crate::backend::utils::SourceCoordinates;

/// Each phase payload owns its model and all evidence needed by the next edge.
pub(super) struct ParsedAnalysis<'uri, Phase = BuiltSourceParse> {
    uri: &'uri Url,
    /// The revision, or nothing when no tree was produced for the text.
    /// Shared from the start, which also keeps each phase small to move.
    revision: Option<Arc<ParsedRevision>>,
    coordinates: Arc<SourceCoordinates>,
    phase: Phase,
}

impl<'uri> ParsedAnalysis<'uri> {
    pub(super) fn parse(
        parser: &TreeSitterParser,
        uri: &'uri Url,
        source: Arc<SourceCoordinates>,
        previous: Option<Superseded<'_>>,
    ) -> Self {
        // The superseded revision's text and tree move into this parse; a
        // refusal hands them back, and they return to where they were.
        let baseline = previous.and_then(Superseded::take);
        let (phase, outcome) = BuiltSourceParse::observe(source.source_arc(), |text, sink| {
            parser.parse_chat_file_revision(text.as_ref().to_owned(), baseline, sink)
        });
        let revision = match outcome {
            Ok(revision) => Some(Arc::new(revision)),
            Err(RefusedRevision {
                previous: kept,
                source: _,
            }) => {
                if let (Some(old), Some(kept)) = (previous, kept) {
                    old.restore(kept);
                }
                None
            }
        };
        Self {
            uri,
            revision,
            coordinates: source,
            phase,
        }
    }

    pub(super) fn admit(
        self,
    ) -> Result<
        ParsedAnalysis<'uri, ErrorFreeChatFile<SourceChatFile>>,
        ParsedAnalysis<'uri, ParseRejection>,
    > {
        let Self {
            uri,
            revision,
            coordinates,
            phase,
        } = self;
        let phase = match phase.admit() {
            Ok(admitted) => {
                return Ok(ParsedAnalysis {
                    uri,
                    revision,
                    coordinates,
                    phase: admitted,
                });
            }
            Err(BuiltParseRefusal::Unreported(refused)) => {
                ParseRejection::Unreported(refused.into_shared())
            }
            Err(BuiltParseRefusal::Findings { document, findings }) => ParseRejection::Findings {
                file: Arc::new(document.into_document()),
                findings,
            },
        };
        Err(ParsedAnalysis {
            uri,
            revision,
            coordinates,
            phase,
        })
    }
}

impl<'uri> ParsedAnalysis<'uri, ErrorFreeChatFile<SourceChatFile>> {
    pub(super) fn validate(self) -> ParsedAnalysis<'uri, AnalysisModel> {
        let path = self
            .uri
            .to_file_path()
            .ok()
            .filter(|path| path.extension().is_some_and(|extension| extension == "cha"));
        let name = path
            .as_deref()
            .map_or(TranscriptName::Anonymous, TranscriptName::for_path);
        let file = self
            .phase
            .align()
            .observe_validation(talkbank_model::RuleSelection::new(), &NullErrorSink, name)
            .into_shared();
        ParsedAnalysis {
            uri: self.uri,
            revision: self.revision,
            coordinates: self.coordinates,
            phase: AnalysisModel::Parsed(file),
        }
    }
}

impl<'uri> ParsedAnalysis<'uri, ParseRejection> {
    pub(super) fn reject(self) -> ParsedAnalysis<'uri, AnalysisModel> {
        ParsedAnalysis {
            uri: self.uri,
            revision: self.revision,
            coordinates: self.coordinates,
            phase: AnalysisModel::Refused(Box::new(self.phase)),
        }
    }
}

impl ParsedAnalysis<'_, AnalysisModel> {
    /// Only completed model ownership exposes protocol projection and release.
    pub(super) fn into_analysis(self) -> DocumentAnalysis {
        let diagnostics = self.project_diagnostics();
        DocumentAnalysis {
            revision: RevisionSlot::new(self.revision),
            coordinates: self.coordinates,
            model: self.phase,
            diagnostics,
            graphs: OnceLock::new(),
            cursor_ranges: OnceLock::new(),
        }
    }
}

#[path = "presentation.rs"]
mod presentation;
pub(crate) use presentation::{CatalogAction, CatalogFinding, EditorDiagnostic};

#[cfg(test)]
#[path = "../analysis_tests.rs"]
mod tests;
