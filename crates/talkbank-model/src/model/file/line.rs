//! Line representation for CHAT transcripts.
//!
//! `Line` is the file-order unit used by [`super::ChatFile`]. Each parsed line
//! is a header (`@...`), an utterance (`*SPEAKER: ...` with attached
//! dependent tiers), or, in a parse only, a line no parser could admit, kept
//! as written ([`UnreadableLine`]).
//!
//! # Why `Line` exists
//!
//! CHAT files interleave headers and utterances:
//!
//! ```text
//! @UTF8
//! @Begin
//! @Languages: eng
//! *CHI: hello .
//! @Comment: This is between utterances
//! *MOT: hi there .
//! @Comment: Another comment
//! *CHI: bye .
//! @End
//! ```
//!
//! Keeping headers and utterances in separate collections loses this ordering
//! and breaks roundtrip fidelity for mid-file headers (`@Comment`, gems, etc.).
//! `Line` preserves exact source order.

use super::{UnreadableLine, Utterance};
use crate::{Header, WriteChat};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift};

/// One line-level unit in a CHAT transcript.
///
/// A value is one of:
/// - `Header`: metadata beginning with `@`
/// - `Utterance`: speaker turn (`*...`) with its dependent tiers
/// - `Unreadable`: a line no parser could admit, with its bytes; only
///   a parse holds one, since admission refuses a file holding one, so a
///   [`crate::validation::ValidChatFile`] never does
///
/// The enum is intentionally minimal: it captures file ordering and delegates
/// line-type-specific behavior to `Header`/`Utterance`.
///
/// # CHAT Format Examples
///
/// A typical CHAT file interleaves headers and utterances:
///
/// ```text
/// @UTF8
/// @Begin
/// @Languages: eng
/// @Participants: CHI Child, MOT Mother
/// @ID: eng|corpus|CHI|2;06.00|male|||Child|||
/// *CHI: I want cookie .
/// %mor: pro:sub|I v|want n|cookie .
/// @Comment: Child reaching for cookie jar
/// *MOT: you can have one .
/// %mor: pro:per|you mod|can v|have det:num|one .
/// @End
/// ```
///
/// Each line is parsed as a `Line::Header` or `Line::Utterance`:
///
/// ```
/// use talkbank_model::Location;
/// use talkbank_model::model::{Line, Header, Utterance, MainTier, CommentContent};
///
/// let lines = vec![
///     Line::header(Location::Unlocated, Header::Utf8),
///     Line::header(Location::Unlocated, Header::Begin),
///     // Languages header
///     // Participants header
///     // Utterance: *CHI: I want cookie .
///     // Dependent tier: %mor
///     Line::header(Location::Unlocated, Header::Comment {
///         content: CommentContent::try_from_text("Between utterances").expect("nonblank"),
///     }),
///     // Utterance: *MOT: you can have one .
///     // Dependent tier: %mor
///     Line::header(Location::Unlocated, Header::End),
/// ];
/// ```
///
/// # Ordering Guarantee
///
/// Comments and other headers can appear between utterances; preserving that
/// order is required for semantic roundtrips. Without `Line`, this structure
/// is lost:
///
/// ```text
/// *CHI: hello .
/// @Comment: First greeting
/// *MOT: hi there .
/// @Comment: Mother responds
/// *CHI: bye .
/// ```
///
/// The `Line` enum preserves that `@Comment` appears after specific utterances.
///
/// # References
///
/// - [File Format](https://talkbank.org/0info/manuals/CHAT.html#File_Format)
/// - [Main Line](https://talkbank.org/0info/manuals/CHAT.html#Utterances)
/// - [File Headers](https://talkbank.org/0info/manuals/CHAT.html#Headers)
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift)]
#[serde(tag = "line_type", rename_all = "lowercase")]
pub enum Line {
    /// Header line (starts with `@`), with its location and any recovery
    /// record the parser made on it. Its fields are private: see
    /// [`HeaderLine`].
    Header(HeaderLine),

    /// Utterance line (main tier + dependent tiers).
    ///
    /// Span is derived from `Utterance.main.span`.
    Utterance(Box<Utterance>),

