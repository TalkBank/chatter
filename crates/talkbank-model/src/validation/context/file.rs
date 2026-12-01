//! Unshared configuration becomes immutable file facts in one consuming transition.

use super::ValidationContext;
use crate::RuleSelection;
use crate::model::{CaOptionEffect, ChatOptionFlag, ParticipantRoster, SpeakerCode};
use crate::model::{
    DeclaredLanguages, DeclaredLanguagesRef, LanguageCode, LanguageDeclarationError,
};
use std::collections::HashSet;

/// Conversation conventions selected for validation.
///
/// Validators never ask "is this CA"; they ask whether the mode produces one
/// named [`CaOptionEffect`] through [`Self::has_effect`]. The effect table
/// lives once, on [`ChatOptionFlag::has_effect`], and this mode reads it, so
/// the terminator waiver and the omission reinterpretation are each a
/// question a reader names rather than one predicate that answers both.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ConversationMode {
    /// Standard CHAT punctuation and omission rules.
    Standard,
    /// Conversation Analysis rules selected by `@Options: CA` or an explicit context.
    Ca,
}

impl ConversationMode {
    /// Derive the mode from the `@Options` flags actually present.
    ///
    /// This is the one route from observed flags to a mode: the whole-file
    /// validator and fragment callers pass the flags they hold, so no caller
    /// first collapses them to a bare boolean.
    pub fn from_flags<'a>(flags: impl IntoIterator<Item = &'a ChatOptionFlag>) -> Self {
        if flags
            .into_iter()
            .any(|flag| matches!(flag, ChatOptionFlag::Ca))
        {
            Self::Ca
        } else {
            Self::Standard
        }
    }

    /// Observe another option header. Once CA has been selected, other
    /// flags cannot revoke it.
    pub(crate) fn with_flags<'a>(
        self,
        flags: impl IntoIterator<Item = &'a ChatOptionFlag>,
    ) -> Self {
        match self {
            Self::Standard => Self::from_flags(flags),
            Self::Ca => Self::Ca,
        }
    }

    /// Whether this mode produces `effect`.
    ///
    /// `Ca` delegates to the `CA` flag's own effect table, so a change to
    /// what the flag does is made in one place and reaches every validator.
    #[must_use]
    pub const fn has_effect(self, effect: CaOptionEffect) -> bool {
        match self {
            Self::Standard => false,
            Self::Ca => ChatOptionFlag::Ca.has_effect(effect),
        }
    }
}

/// Frozen file facts shared by validation scopes.
///
/// The declaration is the sole source of its default language. Fields are
/// private and this payload has no mutable accessor or clone implementation.
/// Configure through [`ValidationContextBuilder`] before validation begins.
#[derive(Debug)]
pub struct SharedValidationData {
    participant_roster: ParticipantRoster,
    languages: Result<DeclaredLanguages, LanguageDeclarationError>,
    mode: ConversationMode,
    rules: RuleSelection,
}

impl SharedValidationData {
    /// Actual participant declaration evidence, independent of ID enrichment.
    #[must_use]
    pub const fn participant_roster(&self) -> &ParticipantRoster {
        &self.participant_roster
    }

    /// Retained declaration admission, including its actual refusal.
    pub fn language_declaration(
        &self,
    ) -> Result<DeclaredLanguagesRef<'_>, LanguageDeclarationError> {
        self.languages
            .as_ref()
            .map(DeclaredLanguages::as_ref)
            .map_err(|error| *error)
    }

    /// Derive the file baseline from its admitted primary language.
    #[must_use]
    pub fn default_language(&self) -> Option<&LanguageCode> {
        match self.language_declaration() {
            Ok(declared) => Some(declared.primary()),
            Err(_) => None,
        }
    }

    /// Conversation conventions selected before validation.
    #[must_use]
    pub const fn conversation_mode(&self) -> ConversationMode {
        self.mode
    }

    /// Selected validation rules, shared by every scope.
    #[must_use]
    pub const fn rules(&self) -> RuleSelection {
        self.rules
    }
}

/// Unshared file configuration before validation scopes may read it.
///
/// Consuming [`Self::build`] freezes these facts. Scope-local overlays belong
/// to the resulting [`ValidationContext`]. Reconfiguration starts a new builder.
#[derive(Debug)]
pub struct ValidationContextBuilder {
    data: SharedValidationData,
}

impl Default for ValidationContextBuilder {
    fn default() -> Self {
        Self {
            data: SharedValidationData {
                participant_roster: ParticipantRoster::unscoped(),
                languages: Err(LanguageDeclarationError::Absent),
                mode: ConversationMode::Standard,
                rules: RuleSelection::new(),
            },
        }
    }
}

impl ValidationContextBuilder {
    /// Select explicit participant codes for a fragment context.
    #[must_use]
    pub fn with_participant_ids(mut self, ids: HashSet<SpeakerCode>) -> Self {
        self.data.participant_roster = ParticipantRoster::from_codes(ids);
        self
    }

    /// Carry completed roster observation from actual document headers.
    pub(crate) fn with_participant_roster(mut self, roster: ParticipantRoster) -> Self {
        self.data.participant_roster = roster;
        self
    }

    /// Carry the actual declaration result without repeating cardinality admission.
    #[must_use]
    pub fn with_languages(
        mut self,
        languages: Result<DeclaredLanguages, LanguageDeclarationError>,
    ) -> Self {
        self.data.languages = languages;
        self
    }

    /// Select the conversation conventions for this context.
    #[must_use]
    pub const fn with_conversation_mode(mut self, mode: ConversationMode) -> Self {
        self.data.mode = mode;
        self
    }

    /// Carry the actual rule selection into all validation scopes.
    #[must_use]
    pub const fn with_rules(mut self, rules: RuleSelection) -> Self {
        self.data.rules = rules;
        self
    }

    /// Consume configuration and publish immutable shared file facts.
    #[must_use]
    pub fn build(self) -> ValidationContext {
        ValidationContext::from_file_data(self.data)
    }
}
