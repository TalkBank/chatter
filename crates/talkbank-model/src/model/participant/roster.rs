//! Declaration evidence, independent of the successful participant metadata join.

use std::collections::HashSet;

use crate::model::{Header, SpeakerCode};

/// Why current headers cannot establish one participant declaration.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ParticipantDeclarationError {
    /// No declaration is present.
    #[error("@Participants declaration is absent")]
    Absent,
    /// Observed syntax was rejected.
    #[error("@Participants declaration is unparsed")]
    Rejected,
    /// More than one declaration competes for authority.
    #[error("@Participants declaration is repeated")]
    Repeated,
}

/// One parsed declaration and the context supplied with that same header.
/// Only the cardinality admission below can construct this evidence.
pub(super) struct AdmittedParticipantDeclaration<'a, Context> {
    entries: &'a crate::model::ParticipantEntries,
    context: Context,
}

impl<'a, Context> AdmittedParticipantDeclaration<'a, Context> {
    pub(super) const fn entries(&self) -> &'a crate::model::ParticipantEntries {
        self.entries
    }

    /// Consume admission while preserving its header's associated context.
    pub(super) fn into_parts(self) -> (&'a crate::model::ParticipantEntries, Context) {
        (self.entries, self.context)
    }
}

/// Ordered observation of the actual declaration occurrences. A repeated
/// declaration has no winner, including when the first one was unreadable.
pub(super) enum ParticipantDeclarations<'a, Context> {
    Absent,
    One(Result<AdmittedParticipantDeclaration<'a, Context>, ParticipantDeclarationError>),
    Repeated,
}

impl<'a, Context> ParticipantDeclarations<'a, Context> {
    pub(super) fn record(
        &mut self,
        entries: &'a crate::model::ParticipantEntries,
        context: Context,
    ) {
        self.observe(Ok(AdmittedParticipantDeclaration { entries, context }));
    }

    pub(super) fn reject(&mut self) {
        self.observe(Err(ParticipantDeclarationError::Rejected));
    }

    fn observe(
        &mut self,
        next: Result<AdmittedParticipantDeclaration<'a, Context>, ParticipantDeclarationError>,
    ) {
        *self = match self {
            Self::Absent => Self::One(next),
            Self::One(_) | Self::Repeated => Self::Repeated,
        };
    }

    pub(super) fn admit(
        self,
    ) -> Result<AdmittedParticipantDeclaration<'a, Context>, ParticipantDeclarationError> {
        match self {
            Self::Absent => Err(ParticipantDeclarationError::Absent),
            Self::One(declaration) => declaration,
            Self::Repeated => Err(ParticipantDeclarationError::Repeated),
        }
    }
}

pub(crate) fn participant_declaration<'a>(
    headers: impl IntoIterator<Item = &'a Header>,
) -> Result<&'a crate::model::ParticipantEntries, ParticipantDeclarationError> {
    let mut declarations = ParticipantDeclarations::Absent;
    for header in headers {
        match header {
            Header::Participants { entries } => declarations.record(entries, ()),
            Header::UnparsedParticipants(_) => declarations.reject(),
            Header::Utf8
            | Header::Begin
            | Header::End
            | Header::Languages { .. }
            | Header::UnparsedLanguages(_)
            | Header::UnparsedID(_)
            | Header::ID(_)
            | Header::EmptyContent(_)
            | Header::Date { .. }
            | Header::Comment { .. }
            | Header::Pid { .. }
            | Header::Media(_)
            | Header::Situation { .. }
            | Header::Types(_)
            | Header::BeginGem { .. }
            | Header::EndGem { .. }
            | Header::LazyGem { .. }
            | Header::Font { .. }
            | Header::Window { .. }
            | Header::ColorWords { .. }
            | Header::Number { .. }
            | Header::RecordingQuality { .. }
            | Header::Transcription { .. }
            | Header::NewEpisode
            | Header::TapeLocation { .. }
            | Header::TimeDuration { .. }
            | Header::TimeStart { .. }
            | Header::Location { .. }
            | Header::RoomLayout { .. }
            | Header::Birth { .. }
            | Header::Birthplace { .. }
            | Header::L1Of { .. }
            | Header::Blank
            | Header::Transcriber { .. }
            | Header::Warning { .. }
            | Header::Unknown { .. }
            | Header::Activities { .. }
            | Header::Bck { .. }
            | Header::Options { .. }
            | Header::Page { .. }
            | Header::Videos { .. }
            | Header::T { .. } => {}
        }
    }
    declarations
        .admit()
        .map(|declaration| declaration.entries())
}

/// What the observed declaration establishes about a speaker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpeakerMembership {
    /// The declaration names this speaker.
    Declared,
    /// The available declaration evidence establishes that this speaker is absent.
    Undeclared,
    /// No roster was supplied, or competing declarations prevent a conclusion.
    Indeterminate,
}

#[derive(Clone, Debug)]
enum RosterEvidence {
    Unscoped,
    Absent,
    Empty,
    Declared(HashSet<SpeakerCode>),
    Repeated,
    Rejected,
}

