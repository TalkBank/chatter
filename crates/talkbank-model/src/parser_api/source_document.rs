//! Whole-document parser output with its observed input boundary.

use super::{BuiltParseRefusal, ChatParser, ErrorFreeChatFile, ParseOutcome};
use crate::model::{ChatFile, LenientChatFile, TranscriptName};
use crate::validation::ReportCoverage;
use crate::{
    CompletedDiagnostics, DiagnosticLocation, ErrorCode, ErrorCollector, ErrorContext, ErrorSink,
    InternalFailure, NullErrorSink, ParseError, Span, TeeErrorSink,
};

/// The single whole-file operation needed by validation and its parser adapters.
///
/// Implementations must return the model produced from the supplied source at
/// document origin zero. Fragment operations belong to `ChatParser`.
pub trait DocumentParser {
    /// Parse one source, forwarding its intrinsic findings.
    fn parse_document(
        &self,
        source: &str,
        errors: &impl ErrorSink,
    ) -> ParseOutcome<LenientChatFile>;
}

impl<P: ChatParser> DocumentParser for P {
    fn parse_document(
        &self,
        source: &str,
        errors: &impl ErrorSink,
    ) -> ParseOutcome<LenientChatFile> {
        self.parse_chat_file(source, 0, errors)
    }
}

/// One producing parse, with its actual intrinsic findings. The initial
/// collection stays private until the attempt is used for admission or reporting.
#[derive(Debug)]
pub struct SourceParseAttempt {
    outcome: ParseOutcome<SourceChatFile>,
    diagnostics: Vec<ParseError>,
}

impl SourceParseAttempt {
    /// Parse and collect evidence from the same operation, attaching actual EOF
    /// to the resulting document if the parser built one.
    pub fn parse(parser: &impl DocumentParser, source: &str) -> Self {
        Self::parse_streaming(parser, source, &NullErrorSink)
    }

    /// Forward diagnostics at the producing boundary, retaining the same
    /// batch with its source extent for later admission.
    pub(crate) fn parse_streaming(
        parser: &impl DocumentParser,
        source: &str,
        sink: &impl ErrorSink,
    ) -> Self {
        let errors = ErrorCollector::new();
        let recording = TeeErrorSink::new(sink, &errors);
        let end = source.len();
        let outcome = parser
            .parse_document(source, &recording)
            .map(|document| SourceChatFile { document, end });
        let mut diagnostics = errors.into_vec();
        if matches!(outcome, ParseOutcome::Rejected) && diagnostics.is_empty() {
            let diagnostic = ParseError::new(
                ErrorCode::ParseFailed,
                DiagnosticLocation::from_offsets(0, end),
                ErrorContext::new(source, Span::new(0, end), source),
                "Parser returned no result and emitted no diagnostics",
            );
            sink.report_ref(&diagnostic);
            diagnostics.push(diagnostic);
        }
        Self {
            outcome,
            diagnostics,
        }
    }

    /// Inspect the original model without detaching it from its source.
    #[must_use]
    pub const fn document(&self) -> Option<&crate::ReadOnlyChatFile> {
        match &self.outcome {
            ParseOutcome::Parsed(file) => Some(file.document()),
            ParseOutcome::Rejected => None,
        }
    }

    /// Observe the producing diagnostics without consuming the parse attempt.
    #[must_use]
    pub fn diagnostics(&self) -> &[ParseError] {
        &self.diagnostics
    }

    /// Report the actual producer batch before consuming its error-free admission.
    ///
    /// # Errors
    /// A refused build, unbuildable parse or intrinsic tool failure.
    pub fn admit_reported(
        self,
        sink: &impl ErrorSink,
    ) -> Result<ErrorFreeChatFile<SourceChatFile>, SourceParseRefusal> {
        for diagnostic in &self.diagnostics {
            sink.report_ref(diagnostic);
        }
        self.admit()
    }

    /// Observe the parse and its diagnostics without granting admission.
    #[must_use]
    pub fn into_report(self) -> (ParseOutcome<SourceChatFile>, Vec<ParseError>) {
        (self.outcome, self.diagnostics)
    }

