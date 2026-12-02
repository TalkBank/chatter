//! Speaker codes admitted for insertion at every canonical CHAT token site.
//!
//! Parsed models retain malformed `SpeakerCode`s for diagnostics. Transforms
//! introducing a new code need this stronger, non-deserializable capability.
//!
//! A token is the model's [`MainTierSpeaker`] proof (an introduced speaker
//! speaks, so it must fit on a main tier) plus one rule of the transforms'
//! own: it must be *spellable*, nonempty ASCII letters, digits, `_`, `+`,
//! `-` or apostrophe. That is stricter than the model's character rule, so
//! no transform introduces a `.`, `|` or other punctuation a reader of the
//! written token could mistake for a delimiter.

use talkbank_model::SpeakerCode;
use talkbank_model::validation::{MainTierSpeaker, SpeakerSpelling, SpeakerTooLongForAMainTier};

/// A speaker code a transform may write at any speaker site.
#[derive(Debug, Clone)]
pub(crate) struct SpeakerToken(MainTierSpeaker);

/// Why a newly introduced speaker cannot be represented as a CHAT token.
#[derive(Debug, thiserror::Error)]
pub enum SpeakerTokenError {
    /// A delimiter, empty value or character outside the spellable set,
    /// including every character the model's own character rule reserves.
    #[error("speaker token must be nonempty ASCII letters, digits, _, +, - or apostrophe")]
    Unspellable,
    /// Spellable, but longer than a main tier can carry.
    #[error("speaker token {0}")]
    TooLong(SpeakerTooLongForAMainTier),
}

impl SpeakerToken {
    /// Admit `code` by the model's character rule (nonempty, the parsers'
    /// speaker class), then its main-tier length rule.
    pub(crate) fn admit(code: SpeakerCode) -> Result<Self, SpeakerTokenError> {
        SpeakerSpelling::admit(code)
            .map_err(|_| SpeakerTokenError::Unspellable)?
            .on_main_tier()
            .map(Self)
            .map_err(SpeakerTokenError::TooLong)
    }

    pub(crate) fn as_code(&self) -> &SpeakerCode {
        self.0.as_code()
    }
}