/// Speaker declaration evidence for validation, never inferred from ID metadata.
///
/// An isolated fragment has no roster scope. A full file distinguishes a missing
/// declaration, an empty declaration and repeated declarations. Neither missing
/// metadata nor a failed metadata join removes a declared speaker.
#[derive(Clone, Debug)]
pub struct ParticipantRoster(RosterEvidence);

impl ParticipantRoster {
    /// A caller has supplied no file-level declaration scope.
    #[must_use]
    pub const fn unscoped() -> Self {
        Self(RosterEvidence::Unscoped)
    }

    /// Explicitly supplied declaration codes, including an explicitly empty list.
    #[must_use]
    pub fn from_codes(codes: HashSet<SpeakerCode>) -> Self {
        Self(if codes.is_empty() {
            RosterEvidence::Empty
        } else {
            RosterEvidence::Declared(codes)
        })
    }

    /// Read current headers once; repeated declarations never select a winner.
    pub fn from_headers<'a>(headers: impl IntoIterator<Item = &'a Header>) -> Self {
        Self::from_declaration(participant_declaration(headers))
    }

    pub(crate) fn from_declaration(
        declaration: Result<&crate::model::ParticipantEntries, ParticipantDeclarationError>,
    ) -> Self {
        match declaration {
            Err(ParticipantDeclarationError::Absent) => Self(RosterEvidence::Absent),
            Err(ParticipantDeclarationError::Rejected) => Self(RosterEvidence::Rejected),
            Err(ParticipantDeclarationError::Repeated) => Self(RosterEvidence::Repeated),
            Ok(entries) => Self::from_codes(
                entries
                    .iter()
                    .map(|entry| entry.speaker_code.clone())
                    .collect(),
            ),
        }
    }

    /// Query declaration membership without consulting role or ID completeness.
    #[must_use]
    pub fn membership(&self, code: &SpeakerCode) -> SpeakerMembership {
        match &self.0 {
            RosterEvidence::Unscoped | RosterEvidence::Repeated | RosterEvidence::Rejected => {
                SpeakerMembership::Indeterminate
            }
            RosterEvidence::Absent | RosterEvidence::Empty => SpeakerMembership::Undeclared,
            RosterEvidence::Declared(codes) => {
                if codes.contains(code) {
                    SpeakerMembership::Declared
                } else {
                    SpeakerMembership::Undeclared
                }
            }
        }
    }

    /// A nonempty, unambiguous set for diagnostics that list expected speakers.
    /// Missing, empty, repeated and unscoped declarations cannot supply this set.
    #[must_use]
    pub const fn declared_codes(&self) -> Option<&HashSet<SpeakerCode>> {
        match &self.0 {
            RosterEvidence::Declared(codes) => Some(codes),
            RosterEvidence::Unscoped
            | RosterEvidence::Absent
            | RosterEvidence::Empty
            | RosterEvidence::Repeated
            | RosterEvidence::Rejected => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ParticipantEntries;

    /// Guards: Unscoped and repeated declarations remain indeterminate while observed absence is
    ///   undeclared.
    /// Kind: policy
    /// Not a type: Closed roster evidence distinguishes unavailable observations from observed
    ///   declaration membership. Zero one-empty and two-empty header observations select distinct
    ///   membership evidence states.
    /// State: none
    /// Concurrency: none
    #[test]
    fn unscoped_absent_empty_and_repeated_are_distinct_evidence() {
        let code = SpeakerCode::new("CHI");
        assert_eq!(
            ParticipantRoster::unscoped().membership(&code),
            SpeakerMembership::Indeterminate
        );
        assert_eq!(
            ParticipantRoster::from_headers([]).membership(&code),
            SpeakerMembership::Undeclared
        );
        let empty = Header::Participants {
            entries: ParticipantEntries::new(Vec::new()),
        };
        assert_eq!(
            ParticipantRoster::from_headers([&empty]).membership(&code),
            SpeakerMembership::Undeclared
        );
        assert_eq!(
            ParticipantRoster::from_headers([&empty, &empty]).membership(&code),
            SpeakerMembership::Indeterminate
        );
    }

    /// Guards: Explicit declaration codes establish CHI membership independently of ID data.
    /// Kind: policy
    /// Not a type: Closed roster evidence distinguishes unavailable observations from observed
    ///   declaration membership. The caller-supplied code population must prove CHI declared and
    ///   MOT undeclared.
    /// State: none
    /// Concurrency: none
    #[test]
    fn supplied_declaration_codes_establish_membership_without_metadata() {
        let code = SpeakerCode::new("CHI");
        let roster = ParticipantRoster::from_codes(std::iter::once(code.clone()).collect());
        assert_eq!(roster.membership(&code), SpeakerMembership::Declared);
        assert_eq!(
            roster.membership(&SpeakerCode::new("MOT")),
            SpeakerMembership::Undeclared
        );
    }
}
