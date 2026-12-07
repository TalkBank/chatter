//! The diagnostics JSON wire: what a file's validation outcome looks like to
//! another program.
//!
//! One typed model, serialized once where a record is written. A
//! [`FileRecord`] is tagged by `status`; each diagnostic about the file is a
//! [`WireDiagnostic`]: a [`WireFinding`] (its code, its [`WireSeverity`] and
//! its message) and the 1-based line and column it points at. The evidence
//! of an internal failure is a bare [`WireFinding`], because its positions
//! may refer to text the tool made rather than to the file. `chatter validate --format json` writes these records, and so
//! does `chatter convert to-json` for a file it refuses to convert, so the
//! two commands cannot describe the same failure in two shapes. The model is
//! what the diagnostic contract documents: a field cannot be added, renamed
//! or spelled differently in one place and not another, and no value on the
//! wire is a `Debug` rendering.
//!
//! The record envelope (the `type` tag beside `status`) belongs to the
//! command that writes a stream of records; this module owns only what one
//! file's outcome says.

use std::borrow::Cow;

use serde::Serialize;
use talkbank_model::validation::SpeakerTimingFinding;
use talkbank_model::{LineColumn, PositionedDiagnostics};

/// A file's outcome, tagged by `status`.
#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum FileRecord<'a> {
    /// No error: the file is valid, with any warnings it showed.
    Valid {
        /// The file.
        file: Cow<'a, str>,
        /// Whether the verdict came from the cache.
        cache_hit: bool,
        /// Its warnings, absent when there are none.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        warnings: Vec<WireDiagnostic<'a>>,
    },
    /// Errors were found.
    Invalid {
        /// The file.
        file: Cow<'a, str>,
        /// How many diagnostics of severity `Error` the file has, shown or
        /// suppressed; warnings not counted.
        error_count: usize,
        /// Every diagnostic shown, errors and warnings, each with its
        /// severity. Suppression hides lines here and never changes the
        /// status: an invalid file whose every error is suppressed has none.
        errors: Vec<WireDiagnostic<'a>>,
        /// Present when structural errors may have kept other checks from
        /// running.
        #[serde(skip_serializing_if = "Option::is_none")]
        note: Option<&'static str>,
    },
    /// A partial check (`--skip-alignment`) found no error; it gives no
    /// verdict, so the file is neither valid nor invalid.
    Unverified {
        /// The file.
        file: Cow<'a, str>,
        /// Whether the result came from the cache.
        cache_hit: bool,
        /// Its warnings, absent when there are none.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        warnings: Vec<WireDiagnostic<'a>>,
    },
    /// The file validated but did not write back byte for byte.
    RoundtripFailed {
        /// The file.
        file: Cow<'a, str>,
        /// Why.
        reason: &'a str,
        /// The difference, when it was computed (not for a cached verdict).
        diff: Option<&'a str>,
        /// The warnings it showed, absent when there are none.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        warnings: Vec<WireDiagnostic<'a>>,
    },
    /// The tool failed on this file; its validity is undetermined.
    InternalFailure {
        /// The file.
        file: Cow<'a, str>,
        /// The failure.
        error: String,
        /// The diagnostics of the failed attempt, without positions: a
        /// reparse failure's diagnostics point into the tool's own
        /// serialized text, not into the file.
        errors: Vec<WireFinding<'a>>,
    },
    /// The file could not be read.
    ReadError {
        /// The file.
        file: Cow<'a, str>,
        /// Why.
        error: &'a str,
    },
}

/// What a diagnostic says, without where: its code, severity and message.
/// Made only from a [`ParseError`](talkbank_model::ParseError), so its fields
/// always describe one real diagnostic. Severity is not stored beside the
/// code: it is derived from the code when the finding is written.
#[derive(Debug)]
pub struct WireFinding<'a> {
    /// The error code, e.g. `E316`, which also decides the severity.
    code: talkbank_model::ErrorCode,
    /// The message.
    message: &'a str,
}

impl<'a> WireFinding<'a> {
    /// The finding `error` states.
    pub fn of(error: &'a talkbank_model::ParseError) -> Self {
        Self {
            code: error.code,
            message: &error.message,
        }
    }

    /// Write the finding's three keys into a record being serialized.
    fn serialize_entries<M: serde::ser::SerializeMap>(&self, map: &mut M) -> Result<(), M::Error> {
        let Self { code, message } = self;
        map.serialize_entry("code", code.as_str())?;
        map.serialize_entry("severity", &WireSeverity::from(code.severity()))?;
        map.serialize_entry("message", message)
    }
}

/// Written by hand so severity is derived from the code as it is written.
impl Serialize for WireFinding<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(3))?;
        self.serialize_entries(&mut map)?;
        map.end()
    }
}

/// A diagnostic about the file, as the records carry it: its finding and the
/// 1-based `line` and `column` it points at, both `null` when it has no place
/// in a line (a missing header, say), then, on a speaker timing diagnostic
/// (E701, E704, the E362 document order inversion), the `speaker_timing`
/// finding it reports. Made only from [`PositionedDiagnostics`], so no record
/// can be written from diagnostics nobody placed in their text.
/// `chatter validate --audit` writes the same fields after the file name.
#[derive(Debug)]
pub struct WireDiagnostic<'a> {
    /// Code, severity and message.
    finding: WireFinding<'a>,
    /// Where the diagnostic points, when it points into a line.
    position: Option<LineColumn>,
    /// The speaker timing finding the diagnostic reports, when it is one.
    speaker_timing: Option<&'a SpeakerTimingFinding>,
}

impl<'a> WireDiagnostic<'a> {
    /// Stream positioned records in diagnostic order.
    pub fn iter(diagnostics: &'a PositionedDiagnostics) -> impl ExactSizeIterator<Item = Self> {
        diagnostics.iter().map(|error| Self {
            finding: WireFinding::of(error),
            position: error.location.position(),
            speaker_timing: error.speaker_timing(),
        })
    }

    /// The record form of every diagnostic in `diagnostics`, in order.
    pub fn all(diagnostics: &'a PositionedDiagnostics) -> Vec<Self> {
        Self::iter(diagnostics).collect()
    }

    /// The typed code reported by this record.
    pub const fn code(&self) -> talkbank_model::ErrorCode {
        self.finding.code
    }
}

/// Written by hand so the one position becomes two keys, `line` and
/// `column`, always both numbers or both `null`, and `speaker_timing` is
/// written only when the diagnostic carries a finding.
impl Serialize for WireDiagnostic<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let entries = 5 + usize::from(self.speaker_timing.is_some());
        let mut map = serializer.serialize_map(Some(entries))?;
        self.finding.serialize_entries(&mut map)?;
        map.serialize_entry("line", &self.position.map(|p| p.line))?;
        map.serialize_entry("column", &self.position.map(|p| p.column))?;
        if let Some(finding) = self.speaker_timing {
            map.serialize_entry("speaker_timing", finding)?;
        }
        map.end()
    }
}

/// A diagnostic's severity on the wire: `Error` or `Warning`, spelled as the
/// contract says, not borrowed from a `Debug` rendering. The one spelling for
/// every wire that carries a severity: these records and each
/// `chatter validate --audit` JSONL record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum WireSeverity {
    /// `Severity::Error`.
    Error,
    /// `Severity::Warning`.
    Warning,
}

impl From<talkbank_model::Severity> for WireSeverity {
    fn from(severity: talkbank_model::Severity) -> Self {
        match severity {
            talkbank_model::Severity::Error => Self::Error,
            talkbank_model::Severity::Warning => Self::Warning,
        }
    }
}
