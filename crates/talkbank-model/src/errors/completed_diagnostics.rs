//! Admission of completed diagnostic batches, before presentation or caching.

use super::{DiagnosticKind, ParseError, kind_of};

/// Diagnostics from an attempt with no reported internal failure.
///
/// Not proof of CHAT validity: invalidity findings may remain. There is no
/// mutable access, deserialization, or unchecked constructor for this evidence.
#[derive(Debug)]
pub struct CompletedDiagnostics(Vec<ParseError>);

/// A failed tool attempt, retaining all diagnostics, including input findings.
/// Neither successful validation nor a file-invalid verdict can be inferred.
#[derive(Debug, Clone)]
pub struct InternalFailure(Vec<ParseError>);

impl CompletedDiagnostics {
    /// Classify the complete, unsuppressed batch by intrinsic kind.
    ///
    /// # Errors
    /// Returns the original diagnostics in an internal failure when any
    /// finding identifies a producer fault.
    pub fn admit(diagnostics: Vec<ParseError>) -> Result<Self, InternalFailure> {
        Self::admit_with(diagnostics, (), |(), _, _| {}).map(|(completed, ())| completed)
    }

    /// Inspect findings during intrinsic admission, without another traversal.
    /// Observed facts can be used only if the entire batch completed.
    pub(crate) fn admit_with<T>(
        diagnostics: Vec<ParseError>,
        mut facts: T,
        inspect: impl Fn(&mut T, usize, &ParseError),
    ) -> Result<(Self, T), InternalFailure> {
        for (index, diagnostic) in diagnostics.iter().enumerate() {
            if kind_of(diagnostic.code) == DiagnosticKind::InternalFailure {
                return Err(InternalFailure(diagnostics));
            }
            inspect(&mut facts, index, diagnostic);
        }
        Ok((Self(diagnostics), facts))
    }

    /// Append another admitted batch without repeating intrinsic classification.
    /// Both private payloads already exclude internal failures.
    pub fn append(&mut self, other: Self) {
        self.0.extend(other.0);
    }

    /// Inspect all findings before applying presentation policy.
    #[must_use]
    pub fn diagnostics(&self) -> &[ParseError] {
        &self.0
    }

    /// Keep and report the findings still applicable to the next phase.
    /// Filtering preserves completion evidence and diagnostic order.
    pub(crate) fn report_retaining(
        &mut self,
        errors: &impl crate::ErrorSink,
        keep: impl Fn(&ParseError) -> bool,
    ) -> usize {
        let before = self.0.len();
        self.0.retain(|diagnostic| {
            if keep(diagnostic) {
                errors.report_ref(diagnostic);
                true
            } else {
                false
            }
        });
        before - self.0.len()
    }

    /// Move the speaker timing observations out of the admitted diagnostic
    /// batch, dropping their diagnostics and the media finding that the
    /// retained obligation can discharge.
    /// The remaining diagnostics keep their order and completion evidence.
    pub(crate) fn defer_timing(
        &mut self,
        media: Option<&crate::validation::DeferredMedia>,
        errors: &impl crate::ErrorSink,
    ) -> (Vec<crate::validation::SpeakerTimingFinding>, usize) {
        use crate::validation::DeferredMedia;
        let media_code = match media {
            Some(DeferredMedia::UntimedLinked(_)) => {
                Some(crate::ErrorCode::MediaLinkageWithoutTiming)
            }
            Some(DeferredMedia::LinkagePending(_)) => {
                Some(crate::ErrorCode::MediaUnlinkedWithTiming)
            }
            None => None,
        };
        let mut speaker_timing = Vec::new();
        let mut deferred_errors = 0;
        self.0.retain_mut(|diagnostic| {
            if let Some(finding) = diagnostic.speaker_timing.take() {
                speaker_timing.push(*finding);
            } else if Some(diagnostic.code) != media_code {
                errors.report_ref(diagnostic);
                return true;
            }
            deferred_errors += 1;
            false
        });
        (speaker_timing, deferred_errors)
    }

    /// Discard completion evidence and recover the original diagnostics.
    #[must_use]
    pub fn into_diagnostics(self) -> Vec<ParseError> {
        self.0
    }
}

