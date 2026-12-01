//! The seam between chatter (deterministic) and a model endpoint. The
//! HTTP-backed implementation lives in the `talkbank-llm` crate; tests use
//! an in-crate mock. This keeps `talkbank-transform` model-free.

use super::output::HolisticJudgment;
use super::request::JudgmentRequest;

/// Why a judgment could not be produced. Provider-agnostic on purpose: the
/// HTTP crate maps its transport/parse failures into these variants.
#[derive(Debug, thiserror::Error)]
pub enum JudgmentError {
    /// The provider (network, endpoint, auth) failed before a usable
    /// response was obtained.
    #[error("judgment provider failed: {0}")]
    Provider(String),
    /// A response was obtained but did not parse into a [`HolisticJudgment`].
    #[error("malformed judgment response: {0}")]
    MalformedResponse(String),
}

/// A source of holistic judgments. One call per session.
pub trait JudgmentProvider {
    /// Produce a judgment for `request`, or a typed error. Implementations
    /// must not panic.
    fn judge(&self, request: &JudgmentRequest) -> Result<HolisticJudgment, JudgmentError>;
}
