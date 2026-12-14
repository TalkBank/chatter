//! Diagnostics placed in the text they describe.
//!
//! A [`ParseError`] carries a byte span; the line and column a person reads
//! are computed from the source text. [`PositionedDiagnostics`] is a list of
//! diagnostics on which that has been done, against one known text, and is
//! the only thing a diagnostics wire (JSON records, the audit) is built from,
//! so a position cannot be forgotten: there is no way to make one without
//! saying what the diagnostics were reported against.

use std::borrow::Cow;
use std::ops::Deref;

use crate::{
    DiagnosticLocation, IndexedSource, LineColumn, NamedDiagnostic, NamedSource, ParseError,
    SourceDiagnostic, SourceIndex, SourceName,
};

/// A diagnostics batch's own copy of its file and that file's name, indexed
/// on first use: the name is read from the same owner as the text.
type NamedIndex = IndexedSource<NamedSource>;

/// Diagnostics whose positions were set from the text they were reported
/// against, or explicitly cleared because that input has no lines.
///
/// Read-only once made: it dereferences to `[ParseError]` and can be
/// released with [`Self::into_vec`], but offers no way to change a position.
#[derive(Debug, Clone, PartialEq)]
pub struct PositionedDiagnostics(Vec<ParseError>);

impl PositionedDiagnostics {
    /// Give each diagnostic the one-based line and column of its span's
    /// start in `source`, the text it was reported against. A span that lies
    /// outside `source` (it points into some other text) keeps no position
    /// rather than a wrong one. One index, built only if some diagnostic has
    /// a span, serves them all.
    #[must_use]
    pub fn project(errors: Vec<ParseError>, source: &str) -> Self {
        let index = std::cell::LazyCell::new(|| SourceIndex::new(source));
        Self::position(errors, source, |offset| index.position_of(offset))
    }

    fn position(
        mut errors: Vec<ParseError>,
        source: &str,
        position_of: impl Fn(usize) -> LineColumn,
    ) -> Self {
        for error in &mut errors {
            if let Some(span) = error.location.span() {
                let position = source
                    .get(span.to_range())
                    .map(|_| position_of(span.start()));
                error.location = DiagnosticLocation::Known { span, position };
            }
        }
        Self(errors)
    }

    /// Diagnostics of an input with no lines, such as model JSON given to
    /// `convert from-json`: every position is cleared, so none can claim a
    /// line in a text that does not exist.
    #[must_use]
    pub fn without_lines(mut errors: Vec<ParseError>) -> Self {
        for error in &mut errors {
            if let DiagnosticLocation::Known { span, .. } = error.location {
                error.location = DiagnosticLocation::Known {
                    span,
                    position: None,
                };
            }
        }
        Self(errors)
    }

    /// Release the diagnostics, positions included.
    #[must_use]
    pub fn into_vec(self) -> Vec<ParseError> {
        self.0
    }
}

impl Deref for PositionedDiagnostics {
    type Target = [ParseError];

    fn deref(&self) -> &[ParseError] {
        &self.0
    }
}

/// One named source and its diagnostics, positioned using their retained
/// line map. Wire and display consumers borrow the same observation.
/// Callers cannot attach a positioned batch to another source, or give its
/// snippets another source's name.
#[derive(Debug, Clone)]
pub struct SourceDiagnostics {
    index: NamedIndex,
    errors: PositionedDiagnostics,
}

impl SourceDiagnostics {
    /// Admit the source and calculate any required positions.
    #[must_use]
    pub fn new(errors: Vec<ParseError>, source: NamedSource) -> Self {
        let index = NamedIndex::new(source);
        let lines = index.index();
        let errors = PositionedDiagnostics::position(errors, lines.source(), |offset| {
            lines.position_of(offset)
        });
        Self { index, errors }
    }

    /// Producing text, held immutable while the observations exist.
    #[must_use]
    pub fn source(&self) -> &str {
        self.index.source()
    }

    /// Absolute positioned findings, for wire output.
    #[must_use]
    pub const fn positioned(&self) -> &PositionedDiagnostics {
        &self.errors
    }

    /// Move out the positioned findings for a consumer that no longer needs
    /// the source or display geometry.
    #[must_use]
    pub fn into_positioned(self) -> PositionedDiagnostics {
        self.errors
    }

