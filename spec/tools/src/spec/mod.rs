//! # Specification Parsing
//!
//! Loader and types for the authored specification. Each `spec/rules/<CODE>/`
//! directory holds one rule's page and its standalone CHAT examples, read by
//! [`rule_page`] for publication; whether its claims hold is the example
//! harness's business, in `talkbank-parser-tests`. The generators in
//! [`crate::output`] consume these types to emit error documentation.

pub mod rule_page;
