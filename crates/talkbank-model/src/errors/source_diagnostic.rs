//! Immutable diagnostic evidence paired with checked, display-local coordinates.

use super::chat_formatting::ProjectedDisplayRange;
use super::positioned::PositionedFinding;
use super::{DiagnosticLocation, LineColumn, ParseError, SourceIndex, Span};
use miette::Diagnostic;
use std::fmt;
use std::num::NonZeroUsize;

/// Why source coordinates could not be admitted for presentation.
///
/// This is a context failure, not a new CHAT diagnostic or validation verdict.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DiagnosticSourceError {
    /// The primary span is reversed, out of range, or splits a UTF-8 scalar.
    #[error("primary span {span:?} is not a UTF-8 range in source length {source_len}")]
    PrimaryRange {
        /// Rejected absolute primary range, unchanged.
        span: Span,
        /// Supplied source length in bytes.
        source_len: usize,
    },
    /// A secondary span cannot be interpreted in the supplied source.
    #[error("label {index} span {span:?} is not a UTF-8 range in source length {source_len}")]
    LabelRange {
        /// Zero-based index in the original label list.
        index: usize,
        /// Rejected absolute secondary range, unchanged.
        span: Span,
        /// Supplied source length in bytes.
        source_len: usize,
    },
    /// No source bytes are available to show a context window.
    #[error("the source buffer is empty")]
    EmptySource,
    /// The diagnostic concerns a value with no source position, so there is
    /// no window of the source to show.
    #[error("the diagnostic has no source location")]
    Unlocated,
}

/// A checked projection, never an absolute-source `ParseError`.
///
/// Construction is private. Its primary context and secondary labels share one
/// display-local coordinate space; the file location retains absolute bytes.
#[derive(Clone, PartialEq, Eq)]
pub struct DiagnosticPresentation {
    span: Span,
    position: LineColumn,
    pub(super) context: DiagnosticContext,
    pub(super) labels: Vec<DiagnosticLabel>,
}

/// A source window in display coordinates, with a mandatory first file line.
///
/// Only presentation builds one, from the file's own source at render time;
/// no diagnostic carries source text of its own. It cannot be constructed or
/// edited by presentation consumers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticContext {
    pub(super) source_text: String,
    pub(super) span: DisplaySpan,
    pub(super) first_line: NonZeroUsize,
}

impl DiagnosticContext {
    /// Projected display text, not the original file bytes.
    #[must_use]
    pub fn source_text(&self) -> &str {
        &self.source_text
    }
    /// Primary highlight in `source_text()`.
    #[must_use]
    pub const fn span(&self) -> DisplaySpan {
        self.span
    }
    /// One-based file line at the start of this window.
    #[must_use]
    pub const fn first_line(&self) -> usize {
        self.first_line.get()
    }

    /// The window's lines in order, split by the same LF, CRLF and CR rule as
    /// every line number Chatter reports, each with its file line number and
    /// the part of the primary span that falls on it. A surface that draws
    /// the snippet itself (the TUI) reads this instead of mapping the source
    /// a second time; it only has to measure the highlight's terminal width.
    pub fn lines(&self) -> impl Iterator<Item = ContextLine<'_>> {
        let span = self.span;
        let mut number = Some(self.first_line);
        super::physical_lines::PhysicalLines::new(&self.source_text).map_while(move |line| {
            // A window past `usize::MAX` lines cannot exist; stop rather than wrap.
            let this = number?;
            number = this.checked_add(1);
            Some(ContextLine {
                number: this,
                text: line.text(),
                highlight: highlight_on(span, &line),
            })
        })
    }
}

/// The part of `span` on `line` of the display text: the line's text before
/// it and the highlighted text. A zero-width span, or one that begins on the
/// line's terminator, highlights an empty point on its own line.
fn highlight_on<'a>(
    span: DisplaySpan,
    line: &super::physical_lines::PhysicalLine<'a>,
) -> Option<(&'a str, &'a str)> {
    let from = span.start().max(line.start());
    let to = span.end().min(line.end());
    let starts_here = (line.start()..=line.end()).contains(&span.start());
    (from < to || (from == to && starts_here)).then(|| {
        let text = line.text();
        (
            &text[..from - line.start()],
            &text[from - line.start()..to - line.start()],
        )
    })
}

