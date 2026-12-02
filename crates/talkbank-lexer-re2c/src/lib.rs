#![cfg_attr(docsrs, feature(doc_cfg, doc_auto_cfg))]
#![deny(missing_docs)]

//! The re2c DFA lexer for CHAT and the tokens it emits.
//!
//! This is the first stage of `talkbank-parser-re2c`, which re-exports
//! [`lexer`], the token module and [`lex`] and [`lex_line`] at their
//! long-standing paths under `talkbank_parser_re2c`. It is a crate of its own
//! because the DFA `re2rust` generates from `src/lexer.re` is one very large
//! function: compiled here, once, the parser can be edited and its unit tests
//! built without compiling the lexer again.
//!
//! # Start here
//!
//! - [`lex`] and [`lex_line`] lex a line into a source-bound token list
//! - [`lexer`] exposes the iterator and the typed start conditions for
//!   targeted tier and body lexing
//!
//! Every token payload is constructed only by this crate's lexer rules; no
//! other crate can fabricate one.
//!
//! ```rust
//! use talkbank_lexer_re2c::{lex_line, lexer::COND_MAIN_CONTENT};
//!
//! let result = lex_line("hello .", COND_MAIN_CONTENT);
//! assert!(result.is_clean());
//! ```

#[doc(hidden)]
pub mod token;

use token::LexResult;

/// Lex a line starting from a given condition. Returns `LexResult`
/// with tokens and error-checking utilities. Embedded NUL bytes are errors,
/// not terminators; lexing continues through the complete input.
///
/// Tokens and reports borrow the caller's source without copying it.
/// Arbitrary generated state numbers are not valid entry points:
/// ```compile_fail
/// let _ = talkbank_lexer_re2c::lex_line("", usize::MAX);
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
/// use talkbank_lexer_re2c::lexer::{Lexer, COND_INITIAL};
/// let mut lexer = Lexer::new("abc", COND_INITIAL);
/// lexer.cursor = 1;
/// ```
/// Its source cannot be replaced after construction:
/// ```compile_fail
/// use talkbank_lexer_re2c::lexer::{Lexer, COND_INITIAL};
/// let mut lexer = Lexer::new("abc", COND_INITIAL);
/// let _ = lexer.input;
/// ```
/// Internal DFA state cannot be injected:
/// ```compile_fail
/// use talkbank_lexer_re2c::lexer::{Lexer, COND_INITIAL};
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
    // generated explicitly with the pinned tool and committed as
    // `src/generated/lexer.rs`, which is included below by its path (relative
    // to this file, so a packaged crate resolves it too). The generator emits a `continue` after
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

        include!("generated/lexer.rs");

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
