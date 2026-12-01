//! %pho and %mod tier parsers
//!
//! Parses phonological tier content into domain models using tree-sitter CST navigation.
//!
//! # Format
//!
//! Both tiers use the same simple format:
//! ```text
//! %pho:    wʌn tu θɹi
//! %mod:    wʌn tu θri
//! ```
//!
//! Tokens are separated by whitespace and align 1-1 with main tier words.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Phonology_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Phonology_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Model_Phonology>

pub(super) mod cst;

pub(in crate::parser) use cst::{parse_healthy_mod_envelope, parse_healthy_pho_envelope};