impl InternalFailure {
    /// A fault the tool detected in itself, such as two of its own values
    /// disagreeing, recorded as one internal-error diagnostic at `span`.
    /// [`ErrorCode::InternalError`](super::ErrorCode::InternalError) is an
    /// internal-failure kind, so this is exactly what admission would decide
    /// for that diagnostic.
    pub fn tool_fault(message: impl Into<String>, span: crate::Span) -> Self {
        Self(vec![ParseError::internal(message, span)])
    }

    /// A batch that intrinsic admission already refused: the caller held its
    /// `Err` and kept the diagnostics.
    pub(crate) const fn of_failed_batch(diagnostics: Vec<ParseError>) -> Self {
        Self(diagnostics)
    }

    /// An attempt that ended without a verdict for a reason none of its
    /// diagnostics states: every diagnostic, then one internal finding
    /// naming the cause.
    pub(crate) fn with_cause(mut diagnostics: Vec<ParseError>, cause: &str) -> Self {
        diagnostics.push(ParseError::at_location(
            super::ErrorCode::InternalError,
            super::DiagnosticLocation::Unlocated,
            cause,
        ));
        Self(diagnostics)
    }

    /// All findings from the failed attempt, without filtering or relabeling.
    #[must_use]
    pub fn diagnostics(&self) -> &[ParseError] {
        &self.0
    }

    /// Recover findings for presentation, without changing the failed verdict.
    #[must_use]
    pub fn into_diagnostics(self) -> Vec<ParseError> {
        self.0
    }
}

impl std::fmt::Display for InternalFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "internal tool failure; CHAT validity was not determined")?;
        for diagnostic in &self.0 {
            write!(f, "\n  {} {}", diagnostic.code.as_str(), diagnostic.message)?;
        }
        Ok(())
    }
}

impl std::error::Error for InternalFailure {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ErrorCode, Span};

    /// Boundary policy: retain mixed evidence, and distinguish completed
    /// invalidity from tool failure.
    /// Guards: An internal fault refuses completion and retains neighboring invalidity findings.
    /// Kind: boundary
    /// Not a type: `CompletedDiagnostics` admits complete unsuppressed findings by intrinsic kind,
    ///   with immutable completion and failure payloads, and severity is derived from that kind,
    ///   so no finding can disguise a fault. Which findings a refused batch keeps, and in what
    ///   order, remains an observable choice of the admission boundary.
    /// State: none
    /// Concurrency: none
    #[test]
    fn tool_failure_is_not_validity() -> Result<(), Box<dyn std::error::Error>> {
        let invalid =
            ParseError::at_span(ErrorCode::SyntaxError, Span::new(0, 1), "invalid syntax");
        assert!(CompletedDiagnostics::admit(vec![invalid.clone()]).is_ok());
        assert!(CompletedDiagnostics::admit(vec![]).is_ok());
        let internal = ParseError::internal("producer fault", Span::new(0, 1));
        let failure = CompletedDiagnostics::admit(vec![invalid, internal])
            .err()
            .ok_or("expected an error, found a success")?;
        assert_eq!(failure.diagnostics().len(), 2);
        assert_eq!(failure.diagnostics()[1].code, ErrorCode::InternalError);
        assert!(failure.to_string().contains("validity was not determined"));
        Ok(())
    }

    /// The direct constructor records exactly one internal-error diagnostic
    /// at the given span. Admission refuses that code, as
    /// `tool_failure_is_not_validity` shows.
    /// Guards: The direct tool-fault adapter records exactly one internal code at the supplied
    ///   source span.
    /// Kind: contract
    /// Not a type: `CompletedDiagnostics` admits complete unsuppressed findings by intrinsic kind,
    ///   with immutable completion and failure payloads. The error adapter must preserve the actual
    ///   code, count and source coordinates in its observable diagnostic.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_tool_fault_is_one_internal_error_at_its_span() -> Result<(), Box<dyn std::error::Error>> {
        let fault = InternalFailure::tool_fault("plan and document disagree", Span::new(3, 9));
        let [diagnostic] = fault.diagnostics() else {
            return Err("one diagnostic".into());
        };
        assert_eq!(diagnostic.code, ErrorCode::InternalError);
        assert_eq!(
            diagnostic.location.span().ok_or("located diagnostic")?,
            Span::new(3, 9)
        );
        Ok(())
    }
}
