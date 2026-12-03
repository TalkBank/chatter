//! Which header a line is, as one typed graph: the single owner of every
//! header's label, and of the move from "this kind, with this content" to a
//! model [`Header`].
//!
//! The graph, top to bottom:
//!
//! ```text
//! HeaderKind ── Plain(PlainKind) ── Text(TextKind)        built from text: TextKind::header
//!     │                  ├───────── Gem(GemKind)          bare marker, or a label
//!     │                  └───────── Structured(StructuredKind)   own body grammar
//!     ├────── Qualified(QualifiedKind)                    names a participant
//!     ├────── Fixed(FixedKind)    Utf8 | Begin | End | Languages | Participants
//!     │                           | Id | NewEpisode | Blank
//!     └────── Unknown             recovery: no label of its own to write
//! ```
//!
//! A parser maps its node or token to a kind and nothing else: the label a
//! kind is written with ([`HeaderKind::label`]), the header its content builds
//! ([`TextKind::header`], [`QualifiedKind::header`]) and its empty form
//! ([`PlainKind::empty`], [`QualifiedKind::empty`]) all live here, so the two
//! parsers, the writer and the validator cannot spell or build a header
//! differently. Pairing one header's empty form with another header's
//! builder is not expressible: both come from the same kind value.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>

use super::empty::{EmptyHeader, HeaderText, WrittenSeparator};
use super::header::Header;
use crate::model::{
    ActivitiesDescription, BackgroundDescription, BirthplaceDescription, ChatDate, ColorWordList,
    FontSpec, GemLabel, LanguageCode, LocationDescription, Number, PidValue, RecordingQuality,
    RoomLayoutDescription, SituationDescription, SpeakerCode, TDescription,
    TapeLocationDescription, TimeDurationValue, TimeStartValue, TranscriberName, Transcription,
    VideoSpec, WarningText, WindowGeometry, WriteChat,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift};

/// What a header line writes between its `@` and its separator, minus the
/// participant: the identity of every header the model carries.
///
/// One variant per header family and no catch-all, so a new header must say
/// here which family it joins. Returned by [`Header::kind`]; an empty header
/// has the kind of the header it would have been.
#[talkbank_derive::chat_model(construct("Headers", "header"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HeaderKind {
    /// A header with a fixed shape: a marker or a declaration.
    Fixed(FixedKind),
    /// A content header with no participant.
    Plain(PlainKind),
    /// A content header naming a participant.
    Qualified(QualifiedKind),
    /// A header the parser could not recognize or lower. It has no label of
    /// its own to write: its recovery keeps the text as written.
    Unknown,
}

/// Where a header of one kind stands in a file: the one classification the
/// validator's placement rules and the model's header insertion both read.
///
/// One variant per placement, matched exhaustively by every reader, so a new
/// header kind must say here where it goes and no reader can place it on its
/// own terms.
///
/// ```mermaid
/// flowchart LR
///     H["Hidden: before @Begin"] --> O["Opening: before the first utterance"]
///     O --> T["the body: Boundary, Marker, Gem, OnceThroughout, Repeatable"]
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HeaderPlace {
    /// Before `@Begin`, read by editors before the transcript proper:
    /// `@UTF8`, `@PID`, `@Font`, `@Window`, `@Color words`.
    Hidden,
    /// In the opening headers only, before the first utterance: `@Begin`,
    /// `@Languages`, `@Participants`, `@ID`, the participant-qualified
    /// headers, `@Options`, `@Media`.
    Opening,
    /// A marker that ends a stretch of the file: `@End`, `@New Episode`.
    Boundary,
    /// A fixed marker placed anywhere after the opening headers that ends
    /// nothing: `@Blank`.
    Marker,
    /// A gem, which opens or closes a stretch of utterances: `@Bg`, `@Eg`,
    /// `@G`.
    Gem,
    /// Placed anywhere after `@Begin`, at most once in a file: `@Types`,
    /// `@Videos`.
    OnceThroughout,
    /// Placed anywhere after `@Begin`, any number of times: `@Comment`,
    /// `@Date`, `@Situation` and the other descriptive headers.
    Repeatable,
    /// A header the parser could not recognize: no label to write, so no
    /// place of its own.
    Unlabelled,
}

