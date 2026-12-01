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
#[doc(hidden)]
pub mod parser;
pub mod source_text;
#[doc(hidden)]
pub mod token;

pub use chat_parser_impl::Re2cParser;

// Re-export talkbank-model for consumers.
pub use talkbank_model;

use token::LexResult;

/// Lex a line starting from a given condition. Returns `LexResult`
/// with tokens and error-checking utilities. Embedded NUL bytes are errors,
/// not terminators; lexing continues through the complete input.
///
/// Tokens and reports borrow the caller's source without copying it.
/// Arbitrary generated state numbers are not valid entry points:
/// ```compile_fail
/// let _ = talkbank_parser_re2c::lex_line("", usize::MAX);
/// ```
#[must_use]
pub fn lex_line(input: &str, condition: lexer::StartCondition) -> LexResult<'_> {
    LexResult::lex(input, condition)
}

/// Lex a complete line from INITIAL condition.
#[must_use]
pub fn lex(input: &str) -> LexResult<'_> {
    lex_line(input, lexer::COND_INITIAL)
}

/// Include generated lexer.
///
/// Only the lexer advances its source coordinates:
/// ```compile_fail
/// use talkbank_parser_re2c::lexer::{Lexer, COND_INITIAL};
/// let mut lexer = Lexer::new("abc", COND_INITIAL);
/// lexer.cursor = 1;
/// ```
/// Its source cannot be replaced after construction:
/// ```compile_fail
/// use talkbank_parser_re2c::lexer::{Lexer, COND_INITIAL};
/// let mut lexer = Lexer::new("abc", COND_INITIAL);
/// let _ = lexer.input;
/// ```
/// Internal DFA state cannot be injected:
/// ```compile_fail
/// use talkbank_parser_re2c::lexer::{Lexer, COND_INITIAL};
/// let mut lexer = Lexer::new("abc", COND_INITIAL);
/// lexer.condition = usize::MAX;
/// ```
pub mod lexer {
    mod input;
    pub use dfa::StartCondition;
    use input::LexerInput;

    // Generated lexer.rs will use crate::token::Token directly.
    const NONE: usize = usize::MAX;

    // Reason: the DFA is re2rust's output (an external tool we cannot change),
    // generated explicitly with the pinned tool; build.rs only copies the
    // vendored artifact into OUT_DIR. The generator emits a `continue` after
    // every state transition, `match` over single bytes, sign casts on its
    // tags. The DFA block in lexer.re has its own scoped exception for the
    // generator's hard fault on an invalid numeric state. The start-condition
    // constructor uses the ordinary panic lint.
    #[allow(
        clippy::needless_continue,
        clippy::single_match_else,
        clippy::match_same_arms,
        clippy::cast_sign_loss,
        clippy::cast_possible_wrap,
        clippy::redundant_else,
        clippy::branches_sharing_code,
        clippy::doc_markdown,
        clippy::unreadable_literal,
        clippy::too_many_lines,
        clippy::must_use_candidate,
        clippy::missing_const_for_fn,
        clippy::if_not_else,
        clippy::elidable_lifetime_names
    )]
    mod dfa {
        use super::{LexerInput, NONE};

        include!(concat!(env!("OUT_DIR"), "/lexer.rs"));

        // The start conditions map onto the DFA's private condition constants,
        // so they live beside the include. This module is hand-written: the
        // lints allowed above for the generated code are restored for it.
        #[warn(
            clippy::needless_continue,
            clippy::single_match_else,
            clippy::match_same_arms,
            clippy::cast_sign_loss,
            clippy::cast_possible_wrap,
            clippy::redundant_else,
            clippy::branches_sharing_code,
            clippy::doc_markdown,
            clippy::unreadable_literal,
            clippy::too_many_lines,
            clippy::must_use_candidate,
            clippy::missing_const_for_fn,
            clippy::if_not_else,
            clippy::elidable_lifetime_names
        )]
        mod start;
        pub use start::StartCondition;
    }
    pub use dfa::{Lexer, LexerSpan};

    // Re-export condition constants for start-state-based entry points.
    // Consumers can start the lexer in a specific condition to parse
    // isolated tiers (e.g., %mor body, %gra body, main tier content).
    /// Start condition for top-level line classification (`@`, `*`, `%`).
    pub const COND_INITIAL: StartCondition = StartCondition::Initial;
    /// Start condition for main-tier (`*SPK:`) content.
    pub const COND_MAIN_CONTENT: StartCondition = StartCondition::MainContent;
    /// Start condition for `%mor` tier content.
    pub const COND_MOR_CONTENT: StartCondition = StartCondition::MorContent;
    /// Start condition for `%gra` tier content.
    pub const COND_GRA_CONTENT: StartCondition = StartCondition::GraContent;
    /// Start condition for `%pho` tier content.
    pub const COND_PHO_CONTENT: StartCondition = StartCondition::PhoContent;
    /// Start condition for `%sin` tier content.
    pub const COND_SIN_CONTENT: StartCondition = StartCondition::SinContent;
    /// %wor uses `MAIN_CONTENT`, same word rules as main tier.
    pub const COND_WOR_CONTENT: StartCondition = StartCondition::MainContent;
    /// Start condition for generic dependent-tier text content.
    pub const COND_TIER_CONTENT: StartCondition = StartCondition::TierContent;
    /// %com: `text_with_bullets_and_pics` (adds `inline_pic` to `TIER_CONTENT`).
    pub const COND_COM_CONTENT: StartCondition = StartCondition::ComContent;
    /// User-defined tiers (%x*): `text_with_bullets`.
    pub const COND_USER_TIER_CONTENT: StartCondition = StartCondition::UserTierContent;
    /// Start condition for generic structured-header content.
    pub const COND_HEADER_CONTENT: StartCondition = StartCondition::HeaderContent;
    /// Start condition for `@ID` header content.
    pub const COND_ID_CONTENT: StartCondition = StartCondition::IdContent;
    /// Start condition for `@Types` header content.
    pub const COND_TYPES_CONTENT: StartCondition = StartCondition::TypesContent;
    /// Start condition for `@Languages` header content.
    pub const COND_LANGUAGES_CONTENT: StartCondition = StartCondition::LanguagesContent;
    /// Start condition for `@Participants` header content.
    pub const COND_PARTICIPANTS_CONTENT: StartCondition = StartCondition::ParticipantsContent;
    /// Start condition for `@Media` header content.
    pub const COND_MEDIA_CONTENT: StartCondition = StartCondition::MediaContent;
}

/// Build-time fingerprint of this crate's own complete source tree.
///
/// Includes parser recovery and conversion code; re2c also includes its
/// authored and vendored lexer. No sibling checkout is read at build time.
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
