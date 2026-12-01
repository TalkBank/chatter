//! Source observations and the same-verdict error-detection contract.
//!
//! Diagnostic identity is a measurement, not an acceptance condition. Keep
//! actual severity and stage; a warning cannot stand in for a missed error.

use std::collections::BTreeSet;
use std::fmt;

use talkbank_model::errors::diagnostic_kind::{DiagnosticKind, kind_of};
use talkbank_model::{ErrorCode, ErrorCollector, ParseError};

/// Specification examples are numbered from one, independently of siblings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ExampleOrdinal(usize);

impl ExampleOrdinal {
    pub(super) const fn from_zero_based(index: usize) -> Self {
        Self(index + 1)
    }
}

impl fmt::Display for ExampleOrdinal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// What a measured case is: a whole specification example, by its name
/// relative to `spec/`, or a fragment of some source with its one-based
/// ordinal among that source's fragments.
#[derive(Clone, Debug)]
pub(super) enum SpecLabel {
    /// A whole example file of the specification.
    Example(talkbank_parser_tests::example_claims::ExampleName),
    /// One fragment of a labelled source.
    Fragment { file: String, case: ExampleOrdinal },
}

impl SpecLabel {
    /// A fragment of the source labelled `file`.
    pub(super) fn new(file: &str, case: ExampleOrdinal) -> Self {
        Self::Fragment {
            file: file.to_owned(),
            case,
        }
    }
}

impl fmt::Display for SpecLabel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Example(name) => write!(f, "{}", name.display()),
            Self::Fragment { file, case } => write!(f, "{file}#{case}"),
        }
    }
}

/// Findings captured before model validation starts.
#[derive(Debug)]
pub(super) struct ParsingFindings(Vec<ParseError>);

impl ParsingFindings {
    pub(super) fn from_sink(sink: ErrorCollector) -> Self {
        Self(sink.into_vec())
    }
}

/// Findings captured by the shared validator, not by the parser.
pub(super) struct ValidationFindings(Vec<ParseError>);

impl ValidationFindings {
    pub(super) fn from_sink(sink: ErrorCollector) -> Self {
        Self(sink.into_vec())
    }
}

/// An immutable observation; the two phase types cannot be interchanged.
pub(super) struct BackendReport {
    parsing: ParsingFindings,
    validation: ValidationFindings,
}

impl BackendReport {
    pub(super) const fn new(parsing: ParsingFindings, validation: ValidationFindings) -> Self {
        Self {
            parsing,
            validation,
        }
    }

    pub(super) fn diagnostics(&self) -> impl Iterator<Item = &ParseError> {
        self.parsing.0.iter().chain(&self.validation.0)
    }

    /// Code-set equality remains informative, but never determines acceptance.
    pub(super) fn codes(&self) -> BTreeSet<ErrorCode> {
        self.diagnostics().map(|finding| finding.code).collect()
    }

    fn first_error(&self) -> Option<ErrorFinding<'_>> {
        self.diagnostics()
            .find(|finding| finding.is_error())
            .map(ErrorFinding)
    }

    fn internal_failure(&self) -> Option<&ParseError> {
        self.diagnostics()
            .find(|finding| kind_of(finding.code) == DiagnosticKind::InternalFailure)
    }
}

impl fmt::Display for BackendReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (name, findings) in [
            ("parse", &self.parsing.0),
            ("validation", &self.validation.0),
        ] {
            write!(f, "{name} [")?;
            for (index, finding) in findings.iter().enumerate() {
                if index > 0 {
                    f.write_str(", ")?;
                }
                write!(
                    f,
                    "{} {:?} {:?}",
                    finding.code,
                    finding.severity(),
                    finding.location
                )?;
            }
            f.write_str("] ")?;
        }
        Ok(())
    }
}

/// Only observing actual error severity can issue this evidence.
pub(super) struct ErrorFinding<'report>(&'report ParseError);

impl ErrorFinding<'_> {
    pub(super) const fn diagnostic(&self) -> &ParseError {
        self.0
    }
}

/// A backend identity, not an interchangeable display string.
pub(super) enum Backend {
    TreeSitter,
    Re2c,
}

impl fmt::Display for Backend {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TreeSitter => "tree-sitter",
            Self::Re2c => "re2c",
        })
    }
}

/// Derived from immutable observations, with no baseline exemption route.
/// The backends must reach the same verdict; codes, places, counts and
/// stages may differ.
pub(super) enum Detection<'report> {
    /// Neither backend reported an error.
    BothAccepted,
    /// Both reported an error, regardless of code or recovery stage.
    BothRejected,
    /// Only `rejected_by` reported an error: one backend accepts input the
    /// other rejects.
    Disagreement {
        rejected_by: Backend,
        finding: ErrorFinding<'report>,
    },
    /// Tool failure is broken measurement, never successful rejection proof.
    ToolFailure {
        backend: Backend,
        finding: &'report ParseError,
    },
}

/// One source example, measured through both native backends.
pub(super) struct CaseReport {
    pub(super) label: SpecLabel,
    pub(super) tree_sitter: BackendReport,
    pub(super) re2c: BackendReport,
}

