//! Actual loopback transport and file-backed replay retain their producing world.
#[path = "holistic_fixture.rs"]
mod fixture;

// Test concurrency chatter-holistic-judgment-cli-isolation: each test owns its server and native
// files. Only child-local environment is configured. Synchronous completion and real pending
// readback precede consuming replay; cache replay retains the original server until its request-
// count assertion.

// Test state chatter-holistic-judgment-cli-state: one owned loopback HTTP server supplies the
// authored response. A private fixture retains that server and its actual registered mock
// identity. An isolated CliHarness and temporary directory own complete canonical source bytes
// native pending files and either context JSON or the real cache file. Production timestamps are
// decoded as RecordedTime. No remote provider or process-wide environment is changed.

/// Guards: Session metadata reaches actual HTTP prompt and exact LLM-stamped native review
/// Kind: journey
/// Not a type: Private factories own the actual endpoint and its registered mock identity with the
///   complete reference source isolated CLI directory and exact input bytes. Consuming context
///   completion or flag-run completion binds every actual pending record to its producing world.
///   Environment replay requires the completed flag run and its held cache path.  All four context
///   labels must match the real POST body exactly enough for the registered endpoint to respond.
///   One actual request strict pending decoding exact suggested actions role mapping confidence
///   model endpoint and reasoning remain external transport and wire obligations.
/// State: [chatter-holistic-judgment-cli-state]
/// Concurrency: [chatter-holistic-judgment-cli-isolation]
#[test]
fn speaker_id_holistic_session_context_labels_reach_judgment_request() {
    fixture::context().complete();
}
/// Guards: Actual flag cache publication supports environment-selected replay without another HTTP
///   request
/// Kind: journey
/// Not a type: Private factories own the actual endpoint and its registered mock identity with the
///   complete reference source isolated CLI directory and exact input bytes. Consuming context
///   completion or flag-run completion binds every actual pending record to its producing world.
///   Environment replay requires the completed flag run and its held cache path.  Two separate
///   native processes select the same real file through the flag then the child environment. Both
///   exact pending decisions and provider provenance must match while the actual registered server
///   sees one total request.
/// State: [chatter-holistic-judgment-cli-state]
/// Concurrency: [chatter-holistic-judgment-cli-isolation]
#[test]
fn speaker_id_holistic_llm_cache_flag_avoids_second_request() {
    fixture::cached()
        .fill_through_flag()
        .replay_through_environment();
}