impl HeaderPlace {
    /// Whether a header placed here ends the opening headers, for the
    /// header insertion that writes at their end
    /// ([`crate::ChatFile::insert_opening_header`]): a boundary or a gem
    /// does, as an utterance does.
    ///
    /// This is not where the validator's preamble ends: that is the first
    /// utterance alone (`ObservedHeaders` in `validation::header::preamble`),
    /// so an opening header after a gem is still checked as part of the
    /// preamble, while an inserted header goes before the gem.
    pub(crate) const fn ends_opening_headers(self) -> bool {
        match self {
            Self::Boundary | Self::Gem => true,
            Self::Hidden
            | Self::Opening
            | Self::Marker
            | Self::OnceThroughout
            | Self::Repeatable
            | Self::Unlabelled => false,
        }
    }
}

impl HeaderKind {
    /// Where a header of this kind stands in a file.
    pub(crate) const fn place(self) -> HeaderPlace {
        use FixedKind as F;
        use HeaderPlace as Place;
        use PlainKind as P;
        use StructuredKind as S;
        use TextKind as T;

        match self {
            Self::Fixed(F::Utf8)
            | Self::Plain(P::Text(T::Pid | T::Font | T::Window | T::ColorWords)) => Place::Hidden,
            Self::Fixed(F::Begin | F::Languages | F::Participants | F::Id)
            | Self::Qualified(_)
            | Self::Plain(P::Structured(S::Options | S::Media)) => Place::Opening,
            Self::Fixed(F::End | F::NewEpisode) => Place::Boundary,
            Self::Fixed(F::Blank) => Place::Marker,
            Self::Plain(P::Gem(_)) => Place::Gem,
            Self::Plain(P::Text(T::Videos) | P::Structured(S::Types)) => Place::OnceThroughout,
            Self::Plain(
                P::Text(
                    T::Date
                    | T::Situation
                    | T::Activities
                    | T::Bck
                    | T::T
                    | T::Location
                    | T::Number
                    | T::RecordingQuality
                    | T::RoomLayout
                    | T::TapeLocation
                    | T::TimeDuration
                    | T::TimeStart
                    | T::Transcriber
                    | T::Transcription
                    | T::Warning,
                )
                | P::Structured(S::Comment | S::Page),
            ) => Place::Repeatable,
            Self::Unknown => Place::Unlabelled,
        }
    }

    /// The canonical label without the leading `@` (`"Unknown"` for a
    /// header the parser could not recognize, which names it in
    /// diagnostics and metadata views but is never written as a prefix).
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Fixed(kind) => kind.label(),
            Self::Plain(kind) => kind.label(),
            Self::Qualified(kind) => kind.label(),
            Self::Unknown => "Unknown",
        }
    }
}

/// A header whose shape is fixed by CHAT: the markers, which write their
/// prefix alone, and the three declarations, whose malformed forms keep
/// their own admission states.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FixedKind {
    /// `@UTF8`.
    Utf8,
    /// `@Begin`.
    Begin,
    /// `@End`.
    End,
    /// `@Languages`, admitted or not.
    Languages,
    /// `@Participants`, admitted or not.
    Participants,
    /// `@ID`, admitted or not.
    Id,
    /// `@New Episode`.
    NewEpisode,
    /// `@Blank`.
    Blank,
}

impl FixedKind {
    /// The canonical label without the leading `@`.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF8",
            Self::Begin => "Begin",
            Self::End => "End",
            Self::Languages => "Languages",
            Self::Participants => "Participants",
            Self::Id => "ID",
            Self::NewEpisode => "New Episode",
            Self::Blank => "Blank",
        }
    }
}

