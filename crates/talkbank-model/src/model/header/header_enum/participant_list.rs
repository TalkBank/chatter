//! The one diagnostic for a gap in an `@Participants` list.
//!
//! A participant list is entries separated by a comma and a space
//! (`CHI Target_Child, MOT Mother`). When a parser finds a place in the
//! list where a comma, the space after it, or an entry should be and is not,
//! it names that place with [`ParticipantListGap::diagnostic`], so both
//! parsers give the same code (E506) and wording for the same gap.

/// What an `@Participants` list is missing at one place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParticipantListGap {
    /// No comma between two entries.
    CommaBetweenEntries,
    /// No space after a comma.
    SpaceAfterComma,
    /// No entry before the first comma (`, MOT Mother`).
    FirstEntry,
    /// No entry after a comma, before the next one (`CHI Child,, MOT Mother`).
    EntryAfterComma,
}

impl ParticipantListGap {
    /// What the list should hold at the gap, as the message says it.
    const fn expected(self) -> &'static str {
        match self {
            Self::CommaBetweenEntries => "',' between participants",
            Self::SpaceAfterComma => "whitespace after ','",
            Self::FirstEntry => "a participant entry",
            Self::EntryAfterComma => "a participant entry after ','",
        }
    }

    /// The E506 for this gap at `span`.
    #[must_use]
    pub fn diagnostic(self, span: crate::Span) -> crate::ParseError {
        crate::ParseError::at_span(
            crate::ErrorCode::EmptyParticipantsHeader,
            span,
            format!("Expected {} in @Participants", self.expected()),
        )
        .with_suggestion(
            "Write each participant as a code and a role (CHI Target_Child), with a comma \
             and a space between entries",
        )
    }
}
