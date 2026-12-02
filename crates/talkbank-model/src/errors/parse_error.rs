//! The [`ParseError`] diagnostic type with source-backed context for `miette` rendering.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use super::Span;
use super::codes::ErrorCode;
use super::context::ErrorContext;
use super::source_location::{DiagnosticLocation, ErrorLabel, Severity};
use miette::Diagnostic;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::fmt;
use thiserror::Error;

use super::builder::ParseErrorBuilder;

/// Structured parse/validation diagnostic with optional source-backed context.
///
/// A diagnostic has no severity of its own to set: [`severity`](Self::severity)
/// derives it from the code's registry kind, so no emit site can report a
/// finding at a severity its kind does not imply. The JSON form still carries
/// a `severity` field, always the derived value; reading ignores it and
/// derives the severity from the code again.
// Deserialize reads the fields below and ignores the wire's `severity`, which
// is re-derived from the code: a record written before a reclassification is
// read at today's severity rather than refused. It also ignores the wire's
// `speaker_timing`, which only the walk over a parsed file may make. The one
// reader today is model JSON import, which checks the shape of an utterance's `alignments` and then
// discards them.
#[derive(Clone, Debug, PartialEq, Error, Deserialize)]
#[non_exhaustive]
pub struct ParseError {
    /// Typed error code identifying the rule that fired (an
    /// [`ErrorCode`] enum variant such as `ErrorCode::UnparsableContent`,
    /// rendered as `E316` in output). It also decides the severity.
    pub code: ErrorCode,
    /// Source location
    pub location: DiagnosticLocation,
    /// Rich context for the error (optional - None when source not available during validation)
    pub context: Option<ErrorContext>,
    /// Optional secondary labels for multi-span diagnostics
    #[serde(default)]
    pub labels: Vec<ErrorLabel>,
    /// Human-readable error message (plain language).
    ///
    /// Downstream tools consume this text programmatically and surface it
    /// to their own users (e.g. Python bindings mapping diagnostics into
    /// their own structures), so message WORDING is part of the observable
    /// behavior of a release: rewording a message is a behavior change to
    /// note in the changelog, even though the type surface is unchanged.
    /// Match on [`code`](Self::code), never on this text.
    pub message: String,
    /// Optional suggestion for how to fix
    pub suggestion: Option<String>,
    /// The speaker timing finding this diagnostic reports, for the three
    /// diagnostics speaker timing produces (E701, E704 and the E362 document
    /// order inversion); `None` for every other diagnostic. Crate-private,
    /// and set only where speaker timing turns a finding into its diagnostic
    /// (span translation carries it along unchanged), so it
    /// always names the finding that produced this diagnostic. Reading JSON
    /// leaves it `None`: a finding is made only by the walk over a parsed
    /// file, never from a claim on the wire.
    #[serde(skip_deserializing)]
    pub(crate) speaker_timing: Option<Box<crate::validation::SpeakerTimingFinding>>,
}

impl ParseError {
    /// The speaker timing finding this diagnostic reports, when it is one of
    /// the diagnostics speaker timing produces (E701, E704, or the E362
    /// document order inversion). The same finding
    /// [`ChatFile::speaker_timing_findings`](crate::model::ChatFile::speaker_timing_findings)
    /// yields for the file.
    #[must_use]
    pub fn speaker_timing(&self) -> Option<&crate::validation::SpeakerTimingFinding> {
        self.speaker_timing.as_deref()
    }

    /// Attach the finding this diagnostic reports. Only speaker timing calls
    /// this, on the diagnostic it built from `finding`.
    #[must_use]
    pub(crate) fn with_speaker_timing(
        mut self,
        finding: crate::validation::SpeakerTimingFinding,
    ) -> Self {
        self.speaker_timing = Some(Box::new(finding));
        self
    }

    /// The severity this diagnostic reports, derived from its code's kind
    /// ([`DiagnosticKind::severity`](super::DiagnosticKind::severity)): an
    /// invalidity or a tool failure is an error, every other kind a warning.
    #[must_use]
    pub const fn severity(&self) -> Severity {
        self.code.severity()
    }

