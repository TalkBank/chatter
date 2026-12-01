//! Header-validation orchestration and rule entrypoints.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Languages_Header>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Participants_Header>
//! - <https://talkbank.org/0info/manuals/CHAT.html#ID_Header>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Date_Header>
//!
//! The public submodules expose focused rule families (structure, participant,
//! metadata), while `check_header` provides the single dispatch point used by
//! line/file validators.

pub mod metadata;
pub mod participant;
pub(crate) mod preamble;
pub mod structure;

mod checkers;
mod unknown;
mod validate;

pub(crate) use crate::validation::check_speaker_id;
pub(crate) use validate::{HeaderCheckSite, check_header};

#[cfg(test)]
mod tests {
    use crate::model::{Header, ParticipantEntry, ParticipantRole, SpeakerCode};
    use crate::validation::{Validate, ValidationContext};
    use crate::{ErrorCode, ErrorCollector, Span};

    /// Guards: A malformed speaker code in a standalone participant header
    ///   reports at the field location supplied by the caller.
    /// Kind: boundary
    /// Not a type: The detached header carries a typed anchor separately from
    ///   its payload. Raw model construction still admits CH:I for diagnosis,
    ///   and this public validation route must direct its finding to that anchor.
    /// State: One raw header, context and diagnostic collector, all local.
    /// Concurrency: None.
    #[test]
    fn standalone_participant_header_inherits_the_field_location() {
        let entry = ParticipantEntry::new(
            SpeakerCode::new("CH:I"),
            None,
            ParticipantRole::new("Child"),
        );
        let header = Header::Participants {
            entries: vec![entry].into(),
        };
        let field = Span::new(17, 28);
        let context = ValidationContext::default().with_field_location(field);
        let errors = ErrorCollector::new();
        header.validate(&context, &errors);
        assert!(
            errors
                .into_vec()
                .iter()
                .any(|error| error.code == ErrorCode::InvalidSpeaker
                    && error.location.span() == Some(field))
        );
    }
}