    /// A line no parser could admit (a refused main tier with the dependent
    /// tiers written under it, a file-level recovery line, E321's refused
    /// last line), kept as written so no byte leaves the model.
    Unreadable(UnreadableLine),

    /// A parser's record of an error it could place on no line (one with no
    /// position, one in a file with no line) or of a tool failure during
    /// the parse: no bytes, a record in the line sequence, so it travels
    /// with the lines it stands among. Only a parse makes one; construction
    /// and JSON admission refuse a file holding one, as they refuse an
    /// unreadable line. Recovery-only, so the public schema of valid
    /// transcripts omits it.
    #[schemars(skip)]
    Record(FileRecordLine),
}

/// The line form of a parser's file-level record ([`super::FileRecovery`]).
///
/// Its field is private and it is made only by a parse's sweep or read from
/// model JSON (`{"line_type": "record", "recovered": "tool_failure"}`), so
/// the record cannot be forged clean: a `FileRecordLine` always records a
/// recovery.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileRecordLine {
    recovered: super::FileRecovery,
}

impl FileRecordLine {
    /// The record a parse's sweep made.
    pub(crate) const fn new(recovered: super::FileRecovery) -> Self {
        Self { recovered }
    }

    /// What the parser recorded.
    #[must_use]
    pub const fn recovery(self) -> super::FileRecovery {
        self.recovered
    }
}

/// Two records differ only in what they record.
impl crate::model::SemanticDiff for FileRecordLine {
    fn semantic_diff_into(
        &self,
        other: &Self,
        path: &mut crate::model::SemanticPath,
        report: &mut crate::model::SemanticDiffReport,
        _ctx: &mut crate::model::SemanticDiffContext,
    ) {
        if self != other {
            report.push(
                path,
                crate::model::SemanticDiffKind::ValueMismatch,
                format!("recovered: {:?}", self.recovered),
                format!("recovered: {:?}", other.recovered),
                crate::Location::unlocated(),
            );
        }
    }
}

/// Records compare by what they record: the record is the line's meaning.
impl crate::model::SemanticEq for FileRecordLine {
    fn semantic_eq(&self, other: &Self) -> bool {
        self == other
    }
}

/// A record has no source position, so moving spans leaves it as it is.
impl crate::SpanShift for FileRecordLine {
    fn try_map_spans<E>(
        self,
        _map: &mut impl FnMut(crate::Span) -> Result<crate::Span, E>,
    ) -> Result<Self, E> {
        Ok(self)
    }
}

impl Line {
    /// Build a header line with no recovery record.
    ///
    /// Parsers pass the header's span; fixtures and transformed values whose
    /// source offsets are not retained pass `Location::Unlocated`.
    pub fn header(location: impl Into<crate::Location>, header: Header) -> Self {
        Self::Header(HeaderLine::parsed(location, header))
    }

    /// Wrap an utterance payload as a line variant.
    ///
    /// The utterance itself carries its own span via `main.span`.
    #[must_use]
    pub fn utterance(utterance: Utterance) -> Self {
        Self::Utterance(Box::new(utterance))
    }

    /// Returns `true` when this value is `Line::Header`.
    #[must_use]
    pub const fn is_header(&self) -> bool {
        matches!(self, Self::Header(_))
    }

    /// Returns `true` when this value is `Line::Utterance`.
    #[must_use]
    pub const fn is_utterance(&self) -> bool {
        matches!(self, Self::Utterance(_))
    }

    /// Returns `true` when this value is `Line::Unreadable`: a line no
    /// parser could admit.
    #[must_use]
    pub const fn is_unreadable(&self) -> bool {
        matches!(self, Self::Unreadable(_))
    }

    /// Borrow header payload if this line is a header.
    #[must_use]
    pub fn as_header(&self) -> Option<&Header> {
        match self {
            Self::Header(line) => Some(line.header()),
            Self::Utterance(_) | Self::Unreadable(_) | Self::Record(_) => None,
        }
    }