/// A content header that names no participant.
///
/// Serialized as the bare snake-case name of the inner kind (`"situation"`,
/// `"begin_gem"`, `"options"`): the three families never share a name, so
/// the name alone says which family it is.
//
// That disjointness is what the untagged reading relies on:
// `plain_kind_families_have_disjoint_wire_names` enumerates every family's
// names from their derived schemas (complete by construction) and refuses
// any overlap.
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    Hash,
    Serialize,
    Deserialize,
    JsonSchema,
    SemanticEq,
    SpanShift,
)]
#[serde(untagged)]
pub enum PlainKind {
    /// A header whose whole content is one text or scalar value.
    Text(TextKind),
    /// `@Bg`, `@Eg` or `@G`, which also have a legal bare form.
    Gem(GemKind),
    /// A header whose content has its own grammar.
    Structured(StructuredKind),
}

impl PlainKind {
    /// The canonical label without the leading `@`.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Text(kind) => kind.label(),
            Self::Gem(kind) => kind.label(),
            Self::Structured(kind) => kind.label(),
        }
    }

    /// This header written with nothing after its separator: the one empty
    /// state, which only a written separator can make.
    #[must_use]
    pub const fn empty(self, separator: WrittenSeparator) -> Header {
        Header::EmptyContent(EmptyHeader::Plain {
            kind: self,
            separator,
        })
    }
}

/// A header whose content is one text or scalar value, built by
/// [`TextKind::header`] and nothing else.
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    Hash,
    Serialize,
    Deserialize,
    JsonSchema,
    SemanticEq,
    SpanShift,
)]
#[serde(rename_all = "snake_case")]
pub enum TextKind {
    /// `@Date`.
    Date,
    /// `@PID`.
    Pid,
    /// `@Situation`.
    Situation,
    /// `@Tape Location`.
    TapeLocation,
    /// `@Time Duration`.
    TimeDuration,
    /// `@Time Start`.
    TimeStart,
    /// `@Location`.
    Location,
    /// `@Room Layout`.
    RoomLayout,
    /// `@Transcriber`.
    Transcriber,
    /// `@Warning`.
    Warning,
    /// `@Activities`.
    Activities,
    /// `@Bck`.
    Bck,
    /// `@Videos`.
    Videos,
    /// `@T`.
    T,
    /// `@Font`.
    Font,
    /// `@Window`.
    Window,
    /// `@Color words`.
    ColorWords,
    /// `@Number`.
    Number,
    /// `@Recording Quality`.
    RecordingQuality,
    /// `@Transcription`.
    Transcription,
}

impl TextKind {
    /// The canonical label without the leading `@`.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Date => "Date",
            Self::Pid => "PID",
            Self::Situation => "Situation",
            Self::TapeLocation => "Tape Location",
            Self::TimeDuration => "Time Duration",
            Self::TimeStart => "Time Start",
            Self::Location => "Location",
            Self::RoomLayout => "Room Layout",
            Self::Transcriber => "Transcriber",
            Self::Warning => "Warning",
            Self::Activities => "Activities",
            Self::Bck => "Bck",
            Self::Videos => "Videos",
            Self::T => "T",
            Self::Font => "Font",
            Self::Window => "Window",
            Self::ColorWords => "Color words",
            Self::Number => "Number",
            Self::RecordingQuality => "Recording Quality",
            Self::Transcription => "Transcription",
        }
    }

    /// The header this kind makes from its content: the one constructor both
    /// parsers call, so neither builds a payload of its own.
    #[must_use]
    pub fn header(self, text: HeaderText<'_>) -> Header {
        match self {
            Self::Date => Header::Date {
                date: ChatDate::from_content(text),
            },
            Self::Pid => Header::Pid {
                pid: PidValue::from_content(text),
            },
            Self::Situation => Header::Situation {
                text: SituationDescription::from_content(text),
            },
            Self::TapeLocation => Header::TapeLocation {
                location: TapeLocationDescription::from_content(text),
            },
            Self::TimeDuration => Header::TimeDuration {
                duration: TimeDurationValue::from_content(text),
            },
            Self::TimeStart => Header::TimeStart {
                start: TimeStartValue::from_content(text),
            },
            Self::Location => Header::Location {
                location: LocationDescription::from_content(text),
            },
            Self::RoomLayout => Header::RoomLayout {
                layout: RoomLayoutDescription::from_content(text),
            },
            Self::Transcriber => Header::Transcriber {
                transcriber: TranscriberName::from_content(text),
            },
            Self::Warning => Header::Warning {
                text: WarningText::from_content(text),
            },
            Self::Activities => Header::Activities {
                activities: ActivitiesDescription::from_content(text),
            },
            Self::Bck => Header::Bck {
                bck: BackgroundDescription::from_content(text),
            },
            Self::Videos => Header::Videos {
                videos: VideoSpec::from_content(text),
            },
            Self::T => Header::T {
                text: TDescription::from_content(text),
            },
            Self::Font => Header::Font {
                font: FontSpec::from_content(text),
            },
            Self::Window => Header::Window {
                geometry: WindowGeometry::from_content(text),
            },
            Self::ColorWords => Header::ColorWords {
                colors: ColorWordList::from_content(text),
            },
            Self::Number => Header::Number {
                number: Number::from_text(text),
            },
            Self::RecordingQuality => Header::RecordingQuality {
                quality: RecordingQuality::from_text(text),
            },
            Self::Transcription => Header::Transcription {
                transcription: Transcription::from_text(text),
            },
        }
    }
}

