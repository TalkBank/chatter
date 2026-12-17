//! OpenAI-compatible HTTP implementation of `talkbank_transform`'s
//! `JudgmentProvider`. This is the only crate in the toolchain that makes a
//! network call to a model endpoint; `talkbank-transform` stays model-free.
//!
//! The provider renders the deterministic prompt (via
//! `talkbank_transform::speaker_id::render_messages`), POSTs it to an
//! OpenAI-compatible `/chat/completions` endpoint with `temperature = 0` and
//! a JSON-object response format, and reads the single returned message as
//! a `HolisticJudgment` if the model finished it. Every failure mode is mapped to the
//! provider-agnostic `JudgmentError` so callers never see a transport- or
//! parser-specific type.

#![warn(missing_docs)]

mod cache;
mod completion;
mod http_provider;
mod retry;

pub use cache::{CacheError, CachePath, ResponseCache};
pub use http_provider::{
    ApiKey, HttpJudgmentProvider, HttpProviderConfig, ProviderNotice, RetryCount, TimeoutSecs,
};
