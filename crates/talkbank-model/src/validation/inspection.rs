//! Completed review of raw producer input, with no new admission authority.

use super::{AlignmentValidation, ReportCoverage, ValidationFailure};
use crate::model::TranscriptName;
use crate::{
    ChatFile, CompletedDiagnostics, ErrorCollector, InternalFailure, LenientChatFile,
    RuleSelection, SourceChatFile,
};

/// An immutable review owns the original raw input and completed findings.
///
/// Only reviewing a raw `ChatFile`, or a parse's read-only
/// [`LenientChatFile`], creates it; the review holds the same kind of model
/// it reviewed, so reviewing a parse yields no editable file. It grants no
/// accepted-model, parse-admission or writing capability. Existing input
/// health is retained.
#[derive(Debug)]
pub struct ModelReview<Document = ChatFile> {
    document: Document,
    diagnostics: CompletedDiagnostics,
    rules: RuleSelection,
    name: crate::model::OwnedTranscriptName,
}

impl ChatFile {
    /// Review raw producer input once, retaining computations and findings:
    /// alignment, then complete validation under `rules`, as a report.
    /// Internal failure retains the same model, findings, rules and name in
    /// `ValidationFailure`. Input findings may remain in a completed review.
    pub fn review_with_policy(
        self,
        rules: RuleSelection,
        name: TranscriptName<'_>,
    ) -> Result<ModelReview, ValidationFailure> {
        ModelReview::run(self, rules, name, ChatFile::report).map_err(|(document, failure)| {
            ValidationFailure::from_internal(document, failure, rules, name)
        })
    }
}

impl LenientChatFile {
    /// Review a parse's model once, as [`ChatFile::review_with_policy`]
    /// reviews a raw one; the review keeps the model read-only.
    ///
    /// # Errors
    /// The validator's own failure; validity was not determined.
    pub fn review_with_policy(
        self,
        rules: RuleSelection,
        name: TranscriptName<'_>,
    ) -> Result<ModelReview<Self>, InternalFailure> {
        ModelReview::run(self, rules, name, LenientChatFile::report).map_err(|(_, failure)| failure)
    }
}

impl SourceChatFile {
    pub(crate) fn review_with_policy(
        self,
        rules: RuleSelection,
        name: TranscriptName<'_>,
    ) -> Result<ModelReview<Self>, InternalFailure> {
        ModelReview::run(self, rules, name, SourceChatFile::report).map_err(|(_, failure)| failure)
    }
}

impl ModelReview<LenientChatFile> {
    /// The parse's model, still read-only, with this review's computations
    /// withdrawn, and the review's findings.
    #[must_use]
    pub fn into_uncomputed(mut self) -> (LenientChatFile, CompletedDiagnostics) {
        self.document.forget_validation_metadata();
        (self.document, self.diagnostics)
    }
}

impl ModelReview {
    /// Original input with the computations performed by this review.
    #[must_use]
    pub const fn document(&self) -> &ChatFile {
        &self.document
    }
}

impl ModelReview<LenientChatFile> {
    /// The reviewed parse's model, read-only, with this review's computations.
    #[must_use]
    pub fn document(&self) -> &crate::ReadOnlyChatFile {
        self.document.document()
    }
}

impl ModelReview<SourceChatFile> {
    /// The original source parse with this review's retained alignment.
    #[must_use]
    pub const fn document(&self) -> &crate::ReadOnlyChatFile {
        self.document.document()
    }
}

impl<Document> ModelReview<Document> {
    fn run(
        mut document: Document,
        rules: RuleSelection,
        name: TranscriptName<'_>,
        report: impl FnOnce(&mut Document, ReportCoverage, &ErrorCollector, TranscriptName<'_>),
    ) -> Result<Self, (Document, InternalFailure)> {
        let findings = ErrorCollector::new();
        let coverage = ReportCoverage::new(rules, AlignmentValidation::IncludeTierAlignment);
        report(&mut document, coverage, &findings, name);
        match CompletedDiagnostics::admit(findings.into_vec()) {
            Ok(diagnostics) => Ok(Self {
                document,
                diagnostics,
                rules,
                name: name.to_owned_name(),
            }),
            Err(failure) => Err((document, failure)),
        }
    }

    /// Complete findings after intrinsic internal-failure admission.
    #[must_use]
    pub fn diagnostics(&self) -> &[crate::ParseError] {
        self.diagnostics.diagnostics()
    }
    /// Rules actually run (alignment is always computed).
    #[must_use]
    pub const fn rules(&self) -> RuleSelection {
        self.rules
    }
    /// Transcript name used by source-name-dependent rules.
    #[must_use]
    pub fn name(&self) -> TranscriptName<'_> {
        self.name.borrow()
    }
}

impl ModelReview {
    /// Return the same raw method input with its validation computations withdrawn.
    /// Semantic structure, source locations, line index and original parser health
    /// stay unchanged. This issues no new provenance or admission authority.
    /// No parsing or AST copy takes place. Further raw mutation remains subject
    /// to the raw model API's provenance obligations.
    #[must_use]
    pub fn into_uncomputed(mut self) -> (ChatFile, CompletedDiagnostics) {
        self.document.forget_validation_metadata();
        (self.document, self.diagnostics)
    }
}

impl<Document> ModelReview<Document> {
    /// Retain only completed findings, dropping the model without a withdrawal pass.
    #[must_use]
    pub fn into_diagnostics(self) -> CompletedDiagnostics {
        self.diagnostics
    }
}
