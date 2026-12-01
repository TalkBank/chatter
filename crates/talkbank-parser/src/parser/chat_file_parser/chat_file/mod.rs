//! Entry points for complete CHAT-file parsing.
//!
//! This directory provides both strict (`ParseResult`) and streaming (`ErrorSink`)
//! parse modes over the same CST traversal and recovery logic.
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

mod document_lowering;
mod helpers;
mod lowering_lines;
mod parse;
mod plan_decision;
mod recovered_tier;
mod recovery_coverage;
pub(crate) mod replacement;
pub(crate) mod revision;
mod source_admission;
mod streaming;
mod swallowed_lines;
#[cfg(test)]
mod tests;
pub(crate) mod tier_plan;
pub(crate) mod word_timing_plan;

pub use talkbank_model::ParseProduct;
