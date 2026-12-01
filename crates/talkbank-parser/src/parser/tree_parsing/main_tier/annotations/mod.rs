//! Annotation parsing for main tier content
//!
//! This module handles parsing of:
//! - Replacements [: word1 word2...] and [:: word1 word2...]
//! - Scoped annotations [*], [//], [= text], etc.
//! - Overlap markers [<], [>]
//! - Retrace markers [//], [///], [/]
//! - Error markers [*], [* code]
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Group_Scopes>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Retracing_Scope>
//! - <https://talkbank.org/0info/manuals/CHAT.html#OverlapMarkers>

mod replacement;
mod scoped;

// Re-export public API
pub(in crate::parser) use replacement::parse_replacement;
pub(crate) use scoped::ParsedAnnotation;
pub(in crate::parser) use scoped::parse_scoped_annotations;
