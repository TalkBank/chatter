//! Dependent tier dispatch
//!
//! Routes dependent tier nodes to the appropriate tier parsers.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Word_Tier>

mod helpers;
mod parse;
mod parsed;
mod raw;
mod user_defined;

pub(crate) use parse::lower_dependent_tier;
pub(crate) use parsed::parse_wor_entry;
