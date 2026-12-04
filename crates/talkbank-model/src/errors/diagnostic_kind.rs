//! Intrinsic diagnostic categories, and the severity each one implies.
//!
//! `spec/codes/error-codes.toml` owns the per-code classification; regenerate
//! the exhaustive lookup with `just spec-gen`. Severity is not a validity
//! verdict: an internal failure blocks successful admission but says nothing
//! about whether the source is valid CHAT. Consumers must inspect the kind
//! before suppressing diagnostics for display.
//!
//! # One owner of severity
//!
//! A diagnostic's [`Severity`] is a function of its code's kind, never a
//! choice made where the diagnostic is emitted:
//! [`DiagnosticKind::severity`] is the one table, every
//! [`ParseError`] reports it, and `chatter validate`, the
//! JSON outputs and the language server all show it. Before this, each emit
//! site passed a severity by hand, and the site and the registry drifted
//! apart: invalidities emitted as warnings let a file the registry called
//! invalid pass validation. A code whose findings need two severities has two
//! meanings and is split into two codes. Registry admission also ties a
//! code's prefix to its kind (`E` for an error kind, `W` for a warning kind),
//! so the code a reader sees states its severity.

use super::codes::ErrorCode;
use super::source_location::Severity;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// What a diagnostic intrinsically IS: a property of the *rule* that emits
/// it, never a property of the file being validated and never a property
/// of the consumer asking about it.
///
/// Every [`ErrorCode`] has exactly one `DiagnosticKind`, looked up via
/// [`kind_of`], and the kind decides its [`Severity`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticKind {
    /// The tool failed. Always blocks admission, without asserting
    /// that the input is invalid CHAT.
    InternalFailure,
    /// Violates the spec, or the construct does not make sense. The
    /// ONLY kind that asserts the input is not valid CHAT.
    Invalidity,
    /// Chatter preserves the construct but does not yet interpret it: a
    /// chatter coverage gap (e.g. an unsupported `@Media` value that is
    /// kept verbatim for roundtrip), never a fault in the file itself.
    Unmodeled,
    /// Valid now, discouraged, on a sunset path toward becoming an
    /// [`Invalidity`](Self::Invalidity) at a future date.
    Deprecation,
    /// Valid, purely stylistic (e.g. inconsistent whitespace CLAN CHECK
    /// would flag but that does not change meaning).
    Style,
}

impl DiagnosticKind {
    /// The severity a diagnostic of this kind reports: an invalidity or a
    /// tool failure is an error; an unmodeled construct, a style notice or a
    /// deprecation is a warning.
    ///
    /// This is the severity every [`ParseError`](super::ParseError) carries
    /// ([`ParseError::severity`](super::ParseError::severity) derives it from
    /// the code), so a finding cannot be reported at a severity its kind
    /// does not imply. Exhaustive, so a new kind has to decide its severity
    /// here.
    #[must_use]
    pub const fn severity(self) -> Severity {
        match self {
            Self::Invalidity | Self::InternalFailure => Severity::Error,
            Self::Unmodeled | Self::Deprecation | Self::Style => Severity::Warning,
        }
    }
}

/// Look up a code's intrinsic [`DiagnosticKind`].
///
/// Delegates to the GENERATED `generated_diagnostic_kind::kind_of_from_spec`,
/// an exhaustive match over every [`ErrorCode`] variant with no `_ =>`
/// wildcard arm: adding a new `ErrorCode` variant without regenerating (or
/// hand-extending) that match is a COMPILE ERROR. That property is
/// deliberate and is the entire point of this registry (see the module
/// docs): a code's kind decides its severity, so every code must have one,
/// and a wildcard arm here would let a new code inherit a severity nobody
/// chose.
///
/// To change a classification, edit the code's `kind` in
/// `spec/codes/error-codes.toml` and regenerate; never hand-edit the
/// generated match.
#[must_use]
pub const fn kind_of(code: ErrorCode) -> DiagnosticKind {
    super::generated_diagnostic_kind::kind_of_from_spec(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pins the exact spec-derived classification: every code is
    /// `Invalidity` EXCEPT the codes named here. A change to this test is a
    /// deliberate reclassification (edit the code registry's `kind`,
    /// regenerate, then update this list to match) and must never
    /// be a silent drive-by edit made only to turn the test green.
    /// Guards: Every generated code retains its chosen invalidity, internal, coverage-gap or style
    ///   classification.
    /// Kind: contract
    /// Not a type: The closed diagnostic-kind enum constrains dispatch, while generated
    ///   metadata binds each error code to its kind. Correct code-to-kind metadata
    ///   remains a semantic specification obligation beyond enum exhaustiveness.
    /// State: none
    /// Concurrency: none
    #[test]
    fn kind_of_matches_the_spec_derived_classification() {
        let non_invalidity: &[(ErrorCode, DiagnosticKind)] = &[
            (ErrorCode::InternalError, DiagnosticKind::InternalFailure),
            (ErrorCode::UnknownError, DiagnosticKind::InternalFailure), // E999: a diagnostic built without a code is Chatter's fault.
            (
                ErrorCode::MediaFilenameNonCanonicalUnicode,
                DiagnosticKind::Style,
            ), // W109: canonical-equivalent names are a style notice, not E531.
            (ErrorCode::MediaFilenameCaseDiffers, DiagnosticKind::Style), // W110: case-only difference.
            (ErrorCode::CommentedStandardTier, DiagnosticKind::Style), // W111: naming suspicion leaves custom payloads valid and opaque.
            (ErrorCode::AlignmentNotChecked, DiagnosticKind::Unmodeled), // W600: a check that did not run, not a file fault (2026-11-25).
            (ErrorCode::UnresolvedOverlapStart, DiagnosticKind::Unmodeled), // W347: an unindexed pairing is Chatter's inference, not the file's claim (2026-11-25).
            (
                ErrorCode::RedundantExplicitWordLanguage,
                DiagnosticKind::Style,
            ), // W257: a word marker repeating the language in force changes no language (2026-12-04, formerly E257).
            (ErrorCode::RedundantUtteranceLanguage, DiagnosticKind::Style), // W780: a precode naming the language in force changes no language (2026-12-04, formerly E780).
        ];

        for code in ErrorCode::iter() {
            let expected = non_invalidity
                .iter()
                .find(|(c, _)| c == code)
                .map_or(DiagnosticKind::Invalidity, |(_, kind)| *kind);
            assert_eq!(
                kind_of(*code),
                expected,
                "code {code} does not match the expected spec-derived kind; \
                 if this is a deliberate reclassification, update this \
                 test's `non_invalidity` list to match"
            );
        }
    }
}
