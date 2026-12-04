//! Explicit utterance-level baseline language resolution state.
//!
//! CHAT reference anchors:
//! - [Languages header](https://talkbank.org/0info/manuals/CHAT.html#Languages_Header)
//! - [Language switching](https://talkbank.org/0info/manuals/CHAT.html#Language_Switching)

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift, ValidationTagged};

use crate::model::{DeclaredLanguagesRef, LanguageDeclarationError, LanguagePrecode};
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

/// What naming a code for a whole utterance does against the language the
/// utterance would be in without a precode.
///
/// An utterance without a precode is in the primary language of the admitted
/// `@Languages` declaration, for every speaker (an `@ID` language plays no
/// part); without an admitted declaration no language is in force, so nothing
/// can repeat it. The role itself is decided once, by
/// [`DeclaredLanguagesRef::member`]; [`crate::model::DeclaredLanguage`] maps
/// it to this effect. Validation (W780), the baseline and every transform
/// writer ask this same question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PrecodeEffect {
    /// The code is the language already in force: a precode for it is redundant.
    Repeats,
    /// The code differs from the language in force, or none is in force.
    Switches,
}

impl PrecodeEffect {
    /// The effect of a precode naming `code` under `declaration`. An
    /// undeclared code (E755) or an unavailable declaration repeats nothing.
    pub(crate) fn of(
        code: &LanguageCode,
        declaration: Result<DeclaredLanguagesRef<'_>, LanguageDeclarationError>,
    ) -> Self {
        match declaration.ok().and_then(|declared| declared.member(code)) {
            Some(member) => member.precode_effect(),
            None => Self::Switches,
        }
    }
}

/// How one utterance's baseline language is decided, borrowed from the tier
/// and declaration it reads.
///
/// The single owner of the baseline decision (a precode if present, else the
/// declaration's primary language). Language analysis, word validation (the
/// context's `tier_language`) and the whole-utterance switch observation
/// (E255) each derived it by hand before; they now read one value. The
/// precode cases are split by [`PrecodeEffect`], so a redundant precode
/// (W780) is a state the decision produces, not a second comparison a
/// validator re-derives.
#[derive(Debug, Clone, Copy)]
pub(crate) enum UtteranceBaseline<'a> {
    /// No precode: the declaration's primary language is in force.
    Default(&'a LanguageCode),
    /// A precode switches the utterance away from the language in force.
    Switched(&'a LanguagePrecode),
    /// A precode names the language already in force (W780).
    Redundant(&'a LanguagePrecode),
    /// Neither a precode nor an admitted declaration: no language is in force.
    Unresolved,
}

impl<'a> UtteranceBaseline<'a> {
    /// Decide the baseline of an utterance carrying `precode` under
    /// `declaration`.
    pub(crate) fn of(
        precode: Option<&'a LanguagePrecode>,
        declaration: Result<DeclaredLanguagesRef<'a>, LanguageDeclarationError>,
    ) -> Self {
        match (precode, declaration) {
            (Some(precode), declaration) => match PrecodeEffect::of(&precode.code, declaration) {
                PrecodeEffect::Repeats => Self::Redundant(precode),
                PrecodeEffect::Switches => Self::Switched(precode),
            },
            (None, Ok(declared)) => Self::Default(declared.primary()),
            (None, Err(_)) => Self::Unresolved,
        }
    }

    /// The language the utterance's unmarked words are in, if any.
    pub(crate) const fn code(self) -> Option<&'a LanguageCode> {
        match self {
            Self::Default(code) => Some(code),
            Self::Switched(precode) | Self::Redundant(precode) => Some(&precode.code),
            Self::Unresolved => None,
        }
    }

    /// The owned baseline state, with its provenance.
    ///
    /// A redundant precode still scopes the utterance: it names the same
    /// language the default would, and it is the precode the transcript wrote.
    pub(crate) fn to_language(self) -> UtteranceLanguage {
        match self {
            Self::Default(code) => UtteranceLanguage::ResolvedDefault { code: code.clone() },
            Self::Switched(precode) | Self::Redundant(precode) => {
                UtteranceLanguage::ResolvedTierScoped {
                    code: precode.code.clone(),
                }
            }
            Self::Unresolved => UtteranceLanguage::Unresolved,
        }
    }
}
