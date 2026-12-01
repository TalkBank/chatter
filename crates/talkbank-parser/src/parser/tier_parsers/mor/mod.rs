//! `%mor` tier parser using tree-sitter CST.
//!
//! This module parses morphology content into `MorTier`/`MorWord` structures
//! and is used both for `%mor` tier parsing and for alignment-critical
//! utterance health checks.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#MOR_Format>

pub mod item;
pub mod tier;
pub mod word;
