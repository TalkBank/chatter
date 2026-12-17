//! The OpenAI-compatible HTTP `JudgmentProvider`.
//!
//! Wire shape: a single POST to `{endpoint}/chat/completions` carrying a
//! `ChatCompletionRequest` (model, `temperature = 0`, the rendered system +
//! user messages, and a `json_object` response format). The model's single
//! choice message content is parsed as a [`HolisticJudgment`], once
//! [`JudgedReply`] has established that the model finished it.
//!
//! All transport, status, and parse failures are mapped to the
//! provider-agnostic [`JudgmentError`] from `talkbank-transform`. This module
//! contains the toolchain's only network call.

use std::sync::Arc;
use std::time::{Duration, SystemTime};

use secrecy::{ExposeSecret, SecretString};
use serde::Serialize;
use sha2::{Digest, Sha256};
use ureq::Agent;
use ureq::http::header::RETRY_AFTER;

use talkbank_transform::speaker_id::{
    EndpointUrl, HolisticJudgment, JudgmentError, JudgmentProvider, JudgmentRequest, ModelId, Role,
    render_messages,
};

use crate::cache::ResponseCache;
use crate::completion::JudgedReply;
use crate::retry::{AttemptOutcome, attempt_with_retries};

// ---------------------------------------------------------------------------
// Named constants (no bare numeric literals in logic)
// ---------------------------------------------------------------------------

/// Default per-request global timeout, in seconds. Covers connect + send +
/// receive for one attempt (ureq's `timeout_global`).
const DEFAULT_TIMEOUT_SECS: u64 = 60;

/// Default number of additional attempts after the first on a retryable
/// failure. Zero means "try once, never retry".
const DEFAULT_MAX_RETRIES: u32 = 2;

/// Sampling temperature for the completion. Always zero: the judgment task is
/// deterministic classification, not generation, so we want the model's
/// most-likely structured output with no sampling noise.
const TEMPERATURE_ZERO: u8 = 0;

/// The OpenAI `response_format.type` value requesting a raw JSON object.
const RESPONSE_FORMAT_JSON_OBJECT: &str = "json_object";

/// The path appended to the configured endpoint for chat completions.
const CHAT_COMPLETIONS_PATH: &str = "/chat/completions";

/// The role string for a system message in the OpenAI wire format.
const WIRE_ROLE_SYSTEM: &str = "system";

/// The role string for a user message in the OpenAI wire format.
const WIRE_ROLE_USER: &str = "user";

/// The `Content-Type` for the JSON request body.
const CONTENT_TYPE_JSON: &str = "application/json";

// ---------------------------------------------------------------------------
// Configuration newtypes
// ---------------------------------------------------------------------------

/// Bearer API key for the endpoint, sent verbatim in the
/// `Authorization: Bearer <key>` header. `Debug` prints a placeholder, here
/// and in every value that holds one; only this module can read the key.
#[derive(Debug, Clone)]
pub struct ApiKey(SecretString);

impl ApiKey {
    /// Take ownership of a key.
    #[must_use]
    pub fn new(key: String) -> Self {
        Self(key.into())
    }
}

/// Per-attempt request timeout, in whole seconds.
#[derive(Debug, Clone, Copy)]
pub struct TimeoutSecs(pub u64);

/// Number of additional attempts after the first on a retryable failure: a
/// transport error, or HTTP 408, 409, 429 or 5xx. Attempts are spaced by a
/// growing wait, or by the one the endpoint asks for.
/// `RetryCount(0)` means a single attempt with no retries.
#[derive(Debug, Clone, Copy)]
pub struct RetryCount(pub u32);

/// Something a person waiting for a judgment should know before it arrives.
#[derive(Debug)]
pub enum ProviderNotice {
    /// A request failed and will be sent again after `wait`.
    Retrying {
        /// Why the request failed.
        reason: String,
        /// How long the provider waits first.
        wait: Duration,
    },
    /// The cache holds a reply to this request that yields no judgment, so
    /// the endpoint is asked again.
    StoredReplyUnusable(JudgmentError),
}

impl std::fmt::Display for ProviderNotice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Retrying { reason, wait } => {
                write!(f, "{reason}; trying again in {:.1} s", wait.as_secs_f64())
            }
            Self::StoredReplyUnusable(refusal) => {
                write!(
                    f,
                    "asking again, since the cached reply is unusable: {refusal}"
                )
            }
        }
    }
}

/// Where notices go unless the caller says otherwise: a `tracing` warning.
fn log_notice(notice: &ProviderNotice) {
    tracing::warn!("{notice}");
}

/// Everything the HTTP provider needs to make one judgment call.
#[derive(Debug, Clone)]
pub struct HttpProviderConfig {
    /// Endpoint base URL (e.g. `https://api.example.com/v1`). The provider
    /// appends `CHAT_COMPLETIONS_PATH` to it.
    pub endpoint: EndpointUrl,
    /// Model identifier sent in the request body (e.g. `deepseek-v4-flash`).
    pub model: ModelId,
    /// Optional bearer key. When `Some`, an `Authorization` header is added.
    pub api_key: Option<ApiKey>,
    /// Per-attempt request timeout.
    pub timeout: TimeoutSecs,
    /// Retry budget for failures that may clear by themselves.
    pub max_retries: RetryCount,
    /// Receives each [`ProviderNotice`] as it happens.
    pub notify: fn(&ProviderNotice),
}