/// A gem header: `@Bg`, `@Eg` or `@G`.
///
/// Each has two legal forms, the bare marker with no colon ([`Self::bare`])
/// and the labelled one ([`Self::labelled`]); the colon form with nothing
/// after the colon is the empty state ([`PlainKind::empty`]).
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    Hash,
    Serialize,
    Deserialize,
    JsonSchema,
    SemanticEq,
    SpanShift,
)]
pub enum GemKind {
    /// `@Bg`.
    #[serde(rename = "begin_gem")]
    Begin,
    /// `@Eg`.
    #[serde(rename = "end_gem")]
    End,
    /// `@G`.
    #[serde(rename = "lazy_gem")]
    Lazy,
}

impl GemKind {
    /// The canonical label without the leading `@`.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Begin => "Bg",
            Self::End => "Eg",
            Self::Lazy => "G",
        }
    }

    /// The bare marker, written with no colon.
    #[must_use]
    pub const fn bare(self) -> Header {
        self.with_label(None)
    }

    /// The labelled gem, its label built from the content by
    /// [`GemLabel::from_label_content`], the one label joiner.
    #[must_use]
    pub fn labelled(self, text: HeaderText<'_>) -> Header {
        self.with_label(Some(GemLabel::from_label_content(text)))
    }

    const fn with_label(self, label: Option<GemLabel>) -> Header {
        match self {
            Self::Begin => Header::BeginGem { label },
            Self::End => Header::EndGem { label },
            Self::Lazy => Header::LazyGem { label },
        }
    }
}

/// A header whose content has its own grammar, so each keeps a dedicated
/// builder; its emptiness is still the one shared decision.
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    Hash,
    Serialize,
    Deserialize,
    JsonSchema,
    SemanticEq,
    SpanShift,
)]
#[serde(rename_all = "snake_case")]
pub enum StructuredKind {
    /// `@Comment`: text with media bullets and pictures.
    Comment,
    /// `@Options`: a comma-separated option list.
    Options,
    /// `@Media`: filename, type and optional status.
    Media,
    /// `@Types`: design, activity and group.
    Types,
    /// `@Page`: a page number.
    Page,
}

impl StructuredKind {
    /// The canonical label without the leading `@`.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Comment => "Comment",
            Self::Options => "Options",
            Self::Media => "Media",
            Self::Types => "Types",
            Self::Page => "Page",
        }
    }
}

/// A content header naming a participant: `@Birth of SPK`, `@Birthplace of
/// SPK`, `@L1 of SPK`.
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    Hash,
    Serialize,
    Deserialize,
    JsonSchema,
    SemanticEq,
    SpanShift,
)]
#[serde(rename_all = "snake_case")]
pub enum QualifiedKind {
    /// `@Birth of`.
    Birth,
    /// `@Birthplace of`.
    Birthplace,
    /// `@L1 of`.
    L1Of,
}