    /// Move the placed findings and their source into display projection.
    #[must_use]
    pub fn into_display(self) -> OwnedDisplayDiagnostics {
        OwnedDisplayDiagnostics {
            errors: self.errors.into_vec().into_iter(),
            index: self.index,
            placement: Placement::AlreadyPositioned,
        }
    }

    /// Display findings reuse the retained ranges and line map.
    pub fn display(&self) -> DisplayDiagnostics<'_> {
        DisplayDiagnostics {
            errors: self.errors.iter(),
            source: DisplaySource::Positioned(&self.index),
            name: self.index.owner().name().clone(),
        }
    }
}

/// Display projection from one source. Each input is either already placed by
/// the source owner or still awaits a checked primary position.
#[derive(Debug)]
pub struct DisplayDiagnostics<'a> {
    errors: std::slice::Iter<'a, ParseError>,
    source: DisplaySource<'a>,
    name: SourceName,
}

#[derive(Debug)]
enum DisplaySource<'a> {
    /// A borrowed source, indexed on the first finding.
    PositionUnknown(IndexedSource<&'a str>),
    Positioned(&'a NamedIndex),
}

impl<'a> DisplayDiagnostics<'a> {
    pub(super) fn from_unpositioned(
        errors: &'a [ParseError],
        source: &'a str,
        name: SourceName,
    ) -> Self {
        Self {
            errors: errors.iter(),
            source: DisplaySource::PositionUnknown(IndexedSource::new(source)),
            name,
        }
    }
}

/// One placed finding borrowed from the exact source owner that placed it.
pub(super) struct PositionedFinding<'a> {
    original: Cow<'a, ParseError>,
    index: SourceIndex<'a>,
}

impl<'a> PositionedFinding<'a> {
    pub(super) fn evidence(self) -> (Cow<'a, ParseError>, SourceIndex<'a>) {
        (self.original, self.index)
    }
}

impl Iterator for DisplayDiagnostics<'_> {
    type Item = NamedDiagnostic;

    fn next(&mut self) -> Option<Self::Item> {
        let original = self.errors.next()?;
        let shown = match &self.source {
            DisplaySource::PositionUnknown(source) => {
                SourceDiagnostic::with_index(original.clone(), &source.index())
            }
            DisplaySource::Positioned(source) => {
                SourceDiagnostic::with_positioned(PositionedFinding {
                    original: Cow::Borrowed(original),
                    index: source.index(),
                })
            }
        };
        Some(shown.named(self.name.clone()))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.errors.size_hint()
    }
}

impl ExactSizeIterator for DisplayDiagnostics<'_> {}

impl std::iter::FusedIterator for DisplayDiagnostics<'_> {}

/// A display reader that owns the original findings and their source.
/// Iteration moves the original diagnostic into each projection.
#[derive(Debug)]
pub struct OwnedDisplayDiagnostics {
    errors: std::vec::IntoIter<ParseError>,
    index: NamedIndex,
    placement: Placement,
}

#[derive(Debug, Clone, Copy)]
enum Placement {
    AlreadyPositioned,
    OriginalAttempt,
}

impl OwnedDisplayDiagnostics {
    /// Keep a raw attempt's original diagnostics. Display positions are
    /// checked against its source without changing the original findings.
    #[must_use]
    pub fn from_attempt(errors: Vec<ParseError>, source: NamedSource) -> Self {
        Self {
            errors: errors.into_iter(),
            index: NamedIndex::new(source),
            placement: Placement::OriginalAttempt,
        }
    }

    /// Borrow the exact input while rendering.
    #[must_use]
    pub fn source(&self) -> &str {
        self.index.source()
    }

    /// Release the same text after rendering.
    #[must_use]
    pub fn into_source(self) -> String {
        self.index.into_source().into_text()
    }
}

impl Iterator for OwnedDisplayDiagnostics {
    type Item = NamedDiagnostic;

    fn next(&mut self) -> Option<Self::Item> {
        let original = self.errors.next()?;
        let index = self.index.index();
        let shown = match self.placement {
            Placement::AlreadyPositioned => SourceDiagnostic::with_positioned(PositionedFinding {
                original: Cow::Owned(original),
                index,
            }),
            Placement::OriginalAttempt => SourceDiagnostic::with_index(original, &index),
        };
        Some(shown.named(self.index.owner().name().clone()))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.errors.size_hint()
    }
}

impl ExactSizeIterator for OwnedDisplayDiagnostics {}
impl std::iter::FusedIterator for OwnedDisplayDiagnostics {}
