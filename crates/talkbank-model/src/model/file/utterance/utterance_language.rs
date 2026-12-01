//! Explicit utterance-level baseline language resolution state.
//!
//! CHAT reference anchors:
//! - [Languages header](https://talkbank.org/0info/manuals/CHAT.html#Languages_Header)
//! - [Language switching](https://talkbank.org/0info/manuals/CHAT.html#Language_Switching)

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift, ValidationTagged};

use crate::{LanguageCode, LanguageSource};

/// Utterance baseline language state used by downstream language metadata logic.
///
/// This avoids ambiguous `Option` semantics by separating:
/// - completed resolution with no usable baseline
/// - completed resolution from a known source
///
/// Word-level markers (`@s`, `@s:...`) are represented separately in
/// `LanguageMetadata` and can override this baseline per token.
///
/// References:
/// - <https://talkbank.org/0info/manuals/CHAT.html#Languages_Header>
/// - <https://talkbank.org/0info/manuals/CHAT.html#Language_Switching>
#[derive(
    Clone,
    Debug,
    PartialEq,
    Eq,
    Serialize,
    Deserialize,
    JsonSchema,
    SemanticEq,
    SpanShift,
    ValidationTagged,
)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum UtteranceLanguage {
    /// Metadata was computed, but no utterance baseline language could be resolved.
    #[validation_tag(error)]
    Unresolved,

    /// Baseline language resolved from the file default (`@Languages` primary).
    ResolvedDefault {
        /// The resolved language code.
        code: LanguageCode,
    },

    /// Baseline language resolved from utterance tier scope (`[- code]`).
    ResolvedTierScoped {
        /// The resolved language code.
        code: LanguageCode,
    },
}

impl UtteranceLanguage {
    /// Returns the resolved baseline language code, if any.
    ///
    /// Consumers that need provenance should pair this with [`Self::source`].
    #[must_use]
    pub const fn code(&self) -> Option<&LanguageCode> {
        match self {
            Self::ResolvedDefault { code } | Self::ResolvedTierScoped { code } => Some(code),
            Self::Unresolved => None,
        }
    }

    /// Returns provenance for the resolved baseline language.
    ///
    /// Unresolved outcomes retain `LanguageSource::Unresolved`.
    #[must_use]
    pub const fn source(&self) -> LanguageSource {
        match self {
            Self::ResolvedDefault { .. } => LanguageSource::Default,
            Self::ResolvedTierScoped { .. } => LanguageSource::TierScoped,
            Self::Unresolved => LanguageSource::Unresolved,
        }
    }
}