impl QualifiedKind {
    /// The canonical label without the leading `@` or the participant.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Birth => "Birth of",
            Self::Birthplace => "Birthplace of",
            Self::L1Of => "L1 of",
        }
    }

    /// The header's keyword with its `@` and without a participant,
    /// `@Birth of`: how a diagnostic names the header kind. Never a prefix
    /// to write, since a qualified prefix needs its participant
    /// ([`HeaderPrefix::qualified`]).
    #[must_use]
    pub fn keyword(self) -> String {
        format!("@{}", self.label())
    }

    /// The spacing a header of this kind keeps for `gap`: the one owner of
    /// E777 and its message. A label written with no whitespace before its
    /// participant (`@Birth ofCHI:`) is reported at the participant, and the
    /// header keeps [`ParticipantSpacing::Glued`], so it is never taken for
    /// one written with its space.
    fn spacing(self, gap: ParticipantGap, errors: &impl crate::ErrorSink) -> ParticipantSpacing {
        match gap {
            ParticipantGap::Written => ParticipantSpacing::Separated,
            ParticipantGap::Missing(participant) => {
                errors.report(
                    crate::ParseError::at_span(
                        crate::ErrorCode::ParticipantGluedToHeaderLabel,
                        participant,
                        format!(
                            "The participant code must be separated from '{}' by a space",
                            self.keyword()
                        ),
                    )
                    .with_suggestion(format!("Write '{} CODE:'", self.keyword())),
                );
                ParticipantSpacing::Glued
            }
        }
    }

    /// The header this kind makes for `participant`, read after `gap`, from
    /// its content. A missing gap is reported here (E777).
    pub fn header(
        self,
        participant: SpeakerCode,
        gap: ParticipantGap,
        text: HeaderText<'_>,
        errors: &impl crate::ErrorSink,
    ) -> Header {
        let spacing = self.spacing(gap, errors);
        match self {
            Self::Birth => Header::Birth {
                participant,
                spacing,
                date: ChatDate::from_content(text),
            },
            Self::Birthplace => Header::Birthplace {
                participant,
                spacing,
                place: BirthplaceDescription::from_content(text),
            },
            Self::L1Of => Header::L1Of {
                participant,
                spacing,
                language: LanguageCode::from_non_empty(text.as_non_empty()),
            },
        }
    }

    /// This header, for `participant` read after `gap`, written with nothing
    /// after its separator. A missing gap is reported here (E777).
    pub fn empty(
        self,
        participant: SpeakerCode,
        gap: ParticipantGap,
        separator: WrittenSeparator,
        errors: &impl crate::ErrorSink,
    ) -> Header {
        Header::EmptyContent(EmptyHeader::Qualified {
            kind: self,
            participant,
            spacing: self.spacing(gap, errors),
            separator,
        })
    }
}

/// What a parser read between a participant-qualified label and its
/// participant: the argument every qualified header is built from, so
/// neither parser can build one without saying.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParticipantGap {
    /// Whitespace, as CHAT requires.
    Written,
    /// None: the participant, at this span, is glued to the label.
    Missing(crate::Span),
}

/// How a participant-qualified header was written: what the model keeps of
/// its [`ParticipantGap`].
///
/// [`Self::Glued`] is a recovery state, reported (E777) where it was read:
/// error-free admission refuses a document that holds one, and the writer
/// writes it glued, as it was, never as a repaired header.
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    Hash,
    Serialize,
    Deserialize,
    JsonSchema,
    SemanticEq,
    SpanShift,
)]
#[serde(rename_all = "snake_case")]
pub enum ParticipantSpacing {
    /// The label and the participant are separated by whitespace.
    Separated,
    /// The participant is glued to the label.
    Glued,
}

impl ParticipantSpacing {
    /// The spacing a header has when the wire does not say: one written
    /// with its space, which is how every Chatter writer emits a header the
    /// wire field is omitted for.
    pub(crate) const fn wire_default() -> Self {
        Self::Separated
    }

    /// Whether the header was written with its space.
    #[must_use]
    pub const fn is_separated(&self) -> bool {
        match self {
            Self::Separated => true,
            Self::Glued => false,
        }
    }
}