/// One line of a [`DiagnosticContext`] window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextLine<'a> {
    number: NonZeroUsize,
    text: &'a str,
    highlight: Option<(&'a str, &'a str)>,
}

impl<'a> ContextLine<'a> {
    /// One-based line number in the file.
    #[must_use]
    pub const fn number(&self) -> NonZeroUsize {
        self.number
    }

    /// The line's display text, without its terminator.
    #[must_use]
    pub const fn text(&self) -> &'a str {
        self.text
    }

    /// The text before the highlight and the highlighted text, when the
    /// primary span falls on this line. The highlighted text is empty for a
    /// zero-width span.
    #[must_use]
    pub const fn highlight(&self) -> Option<(&'a str, &'a str)> {
        self.highlight
    }
}

/// Read a borrowed snippet of the display window, numbered from the file's
/// own first line and labelled with the file's name.
fn read_source_span<'a>(
    name: &str,
    source: &'a str,
    line_offset: NonZeroUsize,
    span: &miette::SourceSpan,
    context_lines_before: usize,
    context_lines_after: usize,
) -> Result<Box<dyn miette::SpanContents<'a> + 'a>, miette::MietteError> {
    let contents = miette::SourceCode::read_span(
        source.as_bytes(),
        span,
        context_lines_before,
        context_lines_after,
    )?;
    let line = (line_offset.get() - 1)
        .checked_add(contents.line())
        .ok_or(miette::MietteError::OutOfBounds)?;
    // Handlers add one-based line numbers and walk the entire returned context.
    // miette's line_count counts separators, not a final unterminated line.
    let trailing_line = usize::from(!matches!(contents.data().last(), Some(b'\n' | b'\r')));
    let extent = contents
        .line_count()
        .checked_add(trailing_line)
        .ok_or(miette::MietteError::OutOfBounds)?
        .max(1);
    line.checked_add(extent)
        .ok_or(miette::MietteError::OutOfBounds)?;
    Ok(Box::new(miette::MietteSpanContents::new_named(
        name.to_owned(),
        contents.data(),
        *contents.span(),
        line,
        contents.column(),
        contents.line_count(),
    )))
}

/// A range in projected display text, not in the original source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplaySpan(Span);

impl DisplaySpan {
    /// The producer guarantees `start <= end` on UTF-8 boundaries of the
    /// display text, so a projected range is always a valid display span.
    pub(super) const fn from_projected(range: ProjectedDisplayRange<'_>) -> Self {
        Self(Span::new(range.start(), range.end()))
    }
    /// Inclusive display byte offset.
    #[must_use]
    pub const fn start(self) -> usize {
        self.0.start
    }
    /// Exclusive display byte offset.
    #[must_use]
    pub const fn end(self) -> usize {
        self.0.end
    }
    /// A range for slicing the associated display text.
    #[must_use]
    pub const fn to_range(self) -> std::ops::Range<usize> {
        self.0.to_range()
    }
}

impl From<DisplaySpan> for miette::SourceSpan {
    fn from(span: DisplaySpan) -> Self {
        span.0.into()
    }
}

/// A secondary label in display coordinates. It cannot be attached to a raw
/// diagnostic as an absolute `ErrorLabel` without an explicit reconstruction.
///
/// ```compile_fail
/// # use talkbank_model::{DiagnosticPresentation, ParseError};
/// # fn attach_display_label(raw: ParseError, display: &DiagnosticPresentation) {
/// raw.with_label(display.labels()[0].clone());
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticLabel {
    pub(super) span: DisplaySpan,
    pub(super) message: String,
}

impl DiagnosticLabel {
    /// Range in the presentation's display window.
    #[must_use]
    pub const fn span(&self) -> DisplaySpan {
        self.span
    }
    /// Original label wording.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl DiagnosticPresentation {
    pub(super) const fn new(
        span: Span,
        position: LineColumn,
        context: DiagnosticContext,
        labels: Vec<DiagnosticLabel>,
    ) -> Self {
        Self {
            span,
            position,
            context,
            labels,
        }
    }

    /// Checked absolute file location, including one-based byte coordinates.
    pub const fn location(&self) -> DiagnosticLocation {
        DiagnosticLocation::known_at(self.span, self.position)
    }
    /// Absolute byte span in the file, always known in an admitted presentation.
    pub const fn file_span(&self) -> Span {
        self.span
    }
    /// One-based line and byte column, always known in an admitted presentation.
    pub const fn position(&self) -> LineColumn {
        self.position
    }

