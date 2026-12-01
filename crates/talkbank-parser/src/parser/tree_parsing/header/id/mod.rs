//! @ID header parsing
//!
//! **Grammar Rule** (`grammar/grammar.js`, `id_contents`): ten
//! pipe-terminated fields. The languages field is optional. Every optional
//! later field is written as
//! `optional($.whitespaces), optional(seq($.id_<field>, optional($.whitespaces)))`
//! before its pipe; the required speaker and role are
//! `optional($.whitespaces), $.id_<field>, optional($.whitespaces)` with a
//! trimmed token that may be empty. Padding around a field is consumed as
//! whitespace and the field text arrives trimmed. The generated carrier positions are named
//! in `parse.rs`, one constant per field.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#ID_Header>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Participants_Header>

mod parse;

pub use parse::parse_id_header;