/// What a header line writes before its separator: `@`, the label, and for a
/// participant-qualified header a space and the participant.
///
/// The one prefix
/// writer, shared by the header writer, the empty form and diagnostics.
///
/// Built only from a kind, so the spelling comes from the label table, and
/// only from a kind whose prefix is well formed: an unqualified one
/// ([`FixedKind`] or [`PlainKind`], through `From`), or a qualified one with
/// its participant ([`Self::qualified`]). Neither `@Birth of` without its
/// participant nor a prefix for an unrecognized header can be built.
///
/// ```compile_fail
/// # use talkbank_model::model::{HeaderKind, HeaderPrefix, QualifiedKind};
/// let malformed = HeaderPrefix::from(HeaderKind::Qualified(QualifiedKind::Birth));
/// ```
#[derive(Clone, Copy, Debug)]
pub struct HeaderPrefix<'a> {
    label: &'static str,
    participant: Option<(&'a SpeakerCode, ParticipantSpacing)>,
}

impl<'a> HeaderPrefix<'a> {
    /// The prefix of a header that names no participant.
    const fn unqualified(label: &'static str) -> Self {
        Self {
            label,
            participant: None,
        }
    }

    /// The prefix of a participant-qualified header, its participant
    /// written as it was (`spacing`).
    #[must_use]
    pub const fn qualified(
        kind: QualifiedKind,
        participant: &'a SpeakerCode,
        spacing: ParticipantSpacing,
    ) -> Self {
        Self {
            label: kind.label(),
            participant: Some((participant, spacing)),
        }
    }

    /// Writes the prefix and then the separator, `:\t`: the start of every
    /// colon-bearing header line.
    pub(crate) fn write_start<W: crate::model::ChatWriter>(
        self,
        w: &mut W,
    ) -> Result<(), W::Error> {
        self.write_chat(w)?;
        w.write_str(WrittenSeparator::CANONICAL)
    }
}

impl From<FixedKind> for HeaderPrefix<'_> {
    fn from(kind: FixedKind) -> Self {
        Self::unqualified(kind.label())
    }
}

impl From<PlainKind> for HeaderPrefix<'_> {
    fn from(kind: PlainKind) -> Self {
        Self::unqualified(kind.label())
    }
}

impl From<TextKind> for HeaderPrefix<'_> {
    fn from(kind: TextKind) -> Self {
        Self::unqualified(kind.label())
    }
}

impl From<StructuredKind> for HeaderPrefix<'_> {
    fn from(kind: StructuredKind) -> Self {
        Self::unqualified(kind.label())
    }
}

impl WriteChat for HeaderPrefix<'_> {
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_char('@')?;
        w.write_str(self.label)?;
        if let Some((participant, spacing)) = self.participant {
            match spacing {
                ParticipantSpacing::Separated => w.write_char(' ')?,
                ParticipantSpacing::Glued => {}
            }
            participant.write_chat(w)?;
        }
        Ok(())
    }
}

