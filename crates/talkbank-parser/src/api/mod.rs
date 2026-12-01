//! Public API for TalkBank parsing
//!
//! This module provides parsing APIs organized by level:
//! - `parser_api`, the [`talkbank_model::ParserBackend`] implementation
//!   behind every fragment and whole-file entry point (callers use
//!   [`talkbank_model::ChatParser`])
//!
//! CHAT reference anchors:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

pub(crate) mod fragment;
mod parser_api;
pub use parser_api::TreeSitterFunnelKey;
mod parser_impl;
mod single_item;

/// Run one fragment entry point for an in-crate test and return its value
/// when nothing at all was reported, or every diagnostic otherwise, so a
/// warning beside an admitted value is never dropped unseen.
#[cfg(test)]
pub(crate) fn fragment_result<T>(
    parse: impl FnOnce(&talkbank_model::ErrorCollector) -> talkbank_model::ParseOutcome<T>,
) -> crate::error::ParseResult<T> {
    let errors = talkbank_model::ErrorCollector::new();
    let outcome = parse(&errors);
    let reported = errors.into_vec();
    match outcome {
        talkbank_model::ParseOutcome::Parsed(value) if reported.is_empty() => Ok(value),
        talkbank_model::ParseOutcome::Parsed(_) | talkbank_model::ParseOutcome::Rejected => {
            Err(talkbank_model::ParseErrors::from(reported))
        }
    }
}