    /// Whether this diagnostic is an error (an invalidity or a tool
    /// failure), the severity that blocks admission.
    #[must_use]
    pub const fn is_error(&self) -> bool {
        matches!(self.severity(), Severity::Error)
    }

    /// Create a new parse error with all required fields.
    ///
    /// This is the most general constructor. Prefer [`at_span`](Self::at_span) or
    /// [`from_source_span`](Self::from_source_span) for the common cases, or
    /// [`build`](Self::build) for the builder pattern.
    ///
    /// # Parameters
    ///
    /// - `code`: The error code identifying the kind of diagnostic (e.g.,
    ///   `ErrorCode::MissingTerminator`); its registry kind decides the severity.
    /// - `location`: The source location (byte span, optional line/column).
    /// - `context`: Optional rich context for rendering source snippets. Pass `None`
    ///   when source text is not available (e.g., during post-parse validation).
    /// - `message`: Human-readable description of the problem.
    ///
    /// # Returns
    ///
    /// A fully constructed `ParseError` with no suggestion or secondary labels.
    pub fn new(
        code: ErrorCode,
        location: DiagnosticLocation,
        context: impl Into<Option<ErrorContext>>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code,
            location,
            context: context.into(),
            labels: Vec::new(),
            message: message.into(),
            suggestion: None,
            speaker_timing: None,
        }
    }

    /// Create an error anchored to a byte span without source context.
    ///
    /// This is the preferred constructor when source text is not available for
    /// snippet rendering (e.g., during validation passes that only have the AST).
    /// The resulting error will display byte offsets but no source-code snippet.
    ///
    /// # Parameters
    ///
    /// - `code`: The error code identifying the kind of diagnostic.
    /// - `span`: Byte range in the source file where the problem occurred.
    /// - `message`: Human-readable description of the problem.
    pub fn at_span(code: ErrorCode, span: Span, message: impl Into<String>) -> Self {
        Self::at_location(code, DiagnosticLocation::new(span), message)
    }

    /// Add a secondary label at a model value's location, when it has one.
    ///
    /// An unlocated value gets no label: a label needs a span to underline,
    /// and inventing one would point at the wrong place.
    #[must_use]
    pub fn with_label_at(self, location: crate::Location, message: impl Into<String>) -> Self {
        match location.span() {
            Some(span) => self.with_label(ErrorLabel::new(span, message)),
            None => self,
        }
    }

    /// Create a diagnostic at a location that may be unlocated, without context.
    ///
    /// The location is anything that converts into a [`DiagnosticLocation`]: a
    /// model value's [`Location`](crate::Location), a `Span`, or the
    /// diagnostic location itself.
    pub fn at_location(
        code: ErrorCode,
        location: impl Into<DiagnosticLocation>,
        message: impl Into<String>,
    ) -> Self {
        Self::new(code, location.into(), Option::<ErrorContext>::None, message)
    }

    /// Create an error anchored to a byte span with source-backed context.
    ///
    /// This is the preferred constructor during parsing, where the source text
    /// is available for rendering rich `miette` snippets with underlined spans.
    ///
    /// # Parameters
    ///
    /// - `code`: The error code identifying the kind of diagnostic.
    /// - `span`: Byte range in the source file where the problem occurred.
    /// - `source_text`: The surrounding source text for snippet rendering (typically
    ///   the full line or a few lines around the error).
    /// - `offending_text`: The specific text within `source_text` that caused the
    ///   error, used as the primary label in rendered diagnostics.
    /// - `message`: Human-readable description of the problem.
    pub fn from_source_span(
        code: ErrorCode,
        span: Span,
        source_text: impl Into<String>,
        offending_text: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self::new(
            code,
            DiagnosticLocation::new(span),
            ErrorContext::new(source_text, span, offending_text),
            message,
        )
    }

    /// Start building a new parse error with ergonomic builder pattern.
    ///
    /// # Example
    ///
    /// ```
    /// use talkbank_model::{ParseError, ErrorCode, Severity};
    ///
    /// let error = ParseError::build(ErrorCode::InvalidMediaBullet)
    ///     .at(10, 20)
    ///     .message("Invalid media bullet format")
    ///     .suggestion("Use format: ·start_end·")
    ///     .finish();
    /// assert_eq!(error.severity(), Severity::Error);
    /// ```
    #[must_use]
    pub const fn build(code: ErrorCode) -> ParseErrorBuilder {
        ParseErrorBuilder::new(code)
    }

    /// Create a simple internal error for unexpected conditions.
    ///
    /// Use this for internal parser errors that indicate bugs or
    /// unimplemented features rather than user-facing CHAT errors.
    /// The error code is always [`ErrorCode::InternalError`], an internal
    /// failure and so an error, with no source context.
    ///
    /// # Parameters
    ///
    /// - `message`: Description of the internal problem.
    /// - `span`: Byte range where the unexpected condition occurred.
    pub fn internal(message: impl Into<String>, span: Span) -> Self {
        Self::new(
            ErrorCode::InternalError,
            DiagnosticLocation::new(span),
            None,
            message,
        )
    }

    /// Trailing whitespace after a header that has no content
    /// (`@UTF8`, `@Begin`, `@End`, `@New Episode`, `@Blank`), at `span`, the
    /// whitespace. One constructor, so both backends and both the
    /// whole-file and the fragment parse report it alike (E316).
    #[must_use]
    pub fn trailing_header_whitespace(span: Span) -> Self {
        Self::new(
            ErrorCode::UnparsableContent,
            DiagnosticLocation::new(span),
            None,
            "Trailing whitespace after the header",
        )
        .with_suggestion("Remove the spaces or tabs after the header name")
    }

    /// Add a suggestion for how to fix this error.
    ///
    /// The suggestion is displayed as a `help:` line in `miette` output.
    /// Returns `self` for method chaining.
    #[must_use]
    pub fn with_suggestion(mut self, suggestion: impl Into<String>) -> Self {
        self.suggestion = Some(suggestion.into());
        self
    }

    /// Add a secondary label pointing to a related source span.
    ///
    /// Secondary labels appear as additional underlined spans in `miette`
    /// output, providing context such as "first declared here" or
    /// "expected type from this". Returns `self` for method chaining.
    #[must_use]
    pub fn with_label(mut self, label: ErrorLabel) -> Self {
        self.labels.push(label);
        self
    }

    /// The page documenting this diagnostic: its code's page, derived when
    /// asked rather than stored, so every diagnostic of a code links to the
    /// same page and no copy can go stale.
    #[must_use]
    pub fn help_url(&self) -> String {
        self.code.documentation_url()
    }
}

