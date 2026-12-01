//! # Output Formatters
//!
//! Code generators that transform parsed spec types into downstream artifacts.
//!
//! Each sub-module targets a different output format:
//! - [`markdown`] -- the published error documentation, one page per rule
//!   directory plus the index.
//! - [`error_code_enum`] -- the `ErrorCode` enum itself, from the per-code
//!   registry.

pub mod error_code_enum;
pub mod markdown;
