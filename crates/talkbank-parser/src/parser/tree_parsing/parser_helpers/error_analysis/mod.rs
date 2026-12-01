//! Context-sensitive analysis for tree-sitter `ERROR` nodes.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

pub(crate) mod dedicated;
mod dependent_tier;
mod file;

pub(crate) use dependent_tier::{
    analyze_dependent_tier_error_with_context, analyze_readable_dependent_error,
};
pub(crate) use file::analyze_error_node;