impl fmt::Display for ParseError {
    /// Render a concise diagnostic summary for logs/CLI output.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}[{}]: {} ({})",
            self.severity(),
            self.code,
            self.message,
            self.location
        )
    }
}

impl Diagnostic for ParseError {
    /// Expose machine-readable diagnostic code to `miette`.
    fn code<'a>(&'a self) -> Option<Box<dyn std::fmt::Display + 'a>> {
        Some(Box::new(self.code.as_str()))
    }

    /// Expose severity level to `miette`.
    fn severity(&self) -> Option<miette::Severity> {
        Some(self.severity().into())
    }

    /// Expose suggestion text as optional help message.
    fn help<'a>(&'a self) -> Option<Box<dyn std::fmt::Display + 'a>> {
        self.suggestion
            .as_ref()
            .map(|s| Box::new(s) as Box<dyn std::fmt::Display>)
    }

    /// Expose documentation URL when available.
    fn url<'a>(&'a self) -> Option<Box<dyn std::fmt::Display + 'a>> {
        Some(Box::new(self.help_url()))
    }

    /// Provide primary and secondary labeled spans for rich diagnostics.
    fn labels(&self) -> Option<Box<dyn Iterator<Item = miette::LabeledSpan> + '_>> {
        let ctx = self.context.as_ref()?;

        let mut labels = Vec::with_capacity(1 + self.labels.len());

        // Primary location, use context.span (relative to source_text)
        // not location.span (absolute file offsets).
        // No offset adjustment needed: ErrorContext handles line
        // numbering natively via read_span, so spans are used as-is.
        labels.push(miette::LabeledSpan::new_with_span(
            Some("here".to_string()),
            ctx.span,
        ));

        // Compatibility rendering of producer-supplied context. Full-source
        // rendering uses SourceDiagnostic, which admits absolute labels and
        // owns their separate display-local projection without mutating these.
        for label in &self.labels {
            labels.push(miette::LabeledSpan::new_with_span(
                Some(label.message.clone()),
                label.span,
            ));
        }

        Some(Box::new(labels.into_iter()))
    }

    /// Provide source text/snippet provider for `miette` rendering.
    fn source_code(&self) -> Option<&dyn miette::SourceCode> {
        let ctx = self.context.as_ref()?;

        if ctx.source_text.is_empty() {
            return None;
        }

        // Context is publicly mutable. Borrow its current source instead of
        // retaining a stale copy after the first rendering.
        Some(ctx as &dyn miette::SourceCode)
    }
}

