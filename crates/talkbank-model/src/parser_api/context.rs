use crate::ChatOptionFlag;
use crate::Location;
use crate::model::content::word::ca::NormalizeCaOmissions;
use crate::model::{CaOptionEffect, MainTier};
use crate::validation::ConversationMode;

/// Retained semantic mode for a fragment parse.
///
/// Whole-file admission observes its header. A fragment caller supplies this
/// same mode explicitly when the surrounding file selects it.
#[talkbank_derive::chat_model(infrastructure)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FragmentSemanticContext {
    mode: ConversationMode,
}

impl FragmentSemanticContext {
    /// A fragment without an enclosing option uses standard interpretation.
    #[must_use]
    pub const fn new() -> Self {
        Self::for_mode(ConversationMode::Standard)
    }

    /// Retain an already established mode.
    #[must_use]
    pub const fn for_mode(mode: ConversationMode) -> Self {
        Self { mode }
    }

    /// Use the producing header flags once to derive fragment semantics.
    #[must_use]
    pub fn from_flags<'a>(flags: impl IntoIterator<Item = &'a ChatOptionFlag>) -> Self {
        Self::for_mode(ConversationMode::from_flags(flags))
    }

    /// The admitted semantic choice, which serves each fragment operation.
    #[must_use]
    pub const fn conversation_mode(&self) -> ConversationMode {
        self.mode
    }

    /// Interpret the main tier in the caller's context.
    ///
    /// # Errors
    ///
    /// The location of a standalone parenthetical requiring CA context when
    /// the caller's context does not supply it.
    pub fn interpret_main_tier(&self, main: MainTier) -> Result<MainTier, Location> {
        self.interpret_tier(main)
    }

    pub(super) fn interpret_tier<T: NormalizeCaOmissions>(
        &self,
        mut tier: T,
    ) -> Result<T, Location> {
        if self
            .mode
            .has_effect(CaOptionEffect::ParentheticalIsCaOmission)
        {
            tier.normalize_ca_omissions();
        } else if let Some(location) = tier.main_tier().find_context_dependent_ca_omission() {
            return Err(location);
        }
        Ok(tier)
    }
}

impl Default for FragmentSemanticContext {
    fn default() -> Self {
        Self::new()
    }
}