impl HttpProviderConfig {
    /// Build a config for `endpoint` + `model`, filling the timeout and retry
    /// budget from the named defaults, logging notices as `tracing` warnings
    /// and leaving the API key unset. Callers
    /// that need auth or non-default timing set those fields afterward.
    #[must_use]
    pub const fn new(endpoint: EndpointUrl, model: ModelId) -> Self {
        Self {
            endpoint,
            model,
            api_key: None,
            timeout: TimeoutSecs(DEFAULT_TIMEOUT_SECS),
            max_retries: RetryCount(DEFAULT_MAX_RETRIES),
            notify: log_notice,
        }
    }
}

// ---------------------------------------------------------------------------
// Provider
// ---------------------------------------------------------------------------

/// An OpenAI-compatible HTTP judgment provider.
///
/// Holds the config and a
/// prebuilt ureq [`Agent`] (a cheap-to-clone connection pool) so repeated
/// calls reuse connections. The optional [`ResponseCache`] is wrapped in an
/// `Arc` so the provider (and every clone of it) shares one cache handle
/// rather than each clone opening and rewriting its own copy of the file.
#[derive(Debug, Clone)]
pub struct HttpJudgmentProvider {
    /// Endpoint, model, auth, timeout, and retry budget.
    config: HttpProviderConfig,
    /// Connection pool + timeout policy, built once from `config`.
    agent: Agent,
    /// Persistent response cache. `None` means every call is a live HTTP
    /// request (today's behavior, unchanged).
    cache: Option<Arc<ResponseCache>>,
}

impl HttpJudgmentProvider {
    /// Build a provider from `config` with no response cache: every call is
    /// a live HTTP request.
    #[must_use]
    pub fn new(config: HttpProviderConfig) -> Self {
        Self {
            agent: build_agent(&config),
            config,
            cache: None,
        }
    }

    /// Build a provider from `config`, backed by `cache`. A repeated request
    /// (same endpoint and exact wire-request JSON) is served from `cache`
    /// without an HTTP call; a new request is answered over HTTP, and a
    /// response body that yields a judgment is written through to `cache`.
    pub fn with_cache(config: HttpProviderConfig, cache: ResponseCache) -> Self {
        Self {
            agent: build_agent(&config),
            config,
            cache: Some(Arc::new(cache)),
        }
    }

    /// The completions URL: configured endpoint + `CHAT_COMPLETIONS_PATH`.
    fn completions_url(&self) -> String {
        format!("{}{}", self.config.endpoint.0, CHAT_COMPLETIONS_PATH)
    }

    /// Build the typed wire request from the rendered messages.
    fn build_request(&self, messages: Vec<WireMessage>) -> ChatCompletionRequest {
        ChatCompletionRequest {
            model: self.config.model.0.clone(),
            temperature: TEMPERATURE_ZERO,
            messages,
            response_format: ResponseFormat {
                kind: RESPONSE_FORMAT_JSON_OBJECT,
            },
        }
    }

    /// Perform one HTTP attempt and classify it for the retry policy.
    ///
    /// `url` and the serialized `body` are built once by `judge` and reused
    /// for every attempt.
    fn attempt(&self, url: &str, body: &str) -> AttemptOutcome {
        let mut request = self
            .agent
            .post(url)
            .header("Content-Type", CONTENT_TYPE_JSON);
        if let Some(ApiKey(key)) = &self.config.api_key {
            request = request.header("Authorization", format!("Bearer {}", key.expose_secret()));
        }

        let mut response = match request.send(body) {
            Ok(response) => response,
            // The request itself cannot be built: a malformed URL, or a key
            // that is not legal header text.
            Err(malformed @ (ureq::Error::BadUri(_) | ureq::Error::Http(_))) => {
                return AttemptOutcome::Fatal(malformed.to_string());
            }
            // Connection refused, timeout and the like.
            Err(transport) => {
                return AttemptOutcome::Retryable {
                    reason: transport.to_string(),
                    server_wait: None,
                };
            }
        };
        let status = response.status();
        if status.is_success() {
            return match response.body_mut().read_to_string() {
                Ok(text) => AttemptOutcome::Body(text),
                Err(read_err) => AttemptOutcome::Retryable {
                    reason: format!("failed to read response body: {read_err}"),
                    server_wait: None,
                },
            };
        }
        AttemptOutcome::from_refusal(
            status,
            response
                .headers()
                .get(RETRY_AFTER)
                .and_then(|value| value.to_str().ok()),
            SystemTime::now(),
        )
    }
}

/// Build the ureq [`Agent`] for `config`: the per-attempt global timeout,
/// and HTTP-status-as-error turned OFF so `attempt` can classify the status
/// code itself and read the `Retry-After` header. Redirects are not followed:
/// ureq would resend a 301 or 302 as a GET without the prompt or the key, so
/// a redirect is reported like any other refusal. Shared by [`HttpJudgmentProvider::new`] and
/// [`HttpJudgmentProvider::with_cache`] so the two constructors cannot drift.
fn build_agent(config: &HttpProviderConfig) -> Agent {
    Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(config.timeout.0)))
        .http_status_as_error(false)
        .max_redirects(0)
        .build()
        .into()
}

