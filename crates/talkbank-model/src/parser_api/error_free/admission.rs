//! Diagnostic and structural parse admission with retained rejected input.

use std::num::NonZeroUsize;
use std::sync::Arc;

use super::{ErrorFreeChatFile, RecoveredContent};
use crate::{ChatFile, CompletedDiagnostics, InternalFailure, LenientChatFile, ParseError};

/// A parse's read-only model, in the shapes admission takes: the bare model,
/// or the model with its source's end. Admission refuses any recovery, then
/// hands the model on as its [`Self::Admitted`] form.
pub(crate) trait ParsedDocument {
    /// What an admitted parse holds.
    type Admitted: super::AdmittedDocument;

    /// The first place of the parse that did not parse, file record first.
    fn first_recovery(&self) -> Option<RecoveredContent>;

    /// The model, admitted. Called only after the recovery check.
    fn admitted(self) -> Self::Admitted;
}

impl ParsedDocument for LenientChatFile {
    type Admitted = ChatFile;

    fn first_recovery(&self) -> Option<RecoveredContent> {
        Self::first_recovery(self)
    }

    fn admitted(self) -> ChatFile {
        self.into_admitted()
    }
}

/// The source-bound parse stays bound to its source when admitted; its
/// owner releases the model through the crate's admitted routes.
impl ParsedDocument for crate::SourceChatFile {
    type Admitted = Self;

    fn first_recovery(&self) -> Option<RecoveredContent> {
        self.lenient().first_recovery()
    }

    fn admitted(self) -> Self {
        self
    }
}

/// Parser findings admitted without intrinsic failure or error-severity input findings.
/// This proves diagnostic completion. Structural recovery is checked by `admit_file`.
#[derive(Debug)]
pub struct ParseWarnings(CompletedDiagnostics);

/// Completed input findings containing at least one error-severity diagnostic.
/// The immutable batch retains the first error and its count from admission.
#[derive(Debug)]
pub struct ParseErrorDiagnostics {
    findings: CompletedDiagnostics,
    errors: ErrorPositions,
}

#[derive(Debug)]
struct ErrorPositions {
    first: usize,
    count: NonZeroUsize,
}

impl ErrorPositions {
    fn observe(positions: &mut Option<Self>, index: usize, finding: &ParseError) {
        if finding.is_error() {
            match positions {
                Some(observed) => observed.count = observed.count.saturating_add(1),
                None => {
                    *positions = Some(Self {
                        first: index,
                        count: NonZeroUsize::MIN,
                    });
                }
            }
        }
    }
}

impl ParseErrorDiagnostics {
    /// Complete findings in producer order.
    #[must_use]
    pub fn diagnostics(&self) -> &[ParseError] {
        self.findings.diagnostics()
    }

    /// Release the original error-bearing batch without cloning it.
    #[must_use]
    pub fn into_diagnostics(self) -> Vec<ParseError> {
        self.findings.into_diagnostics()
    }

    /// First error-severity finding observed at admission.
    #[must_use]
    pub fn first_error(&self) -> &ParseError {
        &self.findings.diagnostics()[self.errors.first]
    }

    /// Number of input errors, computed once before retaining this batch.
    #[must_use]
    pub const fn error_count(&self) -> NonZeroUsize {
        self.errors.count
    }
}

/// Intrinsic tool failure and completed input errors remain distinct outcomes.
#[derive(Debug)]
pub enum ParseDiagnosticRefusal {
    /// The producer failed; no validity verdict exists.
    Internal(InternalFailure),
    /// The producer completed with input errors.
    Errors(ParseErrorDiagnostics),
}

impl ParseDiagnosticRefusal {
    /// Original findings without presentation filtering.
    #[must_use]
    pub fn diagnostics(&self) -> &[ParseError] {
        match self {
            Self::Internal(failure) => failure.diagnostics(),
            Self::Errors(errors) => errors.diagnostics(),
        }
    }
    /// Consume the verdict and emit the original findings in producer order.
    #[must_use]
    pub fn into_diagnostics(self) -> Vec<ParseError> {
        match self {
            Self::Internal(failure) => failure.into_diagnostics(),
            Self::Errors(errors) => errors.into_diagnostics(),
        }
    }
}

impl ParseWarnings {
    /// Classify intrinsic failure and error severity in a single parse admission.
    ///
    /// # Errors
    /// Returns the findings with their internal-failure or input-error verdict.
    pub fn admit(findings: Vec<ParseError>) -> Result<Self, ParseDiagnosticRefusal> {
        let (completed, positions) =
            CompletedDiagnostics::admit_with(findings, None, ErrorPositions::observe)
                .map_err(ParseDiagnosticRefusal::Internal)?;
        Self::classify(completed, positions).map_err(ParseDiagnosticRefusal::Errors)
    }

    /// Check severity on an already completed batch.
    ///
    /// # Errors
    /// Returns completed findings when they contain an error-severity item.
    pub fn from_completed(findings: CompletedDiagnostics) -> Result<Self, ParseErrorDiagnostics> {
        let mut positions = None;
        for (index, finding) in findings.diagnostics().iter().enumerate() {
            ErrorPositions::observe(&mut positions, index, finding);
        }
        Self::classify(findings, positions)
    }

