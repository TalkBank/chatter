// Test code is exempt from this crate's `deny`-level panic lints,
// see `docs/panic-audit/talkbank-parser-re2c.md`.
#![cfg_attr(docsrs, feature(doc_cfg, doc_auto_cfg))]
#![deny(missing_docs)]

//! re2c-based CHAT parser and lexer.
//!
//! This crate provides an independent public CHAT parser and a comparison
//! backend for the default tree-sitter parser. Neither backend is a correctness
//! oracle: differences require adjudication against the CHAT specification.
//! Valid-input meaning should agree; invalid-input diagnostics and recovery
//! may differ. Finite passing comparisons do not prove complete CHAT support.
//!
//! # Start here
//!
//! - [`Re2cParser`] implements the shared [`talkbank_model::ChatParser`] trait
//! - [`lex`] and [`lex_line`] expose the re2c lexer directly for debugging and
//!   narrow parser tests
//! - [`lexer`] exposes start-condition constants for targeted tier/body lexing
//!
//! The native AST and its conversion to the shared model are crate-private:
//! a whole-file parse is public only through the shared parse funnel
//! ([`parser::parse_chat_file_to_model`], or [`talkbank_model::ChatParser`]),
//! which records every reported error on the model, so no caller can obtain
//! model values from a parse whose diagnostics were dropped. The AST's own
//! invariants (private fields, parser-owned grouping) are therefore held
//! inside this crate, where the examples in its docs are illustrations, not
//! doctests:
//!
//! ```compile_fail,E0603
//! use talkbank_parser_re2c::ast::ChatFile;
//! ```
//!
//! ```compile_fail,E0603
//! use talkbank_parser_re2c::convert::dependent_tier_to_model;
//! ```
//!
//! # Example
//!
//! This demonstrates model production only. `NullErrorSink` discards diagnostics;
//! a returned model may contain recovery and is not proof of valid input.
//! Validity decisions must retain parse findings and run shared validation.
//!
//! ```rust
//! use talkbank_model::{ChatParser, NullErrorSink};
//! use talkbank_parser_re2c::Re2cParser;
//!
//! let parser = Re2cParser::new();
//! let outcome = parser.parse_chat_file("@UTF8\n@Begin\n*CHI:\thello .\n@End\n", 0, &NullErrorSink);
//! assert!(outcome.into_option().is_some());
//! ```

pub(crate) mod ast;
#[doc(hidden)]
pub mod chat_parser_impl;
pub(crate) mod convert;
pub(crate) mod lexical;
#[doc(hidden)]
pub mod parser;
pub mod source_text;

pub use chat_parser_impl::Re2cParser;

// Re-export talkbank-model for consumers.
pub use talkbank_model;

// The lexer is the separate `talkbank-lexer-re2c` crate, so its generated DFA
// compiles once and apart from this parser. Its modules and entry points keep
// their paths here, and this crate's own code reaches them as `crate::lexer`
// and `crate::token`.
pub use talkbank_lexer_re2c::lexer;
#[doc(hidden)]
pub use talkbank_lexer_re2c::token;
pub use talkbank_lexer_re2c::{lex, lex_line};

/// Build-time fingerprint of this parser's complete source tree and of its
/// lexer's.
///
/// Includes parser recovery and conversion code and, through the digest the
/// `talkbank-lexer-re2c` build script hands this one, the authored and
/// vendored lexer and its tokens. No sibling checkout is read at build time.
pub const SOURCE_FINGERPRINT: &str = env!("TALKBANK_PARSER_SOURCE_FINGERPRINT");

#[cfg(test)]
mod pause_provenance_tests;

#[cfg(test)]
mod header_fragment_tests;

#[cfg(test)]
mod fragment_range_tests;

#[cfg(test)]
mod header_recovery_tests;

#[cfg(test)]
mod word_language_tests;
