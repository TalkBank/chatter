//! Preamble placement over the complete, interleaved model line order.

use crate::model::header::HeaderPlace;
use crate::model::{FixedKind, HeaderKind};
use crate::{
    ChatFile, DiagnosticLocation, ErrorCode, ErrorContext, Header, Line, Location, ParseError, Span,
};

/// Located headers with the position at which the first utterance closed the
/// preamble. Constructed from the same line sequence used for validation.
///
/// The validator's preamble ends at the first utterance alone; that is not
/// where an inserted header goes, which is before the first line that ends
/// the opening headers, a gem or `@New Episode` included
/// ([`HeaderPlace::ends_opening_headers`]). Where a header kind stands is
/// [`HeaderKind::place`], which both read.
pub(crate) struct ObservedHeaders<'source> {
    locations: Vec<(&'source Header, Location)>,
    preamble_end: usize,
}

impl<'source> ObservedHeaders<'source> {
    pub(crate) fn from_file(
        file: &'source ChatFile,
        mut record: impl FnMut(&'source Header, Location),
    ) -> Self {
        let mut lines = file.lines().iter();
        let mut locations = Vec::new();
        for line in lines.by_ref() {
            match line {
                Line::Header(header) => {
                    let (header, location) = (header.header(), header.location());
                    record(header, location);
                    locations.push((header, location));
                }
                Line::Utterance(_) => break,
                // A refused line says nothing about where the preamble
                // ends: it may have been a header or a tier. Passing over
                // it keeps the headers after it from a spurious placement
                // finding on a file already refused at parse time.
                Line::Unreadable(_) => {}
                // A record has no position in the preamble.
                Line::Record(_) => {}
            }
        }
        let preamble_end = locations.len();
        locations.extend(
            lines
                .filter_map(Line::as_located_header)
                .inspect(|&(header, location)| record(header, location)),
        );
        Self {
            locations,
            preamble_end,
        }
    }

    pub(crate) fn into_locations(self) -> Vec<(&'source Header, Location)> {
        self.locations
    }

    pub(super) fn regions(
        &self,
    ) -> impl Iterator<Item = (HeaderRegion, &'source Header, Location)> + '_ {
        let (preamble, body) = self.locations.split_at(self.preamble_end);
        preamble
            .iter()
            .map(|&(header, location)| (HeaderRegion::Preamble, header, location))
            .chain(
                body.iter()
                    .map(|&(header, location)| (HeaderRegion::Body, header, location)),
            )
    }
}

pub(super) enum HeaderRegion {
    Preamble,
    Body,
}

/// The required visible prefix progresses until it is complete or the first
/// wrong header is observed. The cardinality pass supplies absence findings.
pub(super) enum OpeningPrefix {
    Begin,
    Languages,
    Participants,
    Complete,
    Interrupted {
        expected: FixedKind,
        actual: HeaderKind,
        location: Location,
    },
}

impl OpeningPrefix {
    pub(super) fn observe(self, kind: HeaderKind, location: Location) -> Self {
        let (expected, next) = match self {
            Self::Begin => (FixedKind::Begin, Self::Languages),
            Self::Languages => (FixedKind::Languages, Self::Participants),
            Self::Participants => (FixedKind::Participants, Self::Complete),
            terminal @ (Self::Complete | Self::Interrupted { .. }) => return terminal,
        };
        match kind.place() {
            HeaderPlace::Hidden => return self,
            HeaderPlace::Opening
            | HeaderPlace::Boundary
            | HeaderPlace::Marker
            | HeaderPlace::Gem
            | HeaderPlace::OnceThroughout
            | HeaderPlace::Repeatable
            | HeaderPlace::Unlabelled => {}
        }
        if kind == HeaderKind::Fixed(expected) {
            next
        } else {
            Self::Interrupted {
                expected,
                actual: kind,
                location,
            }
        }
    }

    pub(super) fn into_finding(self) -> Option<ParseError> {
        let Self::Interrupted {
            expected,
            actual,
            location,
        } = self
        else {
            return None;
        };
        let expected = expected.label();
        let actual = actual.label();
        Some(order_finding(
            actual,
            location,
            format!("@{expected} must be the next visible header before @{actual}"),
            "Place @Begin, @Languages and @Participants first in that order",
        ))
    }
}

/// Where the headers seen so far lie relative to `@UTF8` and `@Begin`.
///
/// `@UTF8` is the first line of a file, and the hidden headers (`@UTF8`,
/// `@PID`, `@Font`, `@Window`, `@Color words`) belong before `@Begin`: the
/// CHAT manual places them there, and editors read them before the
/// transcript proper. A missing `@UTF8` is E503, reported by the
/// cardinality pass, so only a `@UTF8` written after another header is
/// reported here.
#[derive(Clone, Copy)]
pub(super) enum BeginBoundary {
    /// No header seen yet.
    Opening,
    /// Before `@Begin`, after a first `@UTF8`.
    Before,
    /// Before `@Begin`, where another header came first and no `@UTF8`
    /// has been seen yet: the first header's label and location.
    BeforeLateUtf8 { first: HeaderKind, at: Location },
    /// Past `@Begin`.
    After,
}

impl BeginBoundary {
    /// Move past `@UTF8` and `@Begin`, and report a `@UTF8` that is not the
    /// first header or a hidden header written after `@Begin`.
    pub(super) fn observe(
        self,
        kind: HeaderKind,
        location: Location,
        findings: &mut Vec<ParseError>,
    ) -> Self {
        const UTF8: HeaderKind = HeaderKind::Fixed(FixedKind::Utf8);
        const BEGIN: HeaderKind = HeaderKind::Fixed(FixedKind::Begin);
        match (self, kind.place()) {
            (Self::Opening, _) if kind == UTF8 => Self::Before,
            // Reported at the header written first, which is where the
            // misplacement begins.
            (Self::BeforeLateUtf8 { first, at }, _) if kind == UTF8 => {
                let label = first.label();
                findings.push(order_finding(
                    label,
                    at,
                    format!("@{label} is written above @UTF8, which must be the first line"),
                    "Move @UTF8 to the first line, above every other header",
                ));
                Self::Before
            }
            (Self::Opening | Self::Before | Self::BeforeLateUtf8 { .. }, _) if kind == BEGIN => {
                Self::After
            }
            (Self::Opening, _) => Self::BeforeLateUtf8 {
                first: kind,
                at: location,
            },
            (Self::After, HeaderPlace::Hidden) => {
                let label = kind.label();
                findings.push(order_finding(
                    label,
                    location,
                    format!("@{label} is a hidden header and must come before @Begin"),
                    "Move the header above @Begin",
                ));
                self
            }
            (Self::Before | Self::BeforeLateUtf8 { .. } | Self::After, _) => self,
        }
    }
}

pub(super) fn body_finding(kind: HeaderKind, location: Location) -> Option<ParseError> {
    match kind.place() {
        HeaderPlace::Opening => {}
        HeaderPlace::Hidden
        | HeaderPlace::Boundary
        | HeaderPlace::Marker
        | HeaderPlace::Gem
        | HeaderPlace::OnceThroughout
        | HeaderPlace::Repeatable
        | HeaderPlace::Unlabelled => return None,
    }
    let label = kind.label();
    Some(order_finding(
        label,
        location,
        format!("@{label} is an opening header and must come before the first utterance"),
        "Move the header into the opening headers",
    ))
}

fn order_finding(
    label: &str,
    location: Location,
    message: impl Into<String>,
    suggestion: &'static str,
) -> ParseError {
    ParseError::new(
        ErrorCode::HeaderOutOfOrder,
        DiagnosticLocation::from(location),
        ErrorContext::new(label, Span::new(0, label.len()), label),
        message,
    )
    .with_suggestion(suggestion)
}
