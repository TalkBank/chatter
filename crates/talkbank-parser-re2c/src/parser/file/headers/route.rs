//! How a lexed header identity routes to the model's header kinds.
//!
//! The lexer names which rule matched a header ([`LexedHeader`]); what that
//! identity means to the model is the parser's decision, made once here.

use crate::token::LexedHeader;

/// What a lexed header identity means to the model, decided once from the
/// lexer's rule: the one map from the lexer's kinds to the model's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HeaderRoute {
    /// A header whose whole content is one text or scalar value.
    Text(talkbank_model::model::TextKind),
    /// A header whose content has its own grammar.
    Structured(talkbank_model::model::StructuredKind),
    /// A declaration with its own admission state.
    Declaration(Declaration),
    /// A header name the model does not carry.
    Unsupported,
}

/// The three declarations whose malformed forms keep their own admission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Declaration {
    /// `@ID`.
    Id,
    /// `@Languages`.
    Languages,
    /// `@Participants`.
    Participants,
}

impl HeaderRoute {
    /// The model meaning of a lexed header identity.
    pub(super) const fn of(header: LexedHeader) -> Self {
        use talkbank_model::model::{StructuredKind, TextKind};
        match header {
            LexedHeader::Id => Self::Declaration(Declaration::Id),
            LexedHeader::Languages => Self::Declaration(Declaration::Languages),
            LexedHeader::Participants => Self::Declaration(Declaration::Participants),
            LexedHeader::Types => Self::Structured(StructuredKind::Types),
            LexedHeader::Comment => Self::Structured(StructuredKind::Comment),
            LexedHeader::Media => Self::Structured(StructuredKind::Media),
            LexedHeader::Options => Self::Structured(StructuredKind::Options),
            LexedHeader::Page => Self::Structured(StructuredKind::Page),
            LexedHeader::Date => Self::Text(TextKind::Date),
            LexedHeader::RecordingQuality => Self::Text(TextKind::RecordingQuality),
            LexedHeader::Transcription => Self::Text(TextKind::Transcription),
            LexedHeader::Number => Self::Text(TextKind::Number),
            LexedHeader::Location => Self::Text(TextKind::Location),
            LexedHeader::Situation => Self::Text(TextKind::Situation),
            LexedHeader::Activities => Self::Text(TextKind::Activities),
            LexedHeader::RoomLayout => Self::Text(TextKind::RoomLayout),
            LexedHeader::TapeLocation => Self::Text(TextKind::TapeLocation),
            LexedHeader::TimeDuration => Self::Text(TextKind::TimeDuration),
            LexedHeader::TimeStart => Self::Text(TextKind::TimeStart),
            LexedHeader::Transcriber => Self::Text(TextKind::Transcriber),
            LexedHeader::Warning => Self::Text(TextKind::Warning),
            LexedHeader::Videos => Self::Text(TextKind::Videos),
            LexedHeader::T => Self::Text(TextKind::T),
            LexedHeader::Bck => Self::Text(TextKind::Bck),
            LexedHeader::Pid => Self::Text(TextKind::Pid),
            LexedHeader::Font => Self::Text(TextKind::Font),
            LexedHeader::Window => Self::Text(TextKind::Window),
            LexedHeader::ColorWords => Self::Text(TextKind::ColorWords),
            // `@Thumbnail` is recognized but has no supported model (E525).
            LexedHeader::Thumbnail => Self::Unsupported,
        }
    }
}
