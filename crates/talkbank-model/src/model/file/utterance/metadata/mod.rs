//! Derived metadata pipelines attached to `Utterance`.
//!
//! Alignment computations remain attached to their utterance owner. Language
//! analysis returns a completed immutable observation borrowing its inputs.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Languages_Header>

mod alignment;
mod declaration_impact;
mod language;

pub(crate) use alignment::{
    PhoalnSlots, PhoalnWordBinding, RecoveredTier, SourceSlotCount, recovered_tiers_warning,
};

pub use declaration_impact::{ShortcutImpact, UtteranceDeclarationImpact};
pub use language::{DocumentLanguages, ResolvedUtteranceLanguages};

pub(crate) use language::UtteranceLanguageInput;
