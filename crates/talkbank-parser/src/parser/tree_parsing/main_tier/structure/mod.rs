//! Structural parsing for one CHAT main tier line.
//!
//! This layer decodes speaker prefix, content/body, utterance terminator, and
//! end-of-utterance adjuncts (postcodes and trailing bullets) before handing off
//! word-level details to content/word parsers.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Terminators>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Postcodes>

pub mod contents;
pub(in crate::parser) mod convert;
pub(crate) mod terminator;

pub use convert::convert_main_tier_node;