// The JSON form of a `ParseError`: the struct's fields, borrowed, plus
// `severity`, which the struct derives from its code instead of storing.
// Reading ignores `severity` and re-derives it from the code, rather than
// trust a field written under an earlier classification. Its doc comments
// are the published schema's descriptions.
/// Structured parse/validation diagnostic with optional source-backed context.
/// Its severity is the one its code's registry kind implies.
#[derive(Serialize, JsonSchema)]
#[schemars(rename = "ParseError")]
struct ParseErrorWire<'a> {
    /// Typed error code identifying the rule that fired (an
    /// [`ErrorCode`] enum variant such as `ErrorCode::UnparsableContent`,
    /// rendered as `E316` in output). It also decides the severity.
    code: ErrorCode,
    /// Error or warning, always the severity the code's registry kind
    /// implies: an invalidity or a tool failure is an error, every other
    /// kind a warning.
    severity: Severity,
    /// Source location
    location: &'a DiagnosticLocation,
    /// Rich context for the error (optional - None when source not available during validation)
    #[serde(skip_serializing_if = "Option::is_none")]
    context: &'a Option<ErrorContext>,
    /// Optional secondary labels for multi-span diagnostics
    // `default` keeps the schema saying what the writer does: an empty list
    // is omitted, so the key is optional.
    #[serde(skip_serializing_if = "<[ErrorLabel]>::is_empty", default)]
    labels: &'a [ErrorLabel],
    /// Human-readable error message (plain language).
    ///
    /// Downstream tools consume this text programmatically and surface it
    /// to their own users (e.g. Python bindings mapping diagnostics into
    /// their own structures), so message WORDING is part of the observable
    /// behavior of a release: rewording a message is a behavior change to
    /// note in the changelog, even though the type surface is unchanged.
    /// Match on [`code`](Self::code), never on this text.
    message: &'a str,
    /// Optional suggestion for how to fix
    #[serde(skip_serializing_if = "Option::is_none")]
    suggestion: &'a Option<String>,
    /// The speaker timing finding this diagnostic reports: present on E701,
    /// E704 and the E362 document order inversion, absent on every other
    /// diagnostic.
    #[serde(skip_serializing_if = "Option::is_none")]
    speaker_timing: Option<&'a crate::validation::SpeakerTimingFinding>,
}

impl<'a> ParseErrorWire<'a> {
    /// Borrow every field of `error`. Exhaustive destructuring, so a field
    /// added to `ParseError` fails to compile here until it is written.
    fn of(error: &'a ParseError) -> Self {
        let ParseError {
            code,
            location,
            context,
            labels,
            message,
            suggestion,
            speaker_timing,
        } = error;
        Self {
            code: *code,
            severity: error.severity(),
            location,
            context,
            labels,
            message,
            suggestion,
            speaker_timing: speaker_timing.as_deref(),
        }
    }
}

impl Serialize for ParseError {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        ParseErrorWire::of(self).serialize(serializer)
    }
}

/// The schema of a [`ParseError`] is the schema of its JSON form.
impl JsonSchema for ParseError {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        ParseErrorWire::schema_name()
    }

    fn schema_id() -> std::borrow::Cow<'static, str> {
        ParseErrorWire::schema_id()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        ParseErrorWire::json_schema(generator)
    }
}
