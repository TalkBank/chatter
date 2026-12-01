//! Replacement annotation parsing
//!
//! Handles [: word1 word2 ...] and [:: word1 word2 ...] constructs
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Group_Scopes>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Retracing_Scope>

mod parse;

pub(in crate::parser) use parse::parse_replacement;