impl CaseReport {
    pub(super) fn detection(&self) -> Detection<'_> {
        for (backend, report) in [
            (Backend::TreeSitter, &self.tree_sitter),
            (Backend::Re2c, &self.re2c),
        ] {
            if let Some(finding) = report.internal_failure() {
                return Detection::ToolFailure { backend, finding };
            }
        }
        match (self.tree_sitter.first_error(), self.re2c.first_error()) {
            (None, None) => Detection::BothAccepted,
            (Some(_), Some(_)) => Detection::BothRejected,
            (Some(finding), None) => Detection::Disagreement {
                rejected_by: Backend::TreeSitter,
                finding,
            },
            (None, Some(finding)) => Detection::Disagreement {
                rejected_by: Backend::Re2c,
                finding,
            },
        }
    }

    pub(super) fn detail(&self) -> String {
        format!(
            "{}: tree-sitter {}; re2c {}",
            self.label, self.tree_sitter, self.re2c
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use talkbank_model::ErrorSink;

    fn findings(code: ErrorCode) -> ErrorCollector {
        let sink = ErrorCollector::new();
        sink.report(ParseError::at_location(
            code,
            talkbank_model::Location::Unlocated,
            "instrument policy control",
        ));
        sink
    }

    fn observed(parse: ErrorCollector, validation: ErrorCollector) -> BackendReport {
        BackendReport::new(
            ParsingFindings::from_sink(parse),
            ValidationFindings::from_sink(validation),
        )
    }

    fn case(tree_sitter: BackendReport, re2c: BackendReport) -> CaseReport {
        CaseReport {
            label: SpecLabel::new("instrument", ExampleOrdinal::from_zero_based(0)),
            tree_sitter,
            re2c,
        }
    }

    fn canonical_error() -> BackendReport {
        observed(
            findings(ErrorCode::UnparsableContent),
            ErrorCollector::new(),
        )
    }

    // Test state error-parity-model-state: shared typed in-memory diagnostic doubles representing
    // parsing and validation observations, with no real resources.

    // Test concurrency error-parity-model-isolation: none, each observation owns its collectors
    // and immutable report values.

    /// Survives: verdict policy, not diagnostic identity or implementation.
    /// Guards: different diagnostic identities and stages are the same rejecting verdict.
    /// Kind: policy
    /// Not a type: typed phase observations preserve evidence while which differences count is a semantic policy: identical diagnostics are a non-goal.
    /// State: [error-parity-model-state]
    /// Concurrency: [error-parity-model-isolation]
    #[test]
    fn different_error_codes_and_stages_satisfy_detection() {
        let report = case(
            canonical_error(),
            observed(
                ErrorCollector::new(),
                findings(ErrorCode::UnparsableUtterance),
            ),
        );
        assert!(matches!(report.detection(), Detection::BothRejected));
        assert_ne!(report.tree_sitter.codes(), report.re2c.codes());
    }

    /// Survives: planted silence and warning-only output must both fail.
    /// Guards: silence and a warning-kind finding fail to satisfy an observed error.
    /// Kind: policy
    /// Not a type: severity is derived from the code's kind while the acceptance implication across independently supplied observations remains policy.
    /// State: [error-parity-model-state]
    /// Concurrency: [error-parity-model-isolation]
    #[test]
    fn silence_and_warning_only_output_cannot_satisfy_an_error() {
        for sink in [
            ErrorCollector::new(),
            findings(ErrorCode::MediaFilenameNonCanonicalUnicode),
        ] {
            let report = case(canonical_error(), observed(sink, ErrorCollector::new()));
            let Detection::Disagreement {
                rejected_by: Backend::TreeSitter,
                finding,
            } = report.detection()
            else {
                panic!("{}", report.detail());
            };
            assert_eq!(finding.diagnostic().code, ErrorCode::UnparsableContent);
        }
    }

    /// Survives: the verdict requirement holds in both directions.
    /// Guards: an error only re2c reports is a disagreement, and warnings alone are acceptance.
    /// Kind: policy
    /// Not a type: the closed observation graph cannot select which verdict differences count by itself.
    /// State: [error-parity-model-state]
    /// Concurrency: [error-parity-model-isolation]
    #[test]
    fn verdicts_must_agree_in_both_directions() {
        for sink in [
            ErrorCollector::new(),
            findings(ErrorCode::MediaFilenameNonCanonicalUnicode),
        ] {
            let report = case(observed(sink, ErrorCollector::new()), canonical_error());
            assert!(matches!(
                report.detection(),
                Detection::Disagreement {
                    rejected_by: Backend::Re2c,
                    ..
                }
            ));
        }
        let warned = || {
            observed(
                findings(ErrorCode::MediaFilenameNonCanonicalUnicode),
                ErrorCollector::new(),
            )
        };
        assert!(matches!(
            case(
                warned(),
                observed(ErrorCollector::new(), ErrorCollector::new())
            )
            .detection(),
            Detection::BothAccepted
        ));
    }

    /// Survives: internal failure is not detection of an input error.
    /// Guards: an internal failure in either backend refuses the comparison.
    /// Kind: policy
    /// Not a type: typed observations retain diagnostic kinds while the instrument must implement its explicit tool-failure policy.
    /// State: [error-parity-model-state]
    /// Concurrency: [error-parity-model-isolation]
    #[test]
    fn internal_failure_refuses_measurement_in_either_backend() {
        let failed = || observed(findings(ErrorCode::InternalError), ErrorCollector::new());
        for report in [
            case(failed(), canonical_error()),
            case(canonical_error(), failed()),
        ] {
            assert!(matches!(report.detection(), Detection::ToolFailure { .. }));
            assert!(report.detail().contains("Unlocated"));
        }
    }
}