    const fn classify(
        findings: CompletedDiagnostics,
        errors: Option<ErrorPositions>,
    ) -> Result<Self, ParseErrorDiagnostics> {
        match errors {
            Some(errors) => Err(ParseErrorDiagnostics { findings, errors }),
            None => Ok(Self(findings)),
        }
    }

    /// Release admitted warnings for diagnostic reporting.
    #[must_use]
    pub fn into_diagnostics(self) -> Vec<ParseError> {
        self.0.into_diagnostics()
    }

    /// Admit the actual model while retaining an unreported recovery on refusal.
    ///
    /// Crate-private: a parse is admitted through `ErrorFreeChatFile::admit`,
    /// which takes the parser's own product, so no caller can pair an empty
    /// diagnostic batch with a model of its choosing.
    pub(crate) fn admit_file<D: ParsedDocument>(
        self,
        document: D,
    ) -> Result<ErrorFreeChatFile<D::Admitted>, UnreportedParse<D>> {
        let warnings = self.into_diagnostics();
        match document.first_recovery() {
            Some(recovered) => Err(UnreportedParse {
                document,
                warnings,
                recovered,
            }),
            None => Ok(ErrorFreeChatFile {
                document: document.admitted(),
                warnings,
            }),
        }
    }
}

/// Why a built model and its parse findings were not admitted.
#[derive(Debug)]
pub enum BuiltParseRefusal<Document = LenientChatFile> {
    /// The findings refused admission; the model is retained for reading.
    Findings {
        /// The model the parse built.
        document: Document,
        /// The refused findings.
        findings: ParseDiagnosticRefusal,
    },
    /// The model kept a line that did not parse without an error finding.
    Unreported(UnreportedParse<Document>),
}

impl<Admitted: super::AdmittedDocument> ErrorFreeChatFile<Admitted> {
    pub(crate) fn admit_built_payload<Document: ParsedDocument<Admitted = Admitted>>(
        document: Document,
        findings: Vec<ParseError>,
    ) -> Result<Self, BuiltParseRefusal<Document>> {
        match ParseWarnings::admit(findings) {
            Ok(warnings) => warnings
                .admit_file(document)
                .map_err(BuiltParseRefusal::Unreported),
            Err(findings) => Err(BuiltParseRefusal::Findings { document, findings }),
        }
    }
}

/// A native model that retained recovery without an error finding.
/// Its private constructor binds the model, warnings and actual recovery path.
#[derive(Debug)]
pub struct UnreportedParse<Document = LenientChatFile> {
    document: Document,
    warnings: Vec<ParseError>,
    recovered: RecoveredContent,
}

/// The owners an [`UnreportedParse`] may hold its read-only model in.
mod held {
    /// Read access to the held parse model.
    pub trait HeldParse {
        /// The parse's model.
        fn model(&self) -> &crate::ReadOnlyChatFile;
    }
    impl HeldParse for crate::LenientChatFile {
        fn model(&self) -> &crate::ReadOnlyChatFile {
            self.document()
        }
    }
    impl HeldParse for crate::SourceChatFile {
        fn model(&self) -> &crate::ReadOnlyChatFile {
            self.document()
        }
    }
    impl HeldParse for std::sync::Arc<crate::LenientChatFile> {
        fn model(&self) -> &crate::ReadOnlyChatFile {
            self.document()
        }
    }
}

impl<Document: held::HeldParse> UnreportedParse<Document> {
    /// Inspect the exact refused model without editing authority.
    pub fn document(&self) -> &crate::ReadOnlyChatFile {
        self.document.model()
    }

    /// Warning findings retained before structural admission.
    pub fn warnings(&self) -> &[ParseError] {
        &self.warnings
    }

    /// The actual recovery slot that prevented admission.
    pub const fn recovery(&self) -> &RecoveredContent {
        &self.recovered
    }

    /// Report the producer defect without inventing a source location.
    pub fn diagnostic(&self) -> ParseError {
        self.recovered.unreported_diagnostic()
    }

    /// The tool-failure evidence: the parse's warnings, then the producer
    /// defect, an internal finding. Validity is not determined.
    pub fn into_internal_failure(self) -> InternalFailure {
        let mut diagnostics = self.warnings;
        diagnostics.push(self.recovered.unreported_diagnostic());
        InternalFailure::of_failed_batch(diagnostics)
    }
}

impl UnreportedParse {
    /// The recovery path alone, dropping the refused model.
    #[must_use]
    pub fn into_recovery(self) -> RecoveredContent {
        self.recovered
    }
}

impl UnreportedParse<crate::SourceChatFile> {
    pub(super) fn into_detached(self) -> UnreportedParse {
        UnreportedParse {
            document: self.document.into_document(),
            warnings: self.warnings,
            recovered: self.recovered,
        }
    }

    /// Retain the recovery and its warnings for shared display readers.
    #[must_use]
    pub fn into_shared(self) -> UnreportedParse<Arc<LenientChatFile>> {
        let detached = self.into_detached();
        UnreportedParse {
            document: Arc::new(detached.document),
            warnings: detached.warnings,
            recovered: detached.recovered,
        }
    }
}

impl UnreportedParse<Arc<LenientChatFile>> {
    /// Share immutable model access while retaining the rejection owner.
    /// The shared model is the parse's read-only one, so unwrapping the
    /// `Arc` yields no editable file.
    #[must_use]
    pub fn shared_document(&self) -> Arc<LenientChatFile> {
        Arc::clone(&self.document)
    }
}