    /// Admit the actual product and its own findings. Admission consumes the
    /// attempt, so another source's findings cannot authorize this model.
    ///
    /// # Errors
    /// A refused build, unbuildable parse or internal failure.
    pub fn admit(self) -> Result<ErrorFreeChatFile<SourceChatFile>, SourceParseRefusal> {
        match self.outcome {
            ParseOutcome::Parsed(file) => BuiltSourceParse {
                document: file,
                diagnostics: self.diagnostics,
            }
            .admit()
            .map_err(SourceParseRefusal::Built),
            ParseOutcome::Rejected => match CompletedDiagnostics::admit(self.diagnostics) {
                Ok(diagnostics) => Err(SourceParseRefusal::Unbuildable(diagnostics)),
                Err(failure) => Err(SourceParseRefusal::Internal(failure)),
            },
        }
    }
}

/// A source parse from an adapter that always builds a readable model. The
/// model, exact source extent and collected findings remain one admission.
#[derive(Debug)]
pub struct BuiltSourceParse {
    document: SourceChatFile,
    diagnostics: Vec<ParseError>,
}

impl BuiltSourceParse {
    /// Run a producer that also returns its native CST or revision evidence.
    /// The producer receives the same input whose length this attempt retains.
    pub fn observe<Input: AsRef<str>, Artifact>(
        source: Input,
        producer: impl FnOnce(Input, &ErrorCollector) -> (LenientChatFile, Artifact),
    ) -> (Self, Artifact) {
        let end = source.as_ref().len();
        let errors = ErrorCollector::new();
        let (document, artifact) = producer(source, &errors);
        (
            Self {
                document: SourceChatFile { document, end },
                diagnostics: errors.into_vec(),
            },
            artifact,
        )
    }

    /// Release the producing model with its findings for a diagnostic report.
    #[must_use]
    pub fn into_report(self) -> (SourceChatFile, Vec<ParseError>) {
        (self.document, self.diagnostics)
    }

    /// Admit the built product and its actual findings for alignment.
    ///
    /// # Errors
    /// The parse findings or retained recovery refused admission.
    pub fn admit(
        self,
    ) -> Result<ErrorFreeChatFile<SourceChatFile>, BuiltParseRefusal<SourceChatFile>> {
        ErrorFreeChatFile::admit_built_payload(self.document, self.diagnostics)
    }
}

/// Why a source attempt could not advance to alignment.
#[derive(Debug)]
pub enum SourceParseRefusal {
    /// A model was built and retained with its reason for refusal.
    Built(BuiltParseRefusal<SourceChatFile>),
    /// The backend rejected the source and produced no model.
    Unbuildable(CompletedDiagnostics),
    /// A tool failure prevented a completed parse from being observed.
    Internal(InternalFailure),
}

/// The model of one observed source and that source's exact EOF, even when
/// recovery kept only a prefix. The model is the parse's read-only one;
/// editing it needs admission ([`SourceParseAttempt::admit`]).
#[derive(Debug, Clone)]
pub struct SourceChatFile {
    document: LenientChatFile,
    end: usize,
}

impl SourceChatFile {
    /// The original model, read-only.
    #[must_use]
    pub const fn document(&self) -> &crate::ReadOnlyChatFile {
        self.document.document()
    }

    /// The parse's read-only model, with its file-level record.
    pub(crate) const fn lenient(&self) -> &LenientChatFile {
        &self.document
    }

    /// Release the read-only model and discard its original source boundary.
    #[must_use]
    pub fn into_document(self) -> LenientChatFile {
        self.document
    }

    /// The source-aware report for this exact document, including recovery.
    pub fn report(
        &mut self,
        coverage: ReportCoverage,
        errors: &impl ErrorSink,
        name: TranscriptName<'_>,
    ) {
        self.document
            .report_with_end(coverage, errors, name, self.end);
    }

    /// The model and its end, for an owner that has admitted the parse.
    pub(crate) fn into_admitted_parts(self) -> (ChatFile, usize) {
        (self.document.into_admitted(), self.end)
    }

    /// The model, for an owner that has admitted the parse.
    pub(crate) fn into_admitted_document(self) -> ChatFile {
        self.document.into_admitted()
    }
}
