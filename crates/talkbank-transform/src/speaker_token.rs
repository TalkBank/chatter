//! Speaker codes admitted for insertion at every canonical CHAT token site.
//!
//! Parsed models retain malformed `SpeakerCode`s for diagnostics. Transforms
//! introducing a new code need this stronger, non-deserializable capability.
//!
//! A token is the model's [`MainTierSpeaker`] proof, nothing more: an
//! introduced speaker speaks, so it is spelled by the model's one speaker
//! alphabet (nonempty ASCII letters, digits, `_` and `'`, the rule
//! [`SpeakerSpelling`] owns) and fits on a main tier. No transform keeps an
//! alphabet of its own, so none can introduce a code the validator refuses.

use talkbank_model::SpeakerCode;
use talkbank_model::validation::{
    MainTierSpeaker, SpeakerSpelling, SpeakerTooLongForAMainTier, UnspellableSpeaker,
};

/// A speaker code a transform may write at any speaker site.
#[derive(Debug, Clone)]
pub(crate) struct SpeakerToken(MainTierSpeaker);

/// Why a newly introduced speaker cannot be represented as a CHAT token.
#[derive(Debug, thiserror::Error)]
pub enum SpeakerTokenError {
    /// Empty, or a character outside the model's speaker alphabet.
    #[error("speaker token {0}")]
    Unspellable(#[from] UnspellableSpeaker),
    /// Spellable, but longer than a main tier can carry.
    #[error("speaker token {0}")]
    TooLong(#[from] SpeakerTooLongForAMainTier),
}

impl SpeakerToken {
    /// Admit `code` by the model's character rule (nonempty, the
    /// speaker class), then its main-tier length rule.
    pub(crate) fn admit(code: SpeakerCode) -> Result<Self, SpeakerTokenError> {
        Ok(Self(SpeakerSpelling::admit(code)?.on_main_tier()?))
    }

    pub(crate) fn as_code(&self) -> &SpeakerCode {
        self.0.as_code()
    }
}
