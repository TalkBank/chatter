//! Typed specification claims, available to consumers of the model.

use std::collections::BTreeSet;
use std::fmt;
use std::num::NonZeroUsize;
use talkbank_model::ErrorCode;

/// Where a diagnostic is claimed, or was reported, to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Place {
    /// A 1-based line of the file.
    Line(NonZeroUsize),
    /// The end of the file: where a missing header is reported.
    EndOfFile,
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Line(line) => write!(f, "line {line}"),
            Self::EndOfFile => f.write_str("end of file"),
        }
    }
}

/// One decided diagnostic: a code reported at a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decided {
    /// The code that must be reported.
    pub code: ErrorCode,
    /// Where.
    pub place: Place,
}

impl Decided {
    /// Whether the authored code makes the transcript invalid.
    #[must_use]
    pub const fn invalidates(self) -> bool {
        match talkbank_model::kind_of(self.code) {
            talkbank_model::DiagnosticKind::Invalidity => true,
            talkbank_model::DiagnosticKind::InternalFailure
            | talkbank_model::DiagnosticKind::Unmodeled
            | talkbank_model::DiagnosticKind::Deprecation
            | talkbank_model::DiagnosticKind::Style => false,
        }
    }
}

/// What a page claims for one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Claim {
    /// No diagnostic of any severity.
    Nothing,
    /// These decided diagnostics, at least one, in the page's order.
    Reports {
        /// The first decided diagnostic.
        first: Decided,
        /// Any further ones.
        rest: Vec<Decided>,
    },
}

impl Claim {
    /// Admit the actual claim cell. The first diagnostic is a distinct value;
    /// the report variant cannot be built from an empty diagnostic sequence.
    ///
    /// # Errors
    ///
    /// Returns the refused member when it lacks a registered code and place.
    pub fn parse(cell: &str) -> Result<Self, ClaimCellError> {
        if cell == "nothing" {
            return Ok(Self::Nothing);
        }
        let (first, rest) = match cell.split_once(';') {
            Some((first, rest)) => (first, Some(rest)),
            None => (cell, None),
        };
        let first = parse_decided(first)?;
        let rest = rest
            .into_iter()
            .flat_map(|text| text.split(';'))
            .map(parse_decided)
            .collect::<Result<_, _>>()?;
        Ok(Self::Reports { first, rest })
    }

    /// Every decided diagnostic, empty for [`Claim::Nothing`].
    pub fn decided(&self) -> impl Iterator<Item = &Decided> {
        let (first, rest): (Option<&Decided>, &[Decided]) = match self {
            Self::Nothing => (None, &[]),
            Self::Reports { first, rest } => (Some(first), rest),
        };
        first.into_iter().chain(rest)
    }

    /// Whether every decided code is among what `fired` says was reported,
    /// ignoring places: for a reader that checks a claim through some other
    /// path than the example harness (which also checks the places).
    pub fn holds_for(&self, fired: impl Fn(ErrorCode) -> bool) -> bool {
        self.decided().all(|decided| fired(decided.code))
    }

    /// Whether the claim holds of everything some other path reported for
    /// the file, ignoring places: `nothing` holds only when nothing at all
    /// was reported; a list holds when every decided code was reported.
    pub fn holds_of_reported(&self, reported: impl IntoIterator<Item = ErrorCode>) -> bool {
        let reported: BTreeSet<ErrorCode> = reported.into_iter().collect();
        match self {
            Self::Nothing => reported.is_empty(),
            Self::Reports { .. } => self.holds_for(|code| reported.contains(&code)),
        }
    }

    /// Whether the claim makes its file invalid: some decided code is an
    /// invalidity. A claim of only warnings or style findings leaves the
    /// file valid.
    #[must_use]
    pub fn invalidates(&self) -> bool {
        self.decided().any(|decided| decided.invalidates())
    }
}

/// A cell member that could not name a registered diagnostic and its place.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("invalid decided diagnostic {part:?}")]
pub struct ClaimCellError {
    part: String,
}

impl ClaimCellError {
    /// Preserve the exact refused member when attaching the page location.
    #[must_use]
    pub fn into_part(self) -> String {
        self.part
    }
}

fn parse_decided(part: &str) -> Result<Decided, ClaimCellError> {
    fn parse(part: &str) -> Option<Decided> {
        let (code, place) = part.split_once(' ')?;
        let code = ErrorCode::parse_exact(code)?;
        let place = match place {
            "end of file" => Place::EndOfFile,
            _ => Place::Line(place.strip_prefix("line ")?.parse().ok()?),
        };
        Some(Decided { code, place })
    }
    let part = part.trim();
    parse(part).ok_or_else(|| ClaimCellError {
        part: part.to_owned(),
    })
}
