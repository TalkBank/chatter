//! Protocol projection borrows the actual completed native producer.

use super::{AnalysisModel, ParseRejection, ParsedAnalysis};
use crate::backend::utils::LineIndex;
use talkbank_model::{DiagnosticLocation, ErrorCode, ParseError};
use tower_lsp::lsp_types::{
    CodeDescription, Diagnostic, DiagnosticRelatedInformation, DiagnosticSeverity, DiagnosticTag,
    NumberOrString, Position, Range, Url,
};

#[path = "presentation/related.rs"]
mod related;
use related::HeaderLocations;

/// Private construction derives every input from one completed parse owner.
struct DiagnosticProjection<'analysis, 'uri> {
    producer: &'analysis ParsedAnalysis<'uri, AnalysisModel>,
    index: LineIndex<'analysis>,
    headers: HeaderLocations,
}

impl ParsedAnalysis<'_, AnalysisModel> {
    pub(super) fn project_diagnostics(&self) -> Vec<EditorDiagnostic> {
        // Analysis completion prepares geometry before current-session projection.
        let projection = DiagnosticProjection {
            producer: self,
            index: self.coordinates.index(),
            headers: HeaderLocations::default(),
        };
        match &self.phase {
            AnalysisModel::Parsed(file) => projection.project_batch(
                file.warnings().iter().chain(file.validation_diagnostics()),
                DiagnosticProjection::related_information,
            ),
            AnalysisModel::Refused(refused) => match refused.as_ref() {
                ParseRejection::Findings { findings, .. } => {
                    projection.project_batch(findings.diagnostics().iter(), |_, _| None)
                }
                ParseRejection::Unreported(refused) => {
                    let defect = refused.diagnostic();
                    projection.project_batch(
                        refused.warnings().iter().chain(std::iter::once(&defect)),
                        |_, _| None,
                    )
                }
            },
        }
    }
}

impl DiagnosticProjection<'_, '_> {
    fn project_batch<'finding>(
        &self,
        findings: impl IntoIterator<Item = &'finding ParseError>,
        related: impl Fn(&Self, &ParseError) -> Option<Vec<DiagnosticRelatedInformation>>,
    ) -> Vec<EditorDiagnostic> {
        findings
            .into_iter()
            .map(|error| self.primary(error, related(self, error)).into_editor())
            .collect()
    }
}

/// Source projection has completed. Wire formatting needs only these values.
struct ProjectedDiagnostic<'finding> {
    finding: &'finding ParseError,
    range: Range,
    related_information: Option<Vec<DiagnosticRelatedInformation>>,
}

impl DiagnosticProjection<'_, '_> {
    fn primary<'finding>(
        &self,
        error: &'finding ParseError,
        related_information: Option<Vec<DiagnosticRelatedInformation>>,
    ) -> ProjectedDiagnostic<'finding> {
        let range = match error.location {
            DiagnosticLocation::Known { span, .. } => Range::new(
                self.index.offset_to_position(span.start()),
                self.index.offset_to_position(span.end()),
            ),
            // LSP requires a range. Unlocated findings use the file-level
            // origin while retaining their actual message and code.
            DiagnosticLocation::Unlocated => Range::new(Position::new(0, 0), Position::new(0, 0)),
        };
        ProjectedDiagnostic {
            finding: error,
            range,
            related_information,
        }
    }
}

impl ProjectedDiagnostic<'_> {
    fn into_editor(self) -> EditorDiagnostic {
        let error = self.finding;
        let severity = match error.severity() {
            talkbank_model::Severity::Error => DiagnosticSeverity::ERROR,
            talkbank_model::Severity::Warning => DiagnosticSeverity::WARNING,
        };
        let protocol = Diagnostic {
            range: self.range,
            severity: Some(severity),
            code: Some(NumberOrString::String(error.code.to_string())),
            code_description: Url::parse(&error.help_url())
                .ok()
                .map(|href| CodeDescription { href }),
            source: Some("talkbank".to_owned()),
            message: error.message.clone(),
            related_information: self.related_information,
            tags: diagnostic_tags(error),
            ..Default::default()
        };
        EditorDiagnostic {
            protocol,
            action: CatalogAction::for_code(error.code),
        }
    }
}