impl std::fmt::Display for HeaderPrefix<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.write_chat(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::HeaderContent;

    /// Blank content reaches no payload by any route: JSON refuses it for
    /// every header that carries text, as a parser makes it the empty state.
    /// Guards: Every text-bearing header family refuses blank JSON payloads.
    /// Kind: wire
    /// Not a type: Closed header-kind families and admitted content restrict each payload
    ///   constructor. Fifteen independently tagged objects can bypass parsing and must undergo
    ///   recursive content admission.
    /// State: none
    /// Concurrency: none
    #[test]
    fn json_refuses_blank_payloads() {
        for wire in [
            r#"{"type":"situation","text":" "}"#,
            r#"{"type":"situation","text":""}"#,
            r#"{"type":"date","date":"\t"}"#,
            r#"{"type":"pid","pid":"  "}"#,
            r#"{"type":"time_start","start":" "}"#,
            r#"{"type":"time_duration","duration":" "}"#,
            r#"{"type":"number","number":" "}"#,
            r#"{"type":"recording_quality","quality":""}"#,
            r#"{"type":"transcription","transcription":" "}"#,
            r#"{"type":"options","options":[" "]}"#,
            r#"{"type":"options","options":[]}"#,
            r#"{"type":"birth","participant":"CHI","date":" "}"#,
            r#"{"type":"l1_of","participant":"CHI","language":""}"#,
            r#"{"type":"l1_of","participant":"CHI","language":" "}"#,
            r#"{"type":"lazy_gem","label":" "}"#,
        ] {
            assert!(serde_json::from_str::<Header>(wire).is_err(), "{wire}");
        }
    }

    /// What a header writes after its separator is content the one
    /// decision admits again, and the kind's constructor rebuilds the same
    /// header from it: the write/reparse roundtrip both parsers rely on.
    /// Guards: Writing admitted content preserves reconstruction and JSON identity.
    /// Kind: wire
    /// Not a type: Closed header-kind families and admitted content restrict each payload
    ///   constructor. Runtime date number quality and multiline gem spelling exercise serializer
    ///   normalization choices.
    /// State: none
    /// Concurrency: none
    #[test]
    fn written_content_reclassifies_to_the_same_header() -> Result<(), Box<dyn std::error::Error>> {
        let text_cases = [
            (TextKind::Situation, "at home "),
            (TextKind::Date, "01-JAN-2024"),
            (TextKind::Date, "1-jan-24"),
            (TextKind::TimeDuration, "10:00-11:00"),
            (TextKind::TimeStart, "99:99"),
            (TextKind::Number, "more"),
            (TextKind::RecordingQuality, "9"),
            (TextKind::ColorWords, "red 255 0 0"),
        ];
        for (kind, content) in text_cases {
            let HeaderContent::Text(text) = HeaderContent::classify(content) else {
                return Err(format!("{content:?} is content").into());
            };
            let header = kind.header(text);
            let written = header.to_chat();
            let after = written
                .split_once(WrittenSeparator::CANONICAL)
                .map(|(_, after)| after)
                .ok_or("separator written")?;
            let HeaderContent::Text(again) = HeaderContent::classify(after) else {
                return Err(format!("{written:?} reparses as empty").into());
            };
            assert_eq!(kind.header(again), header, "{written:?}");
            let wire =
                serde_json::to_string(&header).map_err(|error| format!("serialize: {error:?}"))?;
            assert_eq!(
                serde_json::from_str::<Header>(&wire)
                    .map_err(|error| format!("admit: {error:?}"))?,
                header
            );
        }
        let HeaderContent::Text(text) = HeaderContent::classify("story\n\tcontinued") else {
            return Err("a label is content".into());
        };
        assert_eq!(
            GemKind::Lazy.labelled(text).to_chat(),
            "@G:\tstory continued"
        );
        Ok(())
    }

    /// The gem label joiner keeps text as written and turns each
    /// continuation into one space, adding none before the first text.
    /// Guards: Gem labels fold physical continuations into their specified spaces.
    /// Kind: policy
    /// Not a type: Closed header-kind families and admitted content restrict each payload
    ///   constructor. Six LF CRLF blank-line and leading-space inputs select the
    ///   continuation-joining policy.
    /// State: none
    /// Concurrency: none
    #[test]
    fn gem_label_joins_continuations() -> Result<(), Box<dyn std::error::Error>> {
        for (content, label) in [
            ("one", "one"),
            ("one\n\ttwo", "one two"),
            ("one\r\n\t  two", "one two"),
            ("one\n\t\n\ttwo", "one  two"),
            ("\n\tlate", "late"),
            ("  spaced\n\tnext", "  spaced next"),
        ] {
            let HeaderContent::Text(text) = HeaderContent::classify(content) else {
                return Err(format!("{content:?} is content").into());
            };
            assert_eq!(
                GemLabel::from_label_content(text).as_str(),
                label,
                "{content:?}"
            );
        }
        Ok(())
    }

    /// Every wire name of the three plain families, read from their derived
    /// schemas so a new variant is enumerated without being listed here.
    fn wire_names<T: JsonSchema>() -> Result<Vec<String>, Box<dyn std::error::Error>> {
        fn collect(value: &serde_json::Value, into: &mut Vec<String>) {
            match value {
                serde_json::Value::Object(map) => {
                    for (key, value) in map {
                        match (key.as_str(), value) {
                            ("const", serde_json::Value::String(name)) => into.push(name.clone()),
                            ("enum", serde_json::Value::Array(names)) => into.extend(
                                names
                                    .iter()
                                    .filter_map(|name| name.as_str().map(str::to_owned)),
                            ),
                            _ => collect(value, into),
                        }
                    }
                }
                serde_json::Value::Array(items) => {
                    for item in items {
                        collect(item, into);
                    }
                }
                serde_json::Value::Null
                | serde_json::Value::Bool(_)
                | serde_json::Value::Number(_)
                | serde_json::Value::String(_) => {}
            }
        }
        let schema = serde_json::to_value(schemars::schema_for!(T))
            .map_err(|error| format!("schema: {error:?}"))?;
        let mut names = Vec::new();
        collect(&schema, &mut names);
        Ok(names)
    }

    /// The untagged `PlainKind` reading is unambiguous: the families' wire
    /// names are disjoint, and every name reads back into the family that
    /// wrote it.
    /// Guards: Every emitted schema name belongs to exactly one plain family.
    /// Kind: wire
    /// Not a type: Closed header-kind families and admitted content restrict each payload
    ///   constructor. Generated schema strings and untagged serde decoding must agree across text
    ///   gem and structured families.
    /// State: none
    /// Concurrency: none
    #[test]
    fn plain_kind_families_have_disjoint_wire_names() -> Result<(), Box<dyn std::error::Error>> {
        let families = [
            ("text", wire_names::<TextKind>()?),
            ("gem", wire_names::<GemKind>()?),
            ("structured", wire_names::<StructuredKind>()?),
        ];
        let mut seen = std::collections::BTreeMap::new();
        for (family, names) in &families {
            assert!(!names.is_empty(), "{family} has no wire names");
            for name in names {
                if let Some(other) = seen.insert(name.clone(), *family) {
                    return Err(format!("{name:?} names both a {other} and a {family} kind").into());
                }
                let wire = serde_json::Value::String(name.clone());
                let kind: PlainKind = serde_json::from_value(wire.clone())
                    .map_err(|error| format!("a plain kind: {error:?}"))?;
                let read_family = match kind {
                    PlainKind::Text(_) => "text",
                    PlainKind::Gem(_) => "gem",
                    PlainKind::Structured(_) => "structured",
                };
                assert_eq!(read_family, *family, "{name:?}");
                assert_eq!(
                    serde_json::to_value(kind).map_err(|error| format!("serialize: {error:?}"))?,
                    wire
                );
            }
        }
        Ok(())
    }

    /// Every header's label comes from its kind, and the kind of a header
    /// written empty is the kind of the header with content.
    /// Guards: Header kinds determine labels qualification and bare gem rendering.
    /// Kind: wire
    /// Not a type: Closed header-kind families and admitted content restrict each payload
    ///   constructor. The UTF8 Birthplace Color words Birth and Bg spellings are public rendering
    ///   choices.
    /// State: none
    /// Concurrency: none
    #[test]
    fn header_name_is_the_kind_label() -> Result<(), Box<dyn std::error::Error>> {
        let separator = WrittenSeparator::admit(":\t").ok_or("written separator")?;
        assert_eq!(Header::Utf8.name(), "UTF8");
        assert_eq!(Header::Utf8.kind(), HeaderKind::Fixed(FixedKind::Utf8));
        assert_eq!(QualifiedKind::Birthplace.keyword(), "@Birthplace of");
        assert_eq!(
            PlainKind::Text(TextKind::ColorWords)
                .empty(separator)
                .name(),
            "Color words"
        );
        assert_eq!(
            QualifiedKind::Birth
                .empty(
                    SpeakerCode::new("CHI"),
                    ParticipantGap::Written,
                    separator,
                    &crate::ErrorCollector::new(),
                )
                .kind(),
            HeaderKind::Qualified(QualifiedKind::Birth)
        );
        assert_eq!(GemKind::Begin.bare().to_chat(), "@Bg");
        Ok(())
    }
}
