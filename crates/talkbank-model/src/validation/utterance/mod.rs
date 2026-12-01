//! Utterance-level validation checks shared across main/dependent tiers.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#CA_Overlaps>
//! - <https://talkbank.org/0info/manuals/CHAT.html#CA_Delimiters>
//! - <https://talkbank.org/0info/manuals/CHAT.html#QuotationFollows_Linker>
//! - <https://talkbank.org/0info/manuals/CHAT.html#QuotedNewLine_Terminator>
//!
//! These checks are intentionally utterance-local. Cross-utterance sequencing
//! rules (for example quotation/linker continuity across turns) live in the
//! `validation::cross_utterance` module.

pub(crate) mod gra_relation_vocabulary;
mod markup;
mod phon_tier;
mod spacing;
mod tiers;

// Re-export check functions so callers can keep using `validation::utterance::*`.
pub(crate) use markup::check_markup;
pub(crate) use phon_tier::{
    JudgedSources as JudgedPhonSources, JudgedTier as JudgedPhonTier, ObservedPhonTiers,
    PhonAdmission, PhonFindings, PhonUnitCounts, Side as PhonSide,
};
pub(crate) use spacing::check_spacing;
pub(crate) use tiers::check_dependent_tier_structure;

/// The parse provenance of this exact immutable utterance.
pub(crate) struct ObservedUtterance<'source> {
    utterance: &'source crate::Utterance,
    health: crate::model::ParseHealthState,
}

impl<'source> ObservedUtterance<'source> {
    pub(crate) fn of(utterance: &'source crate::Utterance) -> Self {
        Self {
            utterance,
            health: utterance.parse_health(),
        }
    }

    pub(crate) const fn utterance(&self) -> &'source crate::Utterance {
        self.utterance
    }

    pub(crate) const fn health(&self) -> crate::model::ParseHealthState {
        self.health
    }
}
