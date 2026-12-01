//! Re-export of the rule-selection type from the errors module.
//!
//! `validation::RuleSelection` and `errors::RuleSelection` are the same type;
//! the alias exists because callers reach for it from whichever module they
//! are already importing from.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

pub use crate::RuleSelection;