    /// Borrow the header payload and its location if this line is a header.
    #[must_use]
    pub fn as_located_header(&self) -> Option<(&Header, crate::Location)> {
        match self {
            Self::Header(line) => Some((line.header(), line.location())),
            Self::Utterance(_) | Self::Unreadable(_) | Self::Record(_) => None,
        }
    }

    /// Borrow utterance payload if this line is an utterance.
    #[must_use]
    pub fn as_utterance(&self) -> Option<&Utterance> {
        match self {
            Self::Utterance(u) => Some(u),
            Self::Header(_) | Self::Unreadable(_) | Self::Record(_) => None,
        }
    }

    /// [`Self::as_utterance`], mutably.
    pub fn as_utterance_mut(&mut self) -> Option<&mut Utterance> {
        match self {
            Self::Utterance(u) => Some(u),
            Self::Header(_) | Self::Unreadable(_) | Self::Record(_) => None,
        }
    }

    /// Return this line's source span.
    #[must_use]
    pub fn location(&self) -> crate::Location {
        match self {
            Self::Header(line) => line.location(),
            Self::Utterance(u) => u.main.location,
            Self::Unreadable(line) => line.location(),
            Self::Record(_) => crate::Location::Unlocated,
        }
    }

    /// Write this item as part of a document, including a header's terminator.
    ///
    /// # Errors
    /// Returns only the sink's write error.
    pub fn write_file_line<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        self.write_chat(w)?;
        if matches!(self, Self::Header(_)) {
            w.write_char('\n')?;
        }
        Ok(())
    }
}

impl WriteChat for Line {
    /// Serialize one line as CHAT text.
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        match self {
            Self::Header(line) => line.header().write_chat(w),
            Self::Utterance(u) => u.write_chat(w),
            Self::Unreadable(line) => line.write_chat(w),
            // A record has no bytes: CHAT text cannot carry it. So writing a
            // recovered parse's lines and reading the text back can produce
            // a clean file: a tier the parser dropped (its loss recorded
            // only here) is simply absent from the text. Writing is a
            // residual route around the record, as copying its lines out
            // and dropping this one is.
            Self::Record(_) => Ok(()),
        }
    }
}

/// One header line: the header value, where it was read, and the parser's
/// record of any recovery inside the line.
///
/// The fields are private, so the record cannot be cleared or dropped by
/// taking a recorded line apart and building it again. A line is made by
/// [`HeaderLine::parsed`] (no record) or by reading model JSON (with the
/// record its writer wrote, `"recovered": true`), and gains a record in
/// memory only through [`HeaderLine::recorded`] or the model's sweep of
/// reported errors, both of which take the [`crate::RecoveryFinding`] of a
/// reported error. A rewrite of the header value goes through
/// [`HeaderLine::rewritten`] or [`HeaderLine::header_mut`], both of which
/// keep the location and the record.
///
/// What this does not stop: a caller holding a copy of the header value can
/// build a new line from it with [`HeaderLine::parsed`]. That is new content,
/// not a rebuild of the recorded line, in the same way a newly constructed
/// utterance is; the model cannot tell a copy from an authored value.
///
/// The record is serialized as `"recovered": true`; JSON admission refuses a
/// document holding one, as it refuses an utterance's `recovered` record.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift)]
pub struct HeaderLine {
    /// Parsed header payload.
    header: Box<Header>,

    /// Source span for diagnostics (not serialized).
    #[serde(skip, default = "crate::Location::unlocated")]
    #[schemars(skip)]
    location: crate::Location,

    /// The parser's record that it recovered from damage inside this header
    /// line although the header itself was read (a colon after `@Begin`,
    /// `@Page` holding text). Absent when no parser recorded one.
    /// Absent on the wire when none was recorded; `null` and `false` are
    /// refused, since neither is a state of the model.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present_recovery"
    )]
    // Recovery-only: a valid transcript never records one, so the public
    // schema, which describes valid transcripts, omits it.
    #[schemars(skip)]
    #[semantic_eq(skip)]
    #[span_shift(skip)]
    recovered: Option<HeaderRecovery>,
}

