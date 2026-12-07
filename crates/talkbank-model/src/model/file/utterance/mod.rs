//! Utterance model layer (main line + dependent tiers + validation metadata).
//!
//! In CHAT, each speaker turn is represented by one required main line and an
//! ordered set of optional dependent tiers.
//!
//! # CHAT Format Reference
//!
//! - [Main Tier Structure](https://talkbank.org/0info/manuals/CHAT.html#Utterances)
//! - [Dependent Tiers Overview](https://talkbank.org/0info/manuals/CHAT.html#DependentTiers)
//!
//! # Example
//!
//! ```text
//! *CHI: I want cookie .
//! %mor: pro:sub|I v|want n|cookie .
//! %gra: 1|2|NSUBJ 2|0|ROOT 3|2|OBJ 4|2|PUNCT
//! %com: reaches for cookie jar
//! ```

mod accessors;
mod alignment_metadata;
mod core;
mod language_switch;
mod parse_health;
mod utterance_language;
mod validate;

pub mod builder;
pub mod metadata;
pub mod serialization;
#[cfg(test)]
mod tests;

pub use accessors::{
    BulletSlot, SelectedMedia, SelectedMediaBullet, SelectedMediaTiming, select_media_bullet,
};
pub use builder::{DependentLowering, LoweredTiers, UnheldRecovery};
pub use core::{Utterance, UtteranceTiers};
pub use language_switch::LanguageSwitchRewrite;
pub use metadata::{
    DocumentLanguages, ResolvedUtteranceLanguages, ShortcutImpact, UtteranceDeclarationImpact,
};
pub use parse_health::{ParseHealth, ParseHealthState, ParseHealthTier, RecoveryRecord};
pub(crate) use parse_health::{PhonBindingTrust, RecoveredPhonTier};
pub(crate) use parse_health::{TierRecord, UnheldRegions};
pub use utterance_language::UtteranceLanguage;
pub(crate) use utterance_language::{PrecodeEffect, UtteranceBaseline};

pub(crate) use metadata::{
    PhoalnSlots, PhoalnWordBinding, RecoveredTier, SourceSlotCount, recovered_tiers_warning,
};

pub(crate) use metadata::UtteranceLanguageInput;
