//! Tier-specific dependent-tier parsers.
//!
//! Each submodule accepts CST nodes already identified as a specific tier and
//! converts them into typed model values while streaming parse errors.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Phonology_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Comment_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Coding_Tier>

pub mod admission;
pub mod gra;
mod grouped_views;
pub(in crate::parser) mod located;
pub mod mor;
pub mod pho;
pub mod sin;
pub(crate) mod standard_tier;
pub mod text;
pub mod wor;

// Re-export public parsing functions for convenience within parser module