    /// The projected source window and its display-local primary span.
    pub const fn context(&self) -> &DiagnosticContext {
        &self.context
    }

    /// Secondary labels in the same display-local window as `context()`.
    pub fn labels(&self) -> &[DiagnosticLabel] {
        &self.labels
    }
}

impl fmt::Debug for DiagnosticPresentation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DiagnosticPresentation")
            .field("location", &self.location())
            .field("context", &self.context)
            .field("labels", &self.labels)
            .finish()
    }
}

/// A different same-length source may contain admissible but unrelated ranges.
///
/// ```compile_fail
/// # use talkbank_model::{SourceDiagnostic, SourceName, enhance_errors_with_source};
/// # fn project_again(display: SourceDiagnostic, source: &str) {
/// enhance_errors_with_source(&[display], source, SourceName::new("again.cha"));
/// # }
/// ```
///
/// A projected diagnostic cannot be given a name after the fact: only the
/// owner of a source and its name makes a [`NamedDiagnostic`].
///
/// ```compile_fail,E0624
/// # use talkbank_model::{SourceDiagnostic, SourceName};
/// # fn rename(display: SourceDiagnostic) {
/// let _ = display.named(SourceName::new("another-file.cha"));
/// # }
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct SourceDiagnostic {
    original: ParseError,
    presentation: Result<DiagnosticPresentation, DiagnosticSourceError>,
}

impl SourceDiagnostic {
    /// Admit every absolute span before projecting any of them. Failure keeps
    /// the original diagnostic and exposes no guessed source coordinates.
    #[must_use]
    pub fn with_index(original: ParseError, index: &SourceIndex<'_>) -> Self {
        let presentation = super::enhance::project(&original, index, None);
        Self {
            original,
            presentation,
        }
    }

    /// Only a source-owned positioned batch lends its admitted coordinates.
    pub(super) fn with_positioned(finding: PositionedFinding<'_>) -> Self {
        let (original, index) = finding.evidence();
        let presentation = super::enhance::project(&original, &index, original.location.position());
        Self {
            original: original.into_owned(),
            presentation,
        }
    }

    /// Original code, severity, message, absolute spans, labels and context.
    pub const fn original(&self) -> &ParseError {
        &self.original
    }

    /// Move the original evidence out of the completed projection.
    pub fn into_original(self) -> ParseError {
        self.original
    }

    /// Checked presentation, or the explicit reason it is unavailable.
    pub const fn presentation(&self) -> Result<&DiagnosticPresentation, &DiagnosticSourceError> {
        self.presentation.as_ref()
    }

    /// Checked file location only; never falls back to stale producer coordinates.
    pub fn location(&self) -> Result<DiagnosticLocation, &DiagnosticSourceError> {
        self.presentation().map(DiagnosticPresentation::location)
    }

    /// Display context only, never the original producer's partial snippet.
    pub fn context(&self) -> Result<&DiagnosticContext, &DiagnosticSourceError> {
        self.presentation().map(|p| &p.context)
    }
}

impl fmt::Display for SourceDiagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let raw = self.original();
        write!(f, "{}[{}]: {}", raw.severity(), raw.code, raw.message)?;
        match (self.presentation(), raw.location) {
            (Ok(p), _) => write!(f, " ({})", p.location()),
            (Err(_), DiagnosticLocation::Unlocated) => write!(f, " ({})", raw.location),
            // Only the bytes: a producer's cached line and column were never
            // checked against this source, so an unadmitted one is not shown.
            (Err(reason), DiagnosticLocation::Known { span, .. }) => write!(
                f,
                " ({}; source context unavailable: {reason})",
                DiagnosticLocation::new(span)
            ),
        }
    }
}

impl std::error::Error for SourceDiagnostic {}

impl SourceDiagnostic {
    /// Attach the name of the source this diagnostic was projected from.
    /// Private to the errors module: only an owner that holds the source
    /// and its name together (a [`NamedSource`], or a display iterator made
    /// from one) names a diagnostic, so no caller can pair one file's
    /// findings with another file's name.
    pub(super) fn named(self, name: SourceName) -> NamedDiagnostic {
        NamedDiagnostic {
            diagnostic: self,
            name,
        }
    }
}

/// The name a person knows a source by, usually its path, shown in the
/// header of every snippet taken from it. One per file, shared by every
/// diagnostic in it: cloning shares the one allocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceName(std::sync::Arc<str>);