/// Read a present `recovered` field: the record itself, never `null`.
fn present_recovery<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<HeaderRecovery>, D::Error> {
    HeaderRecovery::deserialize(deserializer).map(Some)
}

impl HeaderLine {
    /// A header line as read or built, with no recovery record.
    pub fn parsed(location: impl Into<crate::Location>, header: Header) -> Self {
        Self {
            header: Box::new(header),
            location: location.into(),
            recovered: None,
        }
    }

    /// This line with the record of the recovery `found` reported. A line
    /// that records one already keeps it; a line holds at most one record.
    #[must_use]
    pub fn recorded(mut self, found: crate::RecoveryFinding) -> Self {
        self.record(found);
        self
    }

    /// Record the recovery `found` reported on this line in place, for a
    /// caller that holds the line inside a file. Idempotent.
    pub(crate) fn record(&mut self, found: crate::RecoveryFinding) {
        if self.recovered.is_none() {
            self.recovered = Some(HeaderRecovery::recorded(found));
        }
    }

    /// This line holding `header` instead, keeping its location and its
    /// recovery record: a rewrite of a recovered header stays recovered.
    #[must_use]
    pub fn rewritten(mut self, header: Header) -> Self {
        *self.header = header;
        self
    }

    /// The header value.
    #[must_use]
    pub fn header(&self) -> &Header {
        &self.header
    }

    /// The header value, for an edit in place. The location and the
    /// recovery record are kept.
    pub fn header_mut(&mut self) -> &mut Header {
        &mut self.header
    }

    /// Where the line was read, or `Location::Unlocated`.
    #[must_use]
    pub const fn location(&self) -> crate::Location {
        self.location
    }

    /// The parser's recovery record on this line, if it made one.
    #[must_use]
    pub const fn recovery(&self) -> Option<HeaderRecovery> {
        self.recovered
    }
}

impl AsRef<Header> for HeaderLine {
    fn as_ref(&self) -> &Header {
        &self.header
    }
}

/// A parser's record that it recovered from damage inside a header line
/// it otherwise read: made only from the [`crate::RecoveryFinding`] of a
/// reported error, or read back from model JSON, where it is written as
/// `"recovered": true`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeaderRecovery(());

impl HeaderRecovery {
    /// The record of the recovery `found` reported.
    #[must_use]
    pub const fn recorded(found: crate::RecoveryFinding) -> Self {
        let _: crate::RecoveryFinding = found;
        Self(())
    }
}

impl Serialize for HeaderRecovery {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bool(true)
    }
}

impl<'de> Deserialize<'de> for HeaderRecovery {
    /// Only `true` reads: the field is absent when nothing was recovered,
    /// so `false` is no state of the model and is refused, not read as
    /// absent.
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match bool::deserialize(deserializer)? {
            true => Ok(Self(())),
            false => Err(serde::de::Error::custom(
                "`recovered` on a header is written only as `true`; omit it when nothing was recovered",
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Line;

    /// Guards: a header line's record reads only as `"recovered": true` and is written back
    ///   that way; `false` and `null` are refused rather than read as "no record", so a
    ///   rewritten key cannot import a recovered header as clean.
    /// Kind: wire
    /// Not a type: the bytes are external JSON; `HeaderRecovery` has one value, and only
    ///   reading the bytes shows that the other spellings are refused.
    /// State: none.
    /// Concurrency: none.
    #[test]
    fn a_header_record_reads_only_as_true() -> Result<(), serde_json::Error> {
        let line = r#"{"line_type":"header","header":{"type":"begin"},"recovered":true}"#;
        let read: Line = serde_json::from_str(line)?;
        let Line::Header(header) = &read else {
            return Err(serde::de::Error::custom("the line reads as a header line"));
        };
        assert!(header.recovery().is_some());
        assert!(serde_json::to_string(&read)?.contains(r#""recovered":true"#));
        for refused in ["false", "null"] {
            let text = line.replace("true", refused);
            assert!(serde_json::from_str::<Line>(&text).is_err(), "{refused}");
        }
        Ok(())
    }
}
