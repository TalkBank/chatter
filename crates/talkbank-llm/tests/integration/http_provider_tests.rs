//! Integration tests for the OpenAI-compatible HTTP `JudgmentProvider`.
//!
//! These exercise the real HTTP path against an `httpmock` stub: request
//! shape (URL path, method, JSON body), happy-path parse of a canned model
//! completion into a `HolisticJudgment`, and the typed-error mapping for
//! HTTP 5xx, malformed model content, and empty `choices`. The retry test
//! pins the attempt count via the mock's hit counter.
//!
//! The workspace denies `unwrap_used` / `expect_used` / `panic` here as in
//! production code, so each test returns `Result` and propagates failures.

use httpmock::{Method, MockServer};

use talkbank_llm::{ApiKey, HttpJudgmentProvider, HttpProviderConfig, RetryCount, TimeoutSecs};
use talkbank_model::SpeakerCode;
use talkbank_transform::speaker_id::DonorCode;
use talkbank_transform::speaker_id::{
    AdultRole, EndpointUrl, JudgmentError, JudgmentProvider, JudgmentRequest, ModelId, SessionId,
    SpeakerVerdict,
};

/// The canned holistic JSON the stub returns as the assistant message
/// content. This is exactly the shape `HolisticJudgment` deserializes.
const HOLISTIC_JSON: &str = r#"{
  "speaker_mapping": { "PAR0": "CHI", "PAR1": "adult" },
  "adult_roles": { "PAR1": "INV" },
  "sample_type": "confirmed",
  "merge_applicable": true,
  "confidence": { "mapping": 0.9, "roles": 0.8, "merge_applicable": 0.95 },
  "reasoning": "PAR1 prompts; PAR0 answers."
}"#;

/// Model identifier asserted in the request-body test and used in every
/// provider config below.
const TEST_MODEL: &str = "deepseek-v4-flash";

/// The stub completions path. Matches real OpenAI-compatible usage: the
/// provider appends `/chat/completions` to the configured `/v1` endpoint.
const COMPLETIONS_PATH: &str = "/v1/chat/completions";

/// Build a minimal `JudgmentRequest`. Empty samples are enough to exercise
/// the HTTP path; the prompt renderer still produces a non-empty system +
/// user message pair.
fn minimal_request() -> JudgmentRequest {
    JudgmentRequest {
        session_id: SessionId("itest_session".into()),
        sample_type: None,
        declared_roles: Vec::new(),
        consent_tier: None,
        age_months: None,
        anchor: SpeakerCode::new("CHI"),
        samples: Vec::new(),
    }
}

/// Build a provider config pointing at the mock server's `/v1` endpoint with
/// the given retry budget. The mock speaks plain HTTP, so no TLS is needed.
fn config_for(server: &MockServer, max_retries: RetryCount) -> HttpProviderConfig {
    HttpProviderConfig {
        endpoint: EndpointUrl(format!("{}/v1", server.base_url())),
        model: ModelId(TEST_MODEL.into()),
        api_key: None,
        timeout: TimeoutSecs(5),
        max_retries,
    }
}

// Test concurrency talkbank-llm-http-provider-tests-isolation: independent ephemeral loopback
// servers isolate requests. Cases run sequentially inside their test and every provider is dropped
// with its local server.

// Test state talkbank-llm-http-provider-tests-state: each adapter contract owns an isolated
// loopback httpmock server and real ureq Agent. The status matrix observes actual request counts;
// no paid endpoint or environment credential is consulted.

/// A 200 with a well-formed completion whose content is `HOLISTIC_JSON`
/// parses into a `HolisticJudgment` with the expected mapping.
/// Guards: The HTTP adapter sends the configured authenticated JSON request and admits the response
///   judgment.
/// Kind: contract
/// Not a type: The HTTP adapter classifies actual statuses before the private consuming `RetryBudget`
///   policy. Pure retry matrices and response-decoding cases use finite scripted outcomes or
///   literal bytes in the library tests. The actual loopback POST must match URL auth model zero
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
        then.status(200).json_body(serde_json::json!({
            "choices": [
                { "message": { "role": "assistant", "content": HOLISTIC_JSON } }
            ]
        }));
    });

    let mut config = config_for(&server, RetryCount(0));
    config.api_key = Some(ApiKey("sk-test-123".into()));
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

/// An HTTP 500 maps to `JudgmentError::Provider`.
/// Guards: Actual HTTP statuses are classified into the retryable and fatal outcomes used by
///   policy.
/// Kind: contract
/// Not a type: The HTTP adapter classifies actual statuses before the private consuming `RetryBudget`
///   policy. Pure retry matrices and response-decoding cases use finite scripted outcomes or
///   literal bytes in the library tests. Loopback 500 must cause three attempts with budget two
///   while 400 must cause one despite budget three; both yield Provider refusal.
/// State: [talkbank-llm-http-provider-tests-state]
/// Concurrency: [talkbank-llm-http-provider-tests-isolation]
#[test]
fn http_500_is_provider_error() -> Result<(), Box<dyn std::error::Error>> {
    for (status, retries, expected_calls) in [(500, 2, 3), (400, 3, 1)] {
        let server = MockServer::start();
        let mock = server.mock(|when, then| {
            when.method(Method::POST).path(COMPLETIONS_PATH);
            then.status(status).body("endpoint refusal");
        });
        let provider = HttpJudgmentProvider::new(config_for(&server, RetryCount(retries)));
        let error = provider
            .judge(&minimal_request())
            .err()
            .ok_or("HTTP refusal")?;
        assert!(matches!(error, JudgmentError::Provider(_)));
        assert_eq!(mock.calls(), expected_calls);
    }
    Ok(())
}
