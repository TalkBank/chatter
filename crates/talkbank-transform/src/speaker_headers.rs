//! Admission shared by transforms that rewrite participant identities.

use talkbank_model::model::ParticipantDeclarationError;
use talkbank_model::validation::DeferredTimingChatRef;
use talkbank_model::{ChatFile, ErrorFreeLines, ParticipantEntries};

/// Why participant identity headers cannot be safely rewritten.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SpeakerRewriteError {
    /// There is no single readable participant declaration.
    #[error(transparent)]
    Declaration(#[from] ParticipantDeclarationError),
    /// A participant entry has more words than its code, a name and a role
    /// (E554), so no word can be carried as its name through a rewrite.
    #[error(
        "participant {speaker} has extra words (E554); correct the entry before rewriting speakers"
    )]
    ExtraWords {
        /// The entry's speaker code.
        speaker: talkbank_model::SpeakerCode,
    },
}

/// A borrowed admitted input with one declaration whose entries all read
/// by position. Admitted (valid, or valid save for deferred timing, which no
/// header rule depends on), it holds no unreadable `@ID` header, and
/// admission refuses an entry with extra words, so no rewrite can meet one.
/// This is not CHAT validity or proof that every speaker reference is supported.
pub(crate) struct SpeakerRewriteInput<'a> {
    source: DeferredTimingChatRef<'a>,
    participants: &'a ParticipantEntries,
}

impl<'a> SpeakerRewriteInput<'a> {
    pub(crate) fn admit(source: DeferredTimingChatRef<'a>) -> Result<Self, SpeakerRewriteError> {
        let participants = source.document().participant_declaration()?;
        if let Some(entry) = participants.iter().find(|entry| {
            matches!(
                entry.details,
                talkbank_model::ParticipantDetails::ExtraWords { .. }
            )
        }) {
            return Err(SpeakerRewriteError::ExtraWords {
                speaker: entry.speaker_code.clone(),
            });
        }
        Ok(Self {
            source,
            participants,
        })
    }

    pub(crate) fn participants(&self) -> &'a ParticipantEntries {
        self.participants
    }

    pub(crate) fn file(&self) -> &'a ChatFile {
        self.source.document()
    }

    pub(crate) fn error_free_lines(&self) -> ErrorFreeLines<'a> {
        self.source.error_free_lines()
    }
}