impl SourceName {
    /// A name as given, for a source that is not a file on disk.
    #[must_use]
    pub fn new(name: &str) -> Self {
        Self(name.into())
    }

    /// The name of a file, as its path is written for people. For display
    /// only, never an identity or a lookup key.
    #[must_use]
    pub fn of_path(path: &std::path::Path) -> Self {
        Self(path.display().to_string().into())
    }

    /// The name as it is shown.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A source text and the name a person knows it by, paired once, where the
/// text is read (from its path, or as a named input). Every diagnostic
/// shown from this text takes its name from here, so the snippet and the
/// file name in its header cannot come from two different files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedSource {
    name: SourceName,
    text: String,
}

impl NamedSource {
    /// Pair a text with its name.
    #[must_use]
    pub const fn new(name: SourceName, text: String) -> Self {
        Self { name, text }
    }

    /// The name shown in every snippet header.
    #[must_use]
    pub const fn name(&self) -> &SourceName {
        &self.name
    }

    /// The text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Release the text.
    #[must_use]
    pub fn into_text(self) -> String {
        self.text
    }
}

/// The text, so an [`IndexedSource`](super::IndexedSource) can index a
/// named source and keep its name beside the map.
impl AsRef<str> for NamedSource {
    fn as_ref(&self) -> &str {
        &self.text
    }
}

/// A [`SourceDiagnostic`] with the name of its file: what miette renders.
/// Made only by an owner of the source and its name (see [`NamedSource`]).
#[derive(Debug, Clone, PartialEq)]
pub struct NamedDiagnostic {
    diagnostic: SourceDiagnostic,
    name: SourceName,
}

impl NamedDiagnostic {
    /// The projected diagnostic.
    #[must_use]
    pub const fn diagnostic(&self) -> &SourceDiagnostic {
        &self.diagnostic
    }

    /// Move the diagnostic out, dropping the name.
    pub fn into_diagnostic(self) -> SourceDiagnostic {
        self.diagnostic
    }
}

impl fmt::Display for NamedDiagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.diagnostic, f)
    }
}

impl std::error::Error for NamedDiagnostic {}

impl miette::SourceCode for NamedDiagnostic {
    fn read_span<'a>(
        &'a self,
        span: &miette::SourceSpan,
        context_lines_before: usize,
        context_lines_after: usize,
    ) -> Result<Box<dyn miette::SpanContents<'a> + 'a>, miette::MietteError> {
        // `source_code` offers this only when the context exists.
        let context = self
            .diagnostic
            .context()
            .map_err(|_| miette::MietteError::OutOfBounds)?;
        read_source_span(
            self.name.as_str(),
            &context.source_text,
            context.first_line,
            span,
            context_lines_before,
            context_lines_after,
        )
    }
}

impl Diagnostic for NamedDiagnostic {
    fn code<'a>(&'a self) -> Option<Box<dyn fmt::Display + 'a>> {
        Some(Box::new(self.diagnostic.original().code.as_str()))
    }
    fn severity(&self) -> Option<miette::Severity> {
        Some(self.diagnostic.original().severity().into())
    }
    fn help<'a>(&'a self) -> Option<Box<dyn fmt::Display + 'a>> {
        self.diagnostic
            .original()
            .suggestion
            .as_ref()
            .map(|suggestion| Box::new(suggestion) as Box<dyn fmt::Display>)
    }
    fn url<'a>(&'a self) -> Option<Box<dyn fmt::Display + 'a>> {
        Some(Box::new(self.diagnostic.original().help_url()))
    }
    fn labels(&self) -> Option<Box<dyn Iterator<Item = miette::LabeledSpan> + '_>> {
        let p = match self.diagnostic.presentation() {
            Ok(p) => p,
            Err(_) => return None,
        };
        Some(Box::new(
            std::iter::once(miette::LabeledSpan::new_with_span(
                Some("here".to_owned()),
                p.context.span,
            ))
            .chain(p.labels.iter().map(|label| {
                miette::LabeledSpan::new_with_span(Some(label.message.clone()), label.span)
            })),
        ))
    }
    fn source_code(&self) -> Option<&dyn miette::SourceCode> {
        self.diagnostic
            .context()
            .ok()
            .map(|_| self as &dyn miette::SourceCode)
    }
}