/// Protocol formatting and the repair route travel together from the original
/// typed finding. Client payloads cannot construct this record.
#[derive(Debug, PartialEq)]
pub(crate) struct EditorDiagnostic {
    protocol: Diagnostic,
    action: Option<CatalogAction>,
}

impl EditorDiagnostic {
    pub(crate) const fn protocol(&self) -> &Diagnostic {
        &self.protocol
    }

    pub(in crate::backend::diagnostics::analysis) fn catalog_finding(
        &self,
    ) -> Option<CatalogFinding<'_>> {
        Some(CatalogFinding {
            protocol: &self.protocol,
            action: self.action?,
        })
    }
}

/// Borrowed observation from the current revision with an eligible route.
pub(crate) struct CatalogFinding<'a> {
    protocol: &'a Diagnostic,
    action: CatalogAction,
}

impl<'a> CatalogFinding<'a> {
    pub(crate) const fn protocol(&self) -> &'a Diagnostic {
        self.protocol
    }

    pub(crate) const fn action(&self) -> CatalogAction {
        self.action
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CatalogAction {
    Terminator,
    EmptyUtterance,
    EndHeader,
    Utf8Header,
    Comma,
}

impl CatalogAction {
    fn for_code(code: ErrorCode) -> Option<Self> {
        [
            Self::Terminator,
            Self::EmptyUtterance,
            Self::EndHeader,
            Self::Utf8Header,
            Self::Comma,
        ]
        .into_iter()
        .find(|action| action.code() == code)
    }

    pub(crate) const fn code(self) -> ErrorCode {
        match self {
            Self::Terminator => ErrorCode::MissingTerminator,
            Self::EmptyUtterance => ErrorCode::EmptyUtterance,
            Self::EndHeader => ErrorCode::MissingEndHeader,
            Self::Utf8Header => ErrorCode::MissingUTF8Header,
            Self::Comma => ErrorCode::CommaAfterNonSpokenContent,
        }
    }
}

/// Map error codes to LSP diagnostic tags for visual treatment.
///
/// `UNNECESSARY` causes the editor to fade out the marked range, which is
/// appropriate for empty or redundant content that can safely be removed.
fn diagnostic_tags(error: &ParseError) -> Option<Vec<DiagnosticTag>> {
    matches!(
        error.code,
        ErrorCode::EmptyUtterance | ErrorCode::EmptyColon
    )
    .then(|| vec![DiagnosticTag::UNNECESSARY])
}

#[cfg(test)]
mod tests {
    use super::*;
    use talkbank_model::{ErrorCode, Span};

    fn make_error(code: ErrorCode, start: usize, end: usize) -> ParseError {
        ParseError::at_span(code, Span::new(start, end), format!("Test: {code}"))
    }

    /// Guards: LSP formatting preserves finding severity, code, coordinates and editor tags.
    /// Kind: boundary
    /// Not a type: severity is derived from each code's kind, but its translation into protocol
    ///   severity and tags is this adapter's choice. E305 is sent as an error, W347 as a warning,
    ///   and E306 carries the unnecessary tag, all over the same admitted UTF-16 range.
    /// State: owned findings and protocol positions, with no parser or editor process.
    /// Concurrency: none
    #[test]
    fn severity_mapping() {
        let error = make_error(ErrorCode::MissingTerminator, 6, 11);
        let warning = make_error(ErrorCode::UnresolvedOverlapStart, 6, 11);
        let empty = make_error(ErrorCode::EmptyUtterance, 6, 11);
        let range = Range::new(Position::new(1, 0), Position::new(1, 5));
        let [error, warning, empty] = [&error, &warning, &empty].map(|finding| {
            ProjectedDiagnostic {
                finding,
                range,
                related_information: None,
            }
            .into_editor()
        });
        let [error, warning, empty] = [error.protocol(), warning.protocol(), empty.protocol()];
        assert_eq!(error.severity, Some(DiagnosticSeverity::ERROR));
        assert_eq!(warning.severity, Some(DiagnosticSeverity::WARNING));
        assert_eq!(error.code, Some(NumberOrString::String("E305".to_owned())));
        assert_eq!(error.tags, None);
        assert_eq!(warning.tags, None);
        assert_eq!(
            empty.tags.as_deref(),
            Some(&[DiagnosticTag::UNNECESSARY][..])
        );
        assert!([error, warning, empty].into_iter().all(|finding| {
            finding.range == range && finding.source.as_deref() == Some("talkbank")
        }));
    }
}
