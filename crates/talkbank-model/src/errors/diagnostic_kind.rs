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