/// Cache key for one request: hex SHA-256 of the endpoint URL followed by
/// the exact serialized wire-request JSON. The rendered messages (and thus
/// any prompt or `PromptVersion` change) are part of that JSON, so a stale
/// entry can never be served without a separate version field to keep in
/// sync by hand, the same versioned-key discipline `talkbank-cache` uses,
/// applied here by folding everything that affects the answer into the key.
fn compute_cache_key(endpoint: &EndpointUrl, body: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(endpoint.0.as_bytes());
    hasher.update(body.as_bytes());
    // `Sha256::finalize()`'s output type does not implement `LowerHex`
    // directly; format each byte instead of the whole digest.
    hasher
        .finalize()
        .iter()
        .fold(String::with_capacity(64), |mut hex, byte| {
            use std::fmt::Write as _;
            // Writing to a String cannot fail.
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

impl JudgmentProvider for HttpJudgmentProvider {
    /// Render the prompt, POST it, retry on retryable failures up to the
    /// configured budget, then read a finished reply as a
    /// [`HolisticJudgment`]. Never panics: every failure path returns a
    /// typed [`JudgmentError`].
    fn judge(&self, request: &JudgmentRequest) -> Result<HolisticJudgment, JudgmentError> {
        // 1. Build the completions URL once; each retry reuses the same string.
        let url = self.completions_url();

        // 2. Render the transport-neutral prompt and map to wire messages.
        //    `messages` is a local Vec not used after this point, so move
        //    content into each WireMessage rather than cloning.
        let (messages, _version) = render_messages(request);
        let wire_messages: Vec<WireMessage> = messages
            .into_iter()
            .map(|m| WireMessage {
                role: wire_role(m.role),
                content: m.content,
            })
            .collect();

        // 3. Build and serialize the typed request once (reused across retries).
        let wire_request = self.build_request(wire_messages);
        let body = serde_json::to_string(&wire_request)
            .map_err(|e| JudgmentError::Provider(format!("failed to serialize request: {e}")))?;

        // 4. Cache lookup: key = sha256(endpoint + wire request JSON), computed
        //    once for both the lookup and the write-through. A stored body
        //    that yields no judgment (earlier versions stored those too) is
        //    announced, asked for again and replaced.
        let cache_entry = self
            .cache
            .as_ref()
            .map(|cache| (cache, compute_cache_key(&self.config.endpoint, &body)));
        if let Some((cache, key)) = &cache_entry
            && let Some(stored) = cache.get(key)
        {
            match JudgedReply::admit(stored) {
                Ok(reply) => return Ok(reply.into_judgment()),
                Err(refusal) => {
                    (self.config.notify)(&ProviderNotice::StoredReplyUnusable(refusal));
                }
            }
        }

        // 5. Ask the endpoint, and store the body only once it has yielded a
        //    judgment: a stored failure would be served to every later run.
        let reply = JudgedReply::admit(attempt_with_retries(
            self.config.max_retries,
            self.config.notify,
            std::thread::sleep,
            || self.attempt(&url, &body),
        )?)?;
        match cache_entry {
            Some((cache, key)) => reply.store(cache, &key),
            None => Ok(reply.into_judgment()),
        }
    }
}

/// Map a transport-neutral [`Role`] to its OpenAI wire string. Exhaustive on
/// purpose: a new `Role` variant must be handled here, not silently defaulted.
const fn wire_role(role: Role) -> &'static str {
    match role {
        Role::System => WIRE_ROLE_SYSTEM,
        Role::User => WIRE_ROLE_USER,
    }
}

// ---------------------------------------------------------------------------
// Typed wire structs (serde) -- no hand-built JSON
// ---------------------------------------------------------------------------

/// The OpenAI `/chat/completions` request body.
#[derive(Debug, Serialize)]
struct ChatCompletionRequest {
    /// Model identifier.
    model: String,
    /// Sampling temperature; always `TEMPERATURE_ZERO`.
    temperature: u8,
    /// Ordered system + user messages.
    messages: Vec<WireMessage>,
    /// Requests a raw JSON-object response from the model.
    response_format: ResponseFormat,
}

/// One outgoing chat message in the OpenAI wire format. The `role` is a
/// known `&'static str` (`system` / `user`) chosen by `wire_role`, so it is
/// borrowed rather than allocated. This is the SEND side only; the incoming
/// side is `completion`.
#[derive(Debug, Serialize)]
struct WireMessage {
    /// `system` or `user`.
    role: &'static str,
    /// The message text.
    content: String,
}

/// The OpenAI `response_format` object: `{"type": "json_object"}`.
#[derive(Debug, Serialize)]
struct ResponseFormat {
    /// Serialized as the JSON key `type` (a Rust keyword, hence the rename).
    #[serde(rename = "type")]
    kind: &'static str,
}
