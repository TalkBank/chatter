//! Integration tests for the OpenAI-compatible HTTP `JudgmentProvider`.
//!
//! These exercise the real HTTP path against an `httpmock` stub: request
//! shape (URL path, method, JSON body), happy-path parse of a canned model
//! completion into a `HolisticJudgment`, and what the adapter passes to the
//! retry policy. The policy itself is tested in the library without a server.
//!
//! The workspace denies `unwrap_used` / `expect_used` / `panic` here as in
//! production code, so each test returns `Result` and propagates failures.

use httpmock::{Method, MockServer};

use talkbank_llm::{ApiKey, HttpJudgmentProvider, HttpProviderConfig, RetryCount, TimeoutSecs};
use talkbank_transform::speaker_id::{
    AdultRole, DonorCode, EndpointUrl, JudgmentError, JudgmentProvider, ModelId, SpeakerVerdict,
};

use crate::fixture::{completion, minimal_request};

/// Model identifier asserted in the request-body test and used in every
/// provider config below.
const TEST_MODEL: &str = "deepseek-v4-flash";

/// The stub completions path. Matches real OpenAI-compatible usage: the
/// provider appends `/chat/completions` to the configured `/v1` endpoint.
const COMPLETIONS_PATH: &str = "/v1/chat/completions";

/// Build a provider config pointing at the mock server's `/v1` endpoint with
/// the given retry budget. The mock speaks plain HTTP, so no TLS is needed.
fn config_for(server: &MockServer, max_retries: RetryCount) -> HttpProviderConfig {
    let mut config = HttpProviderConfig::new(
        EndpointUrl(format!("{}/v1", server.base_url())),
        ModelId(TEST_MODEL.into()),
    );
    config.timeout = TimeoutSecs(5);
    config.max_retries = max_retries;
    config
}

// Test concurrency talkbank-llm-http-provider-tests-isolation: independent ephemeral loopback
// servers isolate requests. Cases run sequentially inside their test and every provider is dropped
// with its local server.

// Test state talkbank-llm-http-provider-tests-state: each adapter contract owns an isolated
// loopback httpmock server and real ureq Agent. The refusal cases observe actual request counts;
// no paid endpoint or environment credential is consulted.

/// A 200 with a well-formed completion whose content is `HOLISTIC_JSON`
/// parses into a `HolisticJudgment` with the expected mapping.
/// Guards: The HTTP adapter sends the configured authenticated JSON request and admits the response
///   judgment.
/// Kind: contract
/// Not a type: The retry policy and response decoding are tested on scripted outcomes and literal
///   bytes in the library. What reaches the wire is the HTTP client's. The actual loopback POST must match URL auth model zero
///   temperature response format and messages, returning the expected adult mapping in exactly one
///   call.
/// State: [talkbank-llm-http-provider-tests-state]
/// Concurrency: [talkbank-llm-http-provider-tests-isolation]
#[test]
fn judge_parses_canned_completion() -> Result<(), Box<dyn std::error::Error>> {
    let server = MockServer::start();
    let mock = server.mock(|when, then| {
        when.method(Method::POST).path(COMPLETIONS_PATH)
            .header("authorization", "Bearer sk-test-123")
            .json_body_includes(r#"{"model":"deepseek-v4-flash","temperature":0,"response_format":{"type":"json_object"}}"#)
            .body_includes("\"messages\"");
        then.status(200).json_body(completion("stop"));
    });

    let mut config = config_for(&server, RetryCount(0));
    config.api_key = Some(ApiKey::new("sk-test-123".into()));
    let provider = HttpJudgmentProvider::new(config);
    let judgment = provider
        .judge(&minimal_request())
        .map_err(|error| format!("judge should parse the canned completion: {error:?}"))?;

    mock.assert_calls(1);
    assert!(
        judgment.merge_applicable(),
        "merge_applicable must be true per the canned JSON"
    );
    assert_eq!(
        judgment.speaker_mapping().get(&DonorCode("PAR1".into())),
        Some(&SpeakerVerdict::Adult(AdultRole::Inv)),
        "PAR1 must map to the adult verdict"
    );
    Ok(())
}

/// A refused request makes one call, whatever its retry budget: HTTP 400 is
/// final, and this 429 asks for a longer wait than the policy accepts.
/// Guards: The adapter passes the real status and `Retry-After` header to the retry policy.
/// Kind: contract
/// Not a type: Status and header arrive as bytes through the HTTP client; the policy over them is
///   tested in the library. A dropped header would show here as three calls and real waits.
/// State: [talkbank-llm-http-provider-tests-state]
/// Concurrency: [talkbank-llm-http-provider-tests-isolation]
#[test]
fn status_and_retry_after_reach_the_policy() -> Result<(), Box<dyn std::error::Error>> {
    for (status, retry_after, expected) in [(400, "1", "HTTP 400"), (429, "3600", "wait of 3600 s")]
    {
        let server = MockServer::start();
        let mock = server.mock(|when, then| {
            when.method(Method::POST).path(COMPLETIONS_PATH);
            then.status(status)
                .header("retry-after", retry_after)
                .body("endpoint refusal");
        });
        let provider = HttpJudgmentProvider::new(config_for(&server, RetryCount(2)));
        let error = provider
            .judge(&minimal_request())
            .err()
            .ok_or("HTTP refusal")?;
        assert!(
            matches!(&error, JudgmentError::Provider(reason) if reason.contains(expected)),
            "{error:?}"
        );
        assert_eq!(mock.calls(), 1);
    }
    Ok(())
}
