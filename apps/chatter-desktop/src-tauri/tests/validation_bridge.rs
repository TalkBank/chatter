// Test code: the panic-family clippy lints are relaxed by policy
// (assertions and fixture unwraps are the testing idiom); the
// workspace [lints] table holds production code to deny.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo,
    clippy::unimplemented
)]

//! Integration tests for the desktop app's validation pipeline and event bridge.
//!
//! Most of these call `validate_target_streaming()` directly on a plain thread
//! and verify that `FrontendEvent` serialization matches what the React
//! frontend expects.
//!
//! **That is not sufficient on its own, and this header used to say so as
//! though it were a design.** It read "exercise the same code paths as the
//! Tauri commands but without the Tauri runtime", which described precisely the
//! gap that let Chatter Desktop ship unable to validate anything for four
//! weeks: Tauri drives an `async fn` command ON its runtime, the cache nested a
//! runtime inside that, and it panicked every time. Every test here passed
//! throughout, because none of them had ever entered an async context.
//!
//! So any test of behaviour that could depend on the CALLING CONTEXT belongs in
//! the "from inside the async runtime" section at the end of this file, which
//! drives the code through `tauri::async_runtime::block_on` exactly as Tauri
//! would. A test that cannot reach the failing context proves nothing about it,
//! however many assertions it makes.
//!
//! Run with: `cargo test -p chatter-desktop --test validation_bridge`

mod common;

use common::workspace_root;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use chatter_desktop_lib::commands::{ValidationState, resolve_open_in_clan};
use chatter_desktop_lib::errors::TargetError;
use chatter_desktop_lib::events::{FrontendEvent, FrontendFileStatus};
use chatter_desktop_lib::protocol;
use chatter_desktop_lib::protocol::commands::{
    ExportFormat, ExportResultsRequest, OpenInClanRequest, ValidateRequest,
};
use chatter_desktop_lib::validation::{initialize_cache_at, validate_target_streaming_with_config};
use crossbeam_channel::Receiver;
use talkbank_transform::validation_runner::{ValidationConfig, ValidationRun};

/// Guards: Desktop wire preserves internal failure classification and unresolved validity
/// Kind: wire
/// Not a type: CompletedDiagnostics and the explicit source-context/status variants retain producer
///   failure independently from presentation admission. The actual serialized internalFailure tag
///   and explanatory message must survive JSON conversion of a real admitted producer fault.
/// State: none
/// Concurrency: none
#[test]
fn internal_failure_wire_status_is_not_invalidity_or_success() {
    use chatter_desktop_lib::events::to_frontend_events;
    use talkbank_model::{CompletedDiagnostics, ErrorCode, ParseError, Span};
    use talkbank_transform::validation_runner::{FileCompleteEvent, FileStatus, ValidationEvent};
    let failure = CompletedDiagnostics::admit(vec![ParseError::at_span(
        ErrorCode::InternalError,
        Span::new(0, 1),
        "producer fault",
    )])
    .unwrap_err();
    let [None, Some(event)] =
        to_frontend_events(ValidationEvent::FileComplete(FileCompleteEvent {
            path: PathBuf::from("sample.cha"),
            status: FileStatus::InternalFailure {
                failure,
                attempt: talkbank_transform::validation_runner::FailedAttempt::RoundtripReparse,
            },
            cache: talkbank_transform::CacheUse::Miss,
        }))
    else {
        panic!("one fileComplete event, no errors event");
    };
    let json = serde_json::to_value(event).unwrap();
    assert_eq!(json["status"]["type"], "internalFailure");
    assert!(
        json["status"]["message"]
            .as_str()
            .unwrap()
            .contains("validity was not determined")
    );
}

/// Context admission is a separate wire result, not a new finding or verdict.
/// Guards: Rejected Unicode source coordinates preserve producer evidence and visible context
///   refusal
/// Kind: wire
/// Not a type: CompletedDiagnostics and the explicit source-context/status variants retain producer
///   failure independently from presentation admission. The exact é🙂 byte boundaries distinguish
///   available from unavailable presentation while both must retain internalFailure on the wire.
/// State: none
/// Concurrency: none
#[test]
fn unavailable_source_context_preserves_original_evidence_and_wire_status() {
    use chatter_desktop_lib::events::to_frontend_events;
    use talkbank_model::{CompletedDiagnostics, ErrorCode, ErrorLabel, ParseError, Span};
    use talkbank_transform::validation_runner::{
        FailedAttempt, FileCompleteEvent, FileStatus, ValidationEvent,
    };
    for span in [Span::new(0, 2), Span::new(1, 4)] {
        let raw = ParseError::build(ErrorCode::InternalError)
            .at_span(span)
            .message("producer coordinate fault")
            .label(ErrorLabel::new(Span::new(0, 2), "original label"))
            .finish();
        let failure = CompletedDiagnostics::admit(vec![raw.clone()]).unwrap_err();
        let [
            Some(FrontendEvent::Errors { diagnostics, .. }),
            Some(complete),
        ] = to_frontend_events(ValidationEvent::FileComplete(FileCompleteEvent {
            path: PathBuf::from("sample.cha"),
            status: FileStatus::InternalFailure {
                failure,
                attempt: FailedAttempt::Validation {
                    source: talkbank_model::NamedSource::new(
                        talkbank_model::SourceName::new("sample.cha"),
                        "é🙂".to_owned(),
                    ),
                },
            },
            cache: talkbank_transform::CacheUse::NotConsulted,
        }))
        else {
            panic!("diagnostics then unchanged file status")
        };
        let diagnostic = &diagnostics[0];
        assert_eq!(
            diagnostic.error, raw,
            "absolute original evidence is unchanged"
        );
        let json = serde_json::to_value(diagnostic).expect("wire diagnostic");
        if span.start() == 0 {
            assert_eq!(json["sourceContext"]["kind"], "available");
            assert_eq!(json["sourceContext"]["location"]["line"], 1);
            assert_eq!(json["sourceContext"]["location"]["column"], 1);
        } else {
            assert_eq!(json["sourceContext"]["kind"], "unavailable");
            assert!(json["sourceContext"].get("location").is_none());
            // Miette wraps long messages and the HTML renderer adds markup.
            // The separate wire variant above owns the machine-readable result.
            for text in [&diagnostic.rendered_text, &diagnostic.rendered_html] {
                assert!(
                    text.contains("source")
                        && text.contains("context")
                        && text.contains("unavailable"),
                    "context failure must remain visible: {text}"
                );
            }
        }
        assert_eq!(
            serde_json::to_value(complete).expect("file status")["status"]["type"],
            "internalFailure"
        );
    }
}

/// Test-only convenience wrapper: production always threads an explicit
/// config and a cache pool selected for that config's active rule set (see
/// `ValidationState::cache_for_config` in `commands.rs`), but most tests here
/// don't care about either, so this uses the default rule configuration with a
/// two-worker test-only limit.
///
/// The cache is rooted in a temp directory, NOT the platform default. This
/// used to call `initialize_cache()`, whose doc comment claimed the result was
/// "isolated per-process by `cargo test`". It was not: that resolves the ONE
/// shared user cache directory, so running these tests operated on the
/// developer's real cache and, on 2026-08-03, pruned a 243 MB working cache
/// down to 1.3 MB mid-session. The claim was in a comment; nothing enforced it.
#[derive(Debug)]
struct NativeRun {
    events: Receiver<FrontendEvent>,
    _canceller: talkbank_transform::Canceller,
    _cache_dir: tempfile::TempDir,
}

impl NativeRun {
    fn complete(self) -> CompletedRun {
        CompletedRun::admit(self.events.iter().collect())
    }
}

fn validate_target_streaming(target: PathBuf) -> Result<NativeRun, TargetError> {
    let config = ValidationConfig {
        // These integration tests exercise event semantics, not scheduler
        // throughput. A bounded pool prevents parallel tests from each
        // multiplying themselves by every host CPU.
        jobs: std::num::NonZeroUsize::new(2),
        ..ValidationConfig::default()
    };
    let cache_dir = tempfile::tempdir().expect("owned cache directory");
    let cache = initialize_cache_at(cache_dir.path().to_path_buf(), config.cache_identity())
        .expect("test cache opens");
    let (events, canceller) = validate_target_streaming_with_config(target, &bound(config, cache))?;
    Ok(NativeRun {
        events,
        _canceller: canceller,
        _cache_dir: cache_dir,
    })
}

/// `config` bound to `cache`, which the test opened for `config`'s identity.
fn bound(
    config: ValidationConfig,
    cache: std::sync::Arc<talkbank_transform::CachePool>,
) -> ValidationRun {
    ValidationRun::new(config, talkbank_transform::RunCache::ReadWrite(cache))
        .expect("a cache opened for this run's identity")
}

/// Reference corpus path. Every `.cha` file under it must be valid CHAT.
fn reference_corpus() -> PathBuf {
    workspace_root().join("corpus/reference")
}

/// Count the `.cha` files the validator must discover, derived from disk.
///
/// The reference corpus is the sacred set and is expected to grow as new
/// fixtures are added (see `corpus/reference/`). Hardcoding the count as a
/// literal couples this desktop test to an unrelated number that breaks on
/// every legitimate fixture addition. Instead we discover the expected count by
/// globbing the same `**/*.cha` set the canonical `roundtrip_reference_corpus`
/// test runs against (an independent runtime walk here, vs that test's
/// compile-time rstest glob, so they can drift; they converge on the same set
/// today), and assert the validation run discovered and completed exactly that
/// many. This catches both a path/discovery regression (count drops to zero or
/// undercounts) and silent file-skipping, without breaking when the corpus
/// grows.
fn reference_corpus_cha_count() -> usize {
    walkdir::WalkDir::new(reference_corpus())
        .into_iter()
        .map(|entry| entry.expect("reference discovery must be complete"))
        .filter(|entry| entry.file_type().is_file())
        .filter(|entry| entry.path().extension().and_then(|ext| ext.to_str()) == Some("cha"))
        .count()
}

/// Collect all frontend events from a validation run.
fn collect_events(target: &Path) -> CompletedRun {
    validate_target_streaming(target.to_path_buf())
        .expect("desktop validation should start")
        .complete()
}

// Test concurrency src-tauri-validation-bridge-isolation-2: bounded native workers and bridge
// channels belong to each run. Reference OnceLock publishes immutable completed evidence;
// temporary cache owners isolate mutable storage.

// Test state src-tauri-validation-bridge-state-2: native runner and bridge read committed source
// bytes; each collected run owns its temporary cache through stream completion. Read-only
// reference events and their admitted summary are shared once.

#[cfg(target_os = "macos")]
/// Guards: Desktop Unicode filename aliases retain stored warning identity without E531
/// Kind: journey
/// Not a type: CompletedRun admits one complete native event stream and retains a single typed
///   summary for every consumer; emitted bytes and source-derived diagnostics remain external
///   observations. The filesystem normalization behavior for decomposed and composed filenames and
///   actual W109 rendered output require the native volume and runner.
/// State: [src-tauri-validation-bridge-state-2]
/// Concurrency: [src-tauri-validation-bridge-isolation-2]
#[test]
fn unicode_media_warning_uses_stored_identity_through_desktop_runtime() {
    let directory = tempfile::tempdir().expect("owned fixture directory");
    let root = dunce::canonicalize(directory.path()).expect("fixture root");
    let stored = root.join("Schlu\u{0308}ssel.cha");
    let composed = root.join("Schlüssel.cha");
    std::fs::copy(
        workspace_root().join("spec/rules/W109/decomposed-media-name.cha"),
        &stored,
    )
    .expect("copy canonical decomposed-media spec");
    for target in [&stored, &composed, &root] {
        if !target.exists() {
            continue;
        } // Case-sensitive volumes need not admit aliases.
        let events = tauri::async_runtime::block_on(async { collect_events(target) });
        let summary = summarize(&events);
        assert_eq!(summary.total_files, 1);
        let diagnostics: Vec<_> = events
            .iter()
            .filter_map(|event| {
                let FrontendEvent::Errors { diagnostics, .. } = event else {
                    return None;
                };
                Some(diagnostics)
            })
            .flatten()
            .collect();
        let warning = diagnostics
            .iter()
            .find(|d| d.error.code.as_str() == "W109")
            .expect("desktop must receive normalization warning");
        assert!(warning.error.message.contains("The @Media name"));
        assert!(warning.error.message.contains("The file name"));
        assert!(!warning.rendered_html.is_empty());
        assert!(!warning.rendered_text.is_empty());
        assert!(!diagnostics.iter().any(|d| d.error.code.as_str() == "E531"));
    }
}

/// Collect the reference corpus once for every read-only assertion in this
/// binary.
///
/// Seven tests used to launch seven identical 107-file validations in
/// parallel. Each launch opened another cache runtime and created a
/// CPU-sized worker pool, so the workspace-wide test run could lose worker
/// progress even though this integration binary passed in isolation. The
/// events are immutable evidence: sharing them removes duplicate work without
/// sharing mutable test state or weakening any assertion.
fn reference_corpus_events() -> &'static CompletedRun {
    static EVENTS: OnceLock<CompletedRun> = OnceLock::new();
    EVENTS.get_or_init(|| collect_events(&reference_corpus()))
}

/// Collect events from a run whose cache is rooted at an explicit directory.
///
/// The cache tests need a cache root of their own: one that is not the
/// developer's real cache, and not shared with the other cache test in this
/// binary. Passing the directory is what makes that possible without touching
/// process-global state.
fn collect_events_with_cache(target: &Path, cache_dir: &Path) -> CompletedRun {
    let config = ValidationConfig {
        jobs: std::num::NonZeroUsize::new(2),
        ..ValidationConfig::default()
    };
    let cache = initialize_cache_at(cache_dir.to_path_buf(), config.cache_identity())
        .expect("test cache opens");
    let (rx, _cancel_tx) =
        validate_target_streaming_with_config(target.to_path_buf(), &bound(config, cache))
            .expect("desktop validation should start");

    let mut events = Vec::new();
    while let Ok(event) = rx.recv() {
        events.push(event);
    }
    CompletedRun::admit(events)
}

/// Extract file-level stats from collected events.
struct RunSummary {
    total_files: usize,
    valid_files: usize,
    invalid_files: usize,
    /// file path → error count (errors + warnings)
    errors_by_file: BTreeMap<String, usize>,
    /// file path → count of Severity::Error only
    hard_errors_by_file: BTreeMap<String, usize>,
}

/// One observed stream admitted only after complete lifecycle/count accounting.
struct CompletedRun {
    events: Vec<FrontendEvent>,
    summary: RunSummary,
}

impl std::ops::Deref for CompletedRun {
    type Target = [FrontendEvent];
    fn deref(&self) -> &Self::Target {
        &self.events
    }
}

impl<'a> IntoIterator for &'a CompletedRun {
    type Item = &'a FrontendEvent;
    type IntoIter = std::slice::Iter<'a, FrontendEvent>;
    fn into_iter(self) -> Self::IntoIter {
        self.events.iter()
    }
}

impl IntoIterator for CompletedRun {
    type Item = FrontendEvent;
    type IntoIter = std::vec::IntoIter<FrontendEvent>;
    fn into_iter(self) -> Self::IntoIter {
        self.events.into_iter()
    }
}

impl CompletedRun {
    fn admit(events: Vec<FrontendEvent>) -> Self {
        assert!(matches!(events.first(), Some(FrontendEvent::Discovering)));
        let Some(FrontendEvent::Started { total_files }) = events.get(1) else {
            panic!("discovery must announce its file population")
        };
        let Some(FrontendEvent::Finished { stats, .. }) = events.last() else {
            panic!("collected run must finish completely")
        };
        let mut summary = RunSummary {
            total_files: *total_files,
            valid_files: 0,
            invalid_files: 0,
            errors_by_file: BTreeMap::new(),
            hard_errors_by_file: BTreeMap::new(),
        };
        let mut completed = std::collections::BTreeSet::new();
        let mut internal = 0;
        let mut roundtrip = 0;
        for event in &events[2..events.len() - 1] {
            match event {
                FrontendEvent::Errors {
                    file, diagnostics, ..
                } => {
                    assert!(!diagnostics.is_empty(), "empty Errors event");
                    assert!(
                        summary
                            .errors_by_file
                            .insert(file.clone(), diagnostics.len())
                            .is_none()
                    );
                    let hard = diagnostics.iter().filter(|d| d.error.is_error()).count();
                    if hard > 0 {
                        summary.hard_errors_by_file.insert(file.clone(), hard);
                    }
                }
                FrontendEvent::FileComplete { file, status } => {
                    assert!(completed.insert(file), "duplicate file completion");
                    match status {
                        FrontendFileStatus::Valid { .. } => summary.valid_files += 1,
                        FrontendFileStatus::Invalid { .. } => summary.invalid_files += 1,
                        FrontendFileStatus::Unverified { .. } => {
                            panic!("the desktop runs the complete check")
                        }
                        FrontendFileStatus::InternalFailure { .. } => internal += 1,
                        FrontendFileStatus::RoundtripFailed { .. } => {
                            summary.invalid_files += 1;
                            roundtrip += 1;
                        }
                        FrontendFileStatus::ReadError { .. } => summary.invalid_files += 1,
                    }
                }
                other @ (FrontendEvent::CacheUnavailable { .. }
                | FrontendEvent::Discovering
                | FrontendEvent::Started { .. }
                | FrontendEvent::Aborted { .. }
                | FrontendEvent::FinishedIncomplete { .. }
                | FrontendEvent::Stopped { .. }
                | FrontendEvent::Finished { .. }
                | FrontendEvent::NothingFound) => {
                    panic!("unexpected event inside a completed stream: {other:?}")
                }
            }
        }
        assert_eq!(completed.len(), summary.total_files);
        assert_eq!(stats.total_files, summary.total_files);
        assert_eq!(stats.valid_files, summary.valid_files);
        assert_eq!(stats.invalid_files, summary.invalid_files);
        assert_eq!(stats.internal_failures, internal);
        assert_eq!(stats.roundtrip_failed, roundtrip);
        assert!(
            summary
                .errors_by_file
                .keys()
                .all(|file| completed.contains(file))
        );
        Self { events, summary }
    }
}

fn summarize(run: &CompletedRun) -> &RunSummary {
    &run.summary
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

/// Guards: Desktop reference discovery accounts for every file without hard diagnostic errors
/// Kind: journey
/// Not a type: CompletedRun admits one complete native event stream and retains a single typed
///   summary for every consumer; emitted bytes and source-derived diagnostics remain external
///   observations. An independent checked filesystem walk supplies the exact population and real
///   parser/bridge findings must satisfy that population.
/// State: [src-tauri-validation-bridge-state-2]
/// Concurrency: [src-tauri-validation-bridge-isolation-2]
#[test]
fn reference_corpus_no_hard_errors() {
    let events = reference_corpus_events();
    let summary = summarize(events);
    let expected_files = reference_corpus_cha_count();

    assert_eq!(
        summary.total_files, expected_files,
        "validation should discover all {expected_files} reference corpus .cha files"
    );

    // Reference corpus may have warnings but must have zero hard errors
    assert!(
        summary.hard_errors_by_file.is_empty(),
        "reference corpus should produce zero errors (Severity::Error), but got errors in: {:?}",
        summary.hard_errors_by_file
    );

    // All files should complete (valid or invalid-with-warnings-only)
    assert_eq!(
        summary.valid_files + summary.invalid_files,
        expected_files,
        "all {expected_files} files should complete: {} valid + {} invalid = {}",
        summary.valid_files,
        summary.invalid_files,
        summary.valid_files + summary.invalid_files,
    );
}

/// Guards: Actual desktop validation events serialize required frontend keys
/// Kind: wire
/// Not a type: CompletedRun admits one complete native event stream and retains a single typed
///   summary for every consumer; emitted bytes and source-derived diagnostics remain external
///   observations. The JSON tags and fields produced from the real stream must satisfy the frontend
///   protocol independently of typed Rust event construction.
/// State: [src-tauri-validation-bridge-state-2]
/// Concurrency: [src-tauri-validation-bridge-isolation-2]
#[test]
fn frontend_events_serialize_to_expected_json_shape() {
    let events = reference_corpus_events();

    for event in events {
        let json = serde_json::to_value(event).unwrap();

        // Every event must have a "type" field (from #[serde(tag = "type")])
        assert!(
            json.get("type").is_some(),
            "event missing 'type' field: {json}"
        );

        let ty = json["type"].as_str().unwrap();
        match ty {
            "discovering" => {}
            "started" => {
                assert!(
                    json.get("totalFiles").is_some(),
                    "started missing totalFiles"
                );
            }
            "errors" => {
                assert!(json.get("file").is_some(), "errors missing file");
                assert!(
                    json.get("diagnostics").is_some(),
                    "errors missing diagnostics array"
                );
                assert!(json.get("source").is_some(), "errors missing source");
                if let Some(first) = json["diagnostics"]
                    .as_array()
                    .and_then(|items| items.first())
                {
                    assert!(first.get("error").is_some(), "diagnostic missing error");
                    assert!(
                        first.get("sourceContext").is_some(),
                        "diagnostic missing source admission"
                    );
                    assert!(
                        first.get("renderedHtml").is_some(),
                        "diagnostic missing renderedHtml"
                    );
                    assert!(
                        first.get("renderedText").is_some(),
                        "diagnostic missing renderedText"
                    );
                }
            }
            "fileComplete" => {
                assert!(json.get("file").is_some(), "fileComplete missing file");
                assert!(json.get("status").is_some(), "fileComplete missing status");
                let status = &json["status"];
                assert!(
                    status.get("type").is_some(),
                    "fileComplete status missing type"
                );
            }
            "finished" => {
                let stats = &json["stats"];
                assert!(
                    stats.get("totalFiles").is_some(),
                    "finished missing totalFiles"
                );
                assert!(
                    stats.get("validFiles").is_some(),
                    "finished missing validFiles"
                );
                assert!(
                    stats.get("invalidFiles").is_some(),
                    "finished missing invalidFiles"
                );
            }
            other => panic!("unexpected event type: {other}"),
        }
    }
}

/// Guards: Desktop command JSON retains current field names and rejects malformed identity digest
///   or jobs
/// Kind: wire
/// Not a type: ValidateRequest and SourceRevision admit nonempty identities, positive optional jobs
///   and fixed-width digest bytes before native command execution. External camelCase keys, the
///   32-byte digest, null versus zero jobs, and omitted runId/sourceRevision are independent
///   serialization contracts.
/// State: none
/// Concurrency: none
#[test]
fn protocol_contracts_serialize_to_expected_json_shape() {
    assert_eq!(protocol::events::VALIDATION, "validation-event");
    assert_eq!(protocol::commands::VALIDATE, "validate");
    assert_eq!(protocol::commands::CANCEL_VALIDATION, "cancel_validation");
    assert_eq!(
        protocol::commands::CHECK_CLAN_AVAILABLE,
        "check_clan_available"
    );
    assert_eq!(protocol::commands::OPEN_IN_CLAN, "open_in_clan");
    assert_eq!(protocol::commands::EXPORT_RESULTS, "export_results");
    assert_eq!(
        protocol::commands::REVEAL_IN_FILE_MANAGER,
        "reveal_in_file_manager"
    );

    let validate = serde_json::to_value(ValidateRequest {
        run_id: serde_json::from_value(serde_json::json!("protocol-run")).unwrap(),
        path: "/tmp/reference".into(),
        roundtrip: false,
        parser_kind: protocol::commands::ParserKindRequest::TreeSitter,
        strict_linkers: false,
        jobs: None,
    })
    .unwrap();
    assert_eq!(validate["path"], "/tmp/reference");
    assert_eq!(validate["runId"], "protocol-run");
    let mut missing_identity = validate.clone();
    missing_identity.as_object_mut().unwrap().remove("runId");
    assert!(serde_json::from_value::<ValidateRequest>(missing_identity).is_err());
    assert_eq!(validate["roundtrip"], false);
    assert_eq!(validate["parserKind"], "tree-sitter");
    assert_eq!(validate["strictLinkers"], false);
    assert!(validate["jobs"].is_null());

    // The job count is parsed at the request boundary: a positive count
    // arrives as given, and zero is refused rather than reinterpreted, the
    // same contract as the CLI's `--jobs`.
    let request_with_jobs = |jobs: serde_json::Value| {
        serde_json::from_value::<ValidateRequest>(serde_json::json!({
            "runId": "protocol-run",
            "path": "/tmp/reference",
            "roundtrip": false,
            "parserKind": "tree-sitter",
            "strictLinkers": false,
            "jobs": jobs,
        }))
    };
    assert_eq!(
        request_with_jobs(serde_json::json!(3)).unwrap().jobs,
        std::num::NonZeroUsize::new(3)
    );
    assert_eq!(
        request_with_jobs(serde_json::Value::Null).unwrap().jobs,
        None
    );
    assert!(request_with_jobs(serde_json::json!(0)).is_err());

    let open_in_clan = serde_json::to_value(OpenInClanRequest {
        file: "/tmp/reference.cha".into(),
        line: 12,
        col: 4,
        byte_offset: 33,
        source_revision: chatter_desktop_lib::source_revision::SourceRevision::from_source(
            "wire fixture",
        ),
        msg: "E001: bad".into(),
    })
    .unwrap();
    assert_eq!(open_in_clan["file"], "/tmp/reference.cha");
    assert_eq!(open_in_clan["line"], 12);
    assert_eq!(open_in_clan["col"], 4);
    assert_eq!(open_in_clan["byteOffset"], 33);
    assert_eq!(open_in_clan["msg"], "E001: bad");
    assert_eq!(
        open_in_clan["sourceRevision"]["digest"]
            .as_array()
            .unwrap()
            .len(),
        32
    );
    assert!(serde_json::from_value::<OpenInClanRequest>(open_in_clan.clone()).is_ok());
    for revision in [
        serde_json::json!({"digest": [0]}),
        serde_json::json!({"digest": vec![256; 32]}),
        serde_json::Value::Null,
    ] {
        let mut malformed = open_in_clan.clone();
        malformed["sourceRevision"] = revision;
        assert!(serde_json::from_value::<OpenInClanRequest>(malformed).is_err());
    }
    let mut missing = open_in_clan;
    missing.as_object_mut().unwrap().remove("sourceRevision");
    assert!(serde_json::from_value::<OpenInClanRequest>(missing).is_err());

    let export_request = serde_json::to_value(ExportResultsRequest {
        results: "[]".into(),
        format: ExportFormat::Json,
        path: "/tmp/results.json".into(),
    })
    .unwrap();
    assert_eq!(export_request["results"], "[]");
    assert_eq!(export_request["format"], "json");
    assert_eq!(export_request["path"], "/tmp/results.json");
}

/// Guards: Desktop file selection completes only the selected reference transcript
/// Kind: journey
/// Not a type: CompletedRun admits one complete native event stream and retains a single typed
///   summary for every consumer; emitted bytes and source-derived diagnostics remain external
///   observations. Native dispatch must select exactly the requested file and retain its emitted
///   path while producing no hard parser findings.
/// State: [src-tauri-validation-bridge-state-2]
/// Concurrency: [src-tauri-validation-bridge-isolation-2]
#[test]
fn single_file_validation() {
    // Use a known file from the reference corpus
    let file = workspace_root().join("corpus/reference/core/basic-conversation.cha");

    // Desktop single-file validation should validate exactly the selected file.
    let events = collect_events(&file);
    let summary = summarize(&events);

    assert_eq!(
        summary.total_files, 1,
        "single-file runs should report one file"
    );
    assert!(
        summary.hard_errors_by_file.is_empty(),
        "core/ files should have no hard errors"
    );

    let completed_files: Vec<_> = events
        .iter()
        .filter_map(|event| {
            if let FrontendEvent::FileComplete { file, .. } = event {
                // File identity follows platform path components, not the
                // choice of slash spelling in the serialized event.
                Some(Path::new(file))
            } else {
                None
            }
        })
        .collect();

    assert_eq!(
        completed_files.len(),
        1,
        "single-file runs should complete one file"
    );
    assert_eq!(
        completed_files[0],
        file.as_path(),
        "single-file runs should only complete the selected file"
    );
}

/// Test with a corpus that has known subdirectories to verify tree structure.
/// Uses the reference corpus which has core/, tiers/, etc. subdirectories.
/// Guards: Desktop recursive discovery emits absolute paths from distinct native subdirectories
/// Kind: journey
/// Not a type: CompletedRun admits one complete native event stream and retains a single typed
///   summary for every consumer; emitted bytes and source-derived diagnostics remain external
///   observations. Actual directory discovery and event path conversion must expose the committed
///   nested population using native Path semantics.
/// State: [src-tauri-validation-bridge-state-2]
/// Concurrency: [src-tauri-validation-bridge-isolation-2]
#[test]
// Reason: the desktop protocol carries absolute host paths as the host spells them; the test spells them the same way.
#[allow(clippy::disallowed_methods)]
fn nested_directory_produces_relative_paths_with_subdirs() {
    let events = reference_corpus_events();

    // Collect all file paths from Errors and FileComplete events
    let mut all_files = std::collections::BTreeSet::new();
    for event in events {
        if let FrontendEvent::Errors { file, .. } | FrontendEvent::FileComplete { file, .. } = event
        {
            all_files.insert(file);
        }
    }

    // All paths should be absolute (the event bridge sends absolute paths)
    for file in &all_files {
        assert!(
            Path::new(file).is_absolute(),
            "file path should be absolute: {file}"
        );
    }

    // There should be files from multiple subdirectories
    let unique_dirs: std::collections::BTreeSet<_> = all_files
        .iter()
        .filter_map(|f| {
            let p = std::path::Path::new(f);
            p.parent().map(|d| d.to_string_lossy().into_owned())
        })
        .collect();

    assert!(
        unique_dirs.len() > 1,
        "reference corpus should have files in multiple subdirectories, but found dirs: {:?}",
        unique_dirs
    );
    println!("Found {} unique directories in events:", unique_dirs.len());
    for dir in &unique_dirs {
        println!("  {dir}");
    }
}

/// Recursive discovery uses canonical spec data, not an optional external
/// corpus. The temporary directory owns both copies through event completion.
/// Guards: Every nested invalid spec emits E605 with styled HTML and plain diagnostics
/// Kind: journey
/// Not a type: CompletedRun admits one complete native event stream and retains a single typed
///   summary for every consumer; emitted bytes and source-derived diagnostics remain external
///   observations. The two copied E605 sources must both be discovered and rendered, preventing
///   empty or missing error streams from satisfying presentation checks.
/// State: [src-tauri-validation-bridge-state-2]
/// Concurrency: [src-tauri-validation-bridge-isolation-2]
#[test]
// Reason: the desktop protocol carries absolute host paths as the host spells them; the test spells them the same way.
#[allow(clippy::disallowed_methods)]
fn canonical_spec_errors_survive_nested_directory_discovery() {
    let directory = tempfile::tempdir().expect("owned fixture directory");
    let root = dunce::canonicalize(directory.path()).expect("fixture root");
    let nested = root.join("nested");
    std::fs::create_dir(&nested).expect("nested fixture directory");
    let fixture = workspace_root().join("spec/rules/E605/unknown-tier.cha");
    let paths = [root.join("root.cha"), nested.join("child.cha")];
    for path in &paths {
        std::fs::copy(&fixture, path).expect("copy canonical unsupported-tier spec");
    }
    let events = tauri::async_runtime::block_on(async { collect_events(&root) });
    let summary = summarize(&events);
    assert_eq!(summary.total_files, paths.len());
    assert_eq!(summary.invalid_files, paths.len());
    assert_eq!(summary.errors_by_file.len(), paths.len());
    for event in &events {
        if let FrontendEvent::Errors { diagnostics, .. } = event {
            for diagnostic in diagnostics {
                assert!(!diagnostic.rendered_text.is_empty());
                assert!(
                    diagnostic.rendered_html.contains("style="),
                    "{}",
                    diagnostic.rendered_html
                );
            }
        }
    }
    for path in paths {
        let key = path.to_string_lossy();
        assert!(
            summary.errors_by_file.contains_key(key.as_ref()),
            "missing {}",
            path.display()
        );
        assert!(
            events.iter().any(|event| matches!(event,
                FrontendEvent::Errors { file, diagnostics, .. }
                    if file == key.as_ref() && diagnostics.iter().any(|diagnostic|
                        diagnostic.error.code.as_str() == "E605")
            )),
            "missing canonical E605 for {}",
            path.display()
        );
    }
}

// Test concurrency src-tauri-validation-bridge-isolation: every file belongs to a unique TempDir;
// no timestamps, environment mutation or shared cleanup paths are used.

// Test state src-tauri-validation-bridge-state: an owned temporary directory supplies actual
// existing native files. Uncached ValidationRun avoids creating a database for a rejected target.

/// Guards: Existing text files receive the exact NotChatTranscript rejection
/// Kind: boundary
/// Not a type: Native target dispatch retains TargetError variants and uses the shared
///   transcript-path predicate before starting the validator. The native filesystem must report an
///   existing regular file before extension admission can select the rejection reason.
/// State: [src-tauri-validation-bridge-state]
/// Concurrency: [src-tauri-validation-bridge-isolation]
#[test]
fn non_chat_files_are_rejected_by_path_contract() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("input.txt");
    std::fs::write(&file, "not a .cha file").unwrap();
    let result = validate_target_streaming_with_config(
        file.clone(),
        &ValidationRun::uncached(ValidationConfig::default()),
    );

    // Match the VARIANT, not the message text. The rejection reason is now a
    // fact the type carries, so this no longer breaks on rewording and no
    // longer passes if a different rejection happens to share a substring.
    let rejection = result.expect_err("non-.cha file should be rejected");
    let TargetError::NotChatTranscript { path } = rejection else {
        panic!("expected a not-a-transcript rejection, got: {rejection}");
    };
    assert_eq!(path, file);
}

/// REGRESSION GUARD (highest-level desktop boundary test for the wrong-line bug):
/// the desktop bridge must render an error's caret/context at the error's TRUE
/// source line, exactly like the CLI. On 2026-06-05 the GUI was opened for the
/// first time and an error whose message said line 7 rendered its caret at line 3,
/// while the CLI rendered the same error correctly. Root cause: the ANSI/colored
/// render path resolved the error's window-relative label span against the FULL
/// file instead of the error's own windowed `"input"` source (see
/// `talkbank-transform::render_text_and_ansi_diagnostics`).
///
/// This pins the boundary against the committed spec fixture E601, whose invalid
/// `%mor:\t|||` tier sits on line 8 (after the @UTF8/@Begin/@Languages/
/// @Participants/@ID/@Comment header lines). miette renders the location header as
/// `[input:8:1]`, so both the plain `rendered_text` (the CLI reference, already
/// correct) and the HTML `rendered_html` (the GUI path) must contain `:8:`.
/// Guards: Desktop rendered caret and text name the canonical eighth source line
/// Kind: journey
/// Not a type: CompletedRun admits one complete native event stream and retains a single typed
///   summary for every consumer; emitted bytes and source-derived diagnostics remain external
///   observations. Miette source-window and ANSI-to-HTML transformations must both render line 7
///   from the actual malformed MOR fixture.
/// State: [src-tauri-validation-bridge-state-2]
/// Concurrency: [src-tauri-validation-bridge-isolation-2]
#[test]
fn desktop_bridge_renders_error_at_true_line() {
    // E601's `%mor:\t|||` is on line 7; the miette header is `[input:7:1]`.
    const TRUE_LINE_MARKER: &str = ":7:";

    let fixture = workspace_root().join("spec/rules/E601/malformed-mor.cha");

    let events = collect_events(&fixture);
    let mut checked = false;
    for event in &events {
        if let FrontendEvent::Errors { diagnostics, .. } = event {
            for d in diagnostics {
                checked = true;
                // The CLI (plain) path is the reference and already renders line 7.
                assert!(
                    d.rendered_text.contains(TRUE_LINE_MARKER),
                    "rendered_text should point at line 7 (the CLI reference):\n{}",
                    d.rendered_text
                );
                // The GUI (HTML) path must match the CLI line, not diverge to another.
                assert!(
                    d.rendered_html.contains(TRUE_LINE_MARKER),
                    "rendered_html must point at line 7 like the CLI, but did not:\n{}",
                    &d.rendered_html[..d.rendered_html.len().min(800)]
                );
            }
        }
    }
    assert!(
        checked,
        "expected at least one error diagnostic from the E601 fixture"
    );
}

// Test concurrency src-tauri-validation-bridge-isolation-3: each cache journey owns its directory
// and per-config state; sequential complete runs establish cache order, and bounded workers
// publish through owned channels.

// Test state src-tauri-validation-bridge-state-3: owned temporary cache directories and real
// SQLite/native validation test durable lookup and runtime context; the async journey drains
// completion before cleanup.

/// REGRESSION GUARD: the desktop's single-file validation path must hit the
/// same on-disk validation cache the CLI and the desktop's own directory path
/// use, not silently skip caching. Isolates the cache by passing this test's
/// own temp directory to `initialize_cache_at`, so it neither touches the
/// developer's real cache nor collides with the other cache test in this
/// binary.
/// Guards: Unchanged single-file validation misses once then hits the same durable cache
/// Kind: journey
/// Not a type: ValidationRun binds each immutable configuration to its admitted cache identity, and
///   CompletedRun retains completed native status accounting. Actual SQLite persistence and the
///   native worker cache lookup must produce false then true on Valid completion.
/// State: [src-tauri-validation-bridge-state-3]
/// Concurrency: [src-tauri-validation-bridge-isolation-3]
#[test]
fn single_file_validation_hits_cache_on_second_run() {
    let cache_owner = tempfile::tempdir().expect("owned cache directory");
    let cache_dir = cache_owner.path().to_path_buf();

    let file = workspace_root().join("corpus/reference/core/basic-conversation.cha");
    assert!(file.exists(), "fixture missing: {}", file.display());

    let cache_hit_flag = |events: &[FrontendEvent]| -> bool {
        events
            .iter()
            .find_map(|event| {
                let FrontendEvent::FileComplete {
                    status: FrontendFileStatus::Valid { cache_hit },
                    ..
                } = event
                else {
                    return None;
                };
                Some(*cache_hit)
            })
            .expect("one valid completion with an actual cache observation")
    };

    let first_run = collect_events_with_cache(&file, &cache_dir);
    assert!(
        !cache_hit_flag(&first_run),
        "first validation of a fresh cache must be a cache miss"
    );

    let second_run = collect_events_with_cache(&file, &cache_dir);
    assert!(
        cache_hit_flag(&second_run),
        "second validation of the same unchanged file must hit the cache, \
         like the CLI and the desktop's directory-validation path already do"
    );
}

/// REGRESSION GUARD: validating a single `.cha` file directly must run the
/// same `@Media`-filename check (E531) the desktop's directory-validation
/// path and the CLI already run. Before this fix, the single-file path
/// bypassed the shared worker loop (and its file-stem-derived checks)
/// entirely, so the identical file validated via "select this file" vs.
/// "select its parent folder" produced different rule sets.
/// Guards: Desktop single-file native dispatch retains E531 filename diagnostics
/// Kind: journey
/// Not a type: CompletedRun admits one complete native event stream and retains a single typed
///   summary for every consumer; emitted bytes and source-derived diagnostics remain external
///   observations. The actual stored filename must activate the same media-basename semantic check
///   as directory dispatch.
/// State: [src-tauri-validation-bridge-state-2]
/// Concurrency: [src-tauri-validation-bridge-isolation-2]
#[test]
fn single_file_validation_runs_media_filename_check() {
    let fixture = workspace_root().join("spec/rules/E531/different-media-name.cha");
    let events = collect_events(&fixture);

    let found_e531 = events.iter().any(|event| {
        if let FrontendEvent::Errors { diagnostics, .. } = event {
            diagnostics
                .iter()
                .any(|d| d.error.code == talkbank_model::ErrorCode::MediaFilenameMismatch)
        } else {
            false
        }
    });

    assert!(
        found_e531,
        "single-file validation of a file with a mismatched @Media basename \
         must report E531, the same as directory validation of the same file"
    );
}

/// REGRESSION GUARD: the single-file validation gate must use the exact same
/// `.cha`-file predicate as directory validation and the CLI
/// (`talkbank_transform::validation_runner::is_chat_transcript_path`), not a
/// desktop-local reimplementation. That shared predicate is case-sensitive on
/// the `.cha` extension and excludes macOS AppleDouble sidecar files
/// (`._name.cha`); a local case-insensitive/sidecar-inclusive copy would
/// accept files the directory walk (and CLAN) never would.
/// Guards: Uppercase extensions and AppleDouble sidecars receive NotChatTranscript
/// Kind: boundary
/// Not a type: Native target dispatch retains TargetError variants and uses the shared
///   transcript-path predicate before starting the validator. Existing .CHA and ._input.cha files
///   must reach the real path predicate rather than pass because of a missing-file error.
/// State: [src-tauri-validation-bridge-state]
/// Concurrency: [src-tauri-validation-bridge-isolation]
#[test]
fn single_file_gate_matches_shared_chat_transcript_predicate() {
    let directory = tempfile::tempdir().unwrap();
    let uppercase_ext = directory.path().join("input.CHA");
    std::fs::write(&uppercase_ext, "@UTF8\n@Begin\n@End\n").unwrap();
    let uppercase_result = validate_target_streaming_with_config(
        uppercase_ext,
        &ValidationRun::uncached(ValidationConfig::default()),
    );
    assert!(
        matches!(uppercase_result, Err(TargetError::NotChatTranscript { .. })),
        "a `.CHA` (uppercase) file must be rejected by the single-file gate, \
         matching the case-sensitive shared predicate used by directory validation"
    );

    let sidecar = directory.path().join("._input.cha");
    std::fs::write(&sidecar, "@UTF8\n@Begin\n@End\n").unwrap();
    let sidecar_result = validate_target_streaming_with_config(
        sidecar,
        &ValidationRun::uncached(ValidationConfig::default()),
    );
    assert!(
        matches!(sidecar_result, Err(TargetError::NotChatTranscript { .. })),
        "an AppleDouble sidecar file (`._name.cha`) must be rejected by the \
         single-file gate, matching the shared predicate directory validation uses"
    );
}

/// CLAIM CHECK: a user reported the app "ran slowly and did not use the
/// cache" while validating a folder of many files. The single-file cache path is
/// already guarded (`single_file_validation_hits_cache_on_second_run`); this
/// pins the DIRECTORY path that report exercised and documents the exact
/// cache contract that explains the experience: on re-validation of an unchanged
/// folder, every file that produced NO diagnostics is served from the cache,
/// while every file that produced ANY diagnostic (a warning is enough) is
/// deliberately re-validated so its warnings re-display (see
/// `validation_runner/worker.rs`: `CacheOutcome::Valid` is written only when
/// `errors.is_empty()`). On warning-heavy real corpora this means most files
/// re-validate every run, which is the true root of "it does not use the cache."
/// Cache isolated by passing this test's own directory to
/// `initialize_cache_at`, so it shares no state with any other test.
/// Guards: Repeated directory validation reuses clean verdicts while redisplaying diagnostics
/// Kind: journey
/// Not a type: ValidationRun binds each immutable configuration to its admitted cache identity, and
///   CompletedRun retains completed native status accounting. Native persistence must distinguish
///   diagnostic-bearing files from clean files over two complete runs of the identical corpus.
/// State: [src-tauri-validation-bridge-state-3]
/// Concurrency: [src-tauri-validation-bridge-isolation-3]
#[test]
fn directory_cache_serves_clean_files_and_rechecks_warned_files() {
    let cache_owner = tempfile::tempdir().expect("owned cache directory");
    let cache_dir = cache_owner.path().to_path_buf();

    let corpus = reference_corpus();

    // Files that emitted at least one diagnostic (warning or error) on a run.
    let files_with_diagnostics = |events: &[FrontendEvent]| -> std::collections::BTreeSet<String> {
        events
            .iter()
            .filter_map(|event| {
                let FrontendEvent::Errors { file, .. } = event else {
                    return None;
                };
                Some(file.clone())
            })
            .collect()
    };
    let cache_hit_files = |events: &[FrontendEvent]| -> std::collections::BTreeSet<String> {
        events
            .iter()
            .filter_map(|event| {
                let FrontendEvent::FileComplete { file, status } = event else {
                    return None;
                };
                matches!(
                    status,
                    FrontendFileStatus::Valid { cache_hit: true }
                        | FrontendFileStatus::Invalid {
                            cache_hit: true,
                            ..
                        }
                        | FrontendFileStatus::RoundtripFailed {
                            cache_hit: true,
                            ..
                        }
                )
                .then(|| file.clone())
            })
            .collect()
    };

    let first_run = collect_events_with_cache(&corpus, &cache_dir);
    let diag_files = files_with_diagnostics(&first_run);
    assert!(
        cache_hit_files(&first_run).is_empty(),
        "first validation against a fresh cache must be all misses"
    );

    let second_run = collect_events_with_cache(&corpus, &cache_dir);
    let mut completed = 0usize;
    for event in &second_run {
        if let FrontendEvent::FileComplete { file, status } = event {
            completed += 1;
            let hit = matches!(
                status,
                FrontendFileStatus::Valid { cache_hit: true }
                    | FrontendFileStatus::Invalid {
                        cache_hit: true,
                        ..
                    }
                    | FrontendFileStatus::RoundtripFailed {
                        cache_hit: true,
                        ..
                    }
            );
            if diag_files.contains(file) {
                assert!(
                    !hit,
                    "a file with diagnostics must re-validate (not be served from cache) \
                     so its warnings re-display: {file}"
                );
            } else {
                assert!(
                    hit,
                    "a clean (zero-diagnostic) file must be served from cache on re-run: {file}"
                );
            }
        }
    }
    assert!(completed > 0, "directory run should complete some files");
}

// Test concurrency src-tauri-validation-bridge-isolation-4: the immutable committed fixture is
// read-only; each replacement journey owns its source path and performs ordered edits before
// rereading.

// Test state src-tauri-validation-bridge-state-4: real source reads and one owned temporary source
// copy exercise revision admission and changed bytes. No CLAN application or Apple Event is
// required for coordinate resolution.

/// A displayed diagnostic cannot authorize coordinates against replacement bytes.
/// Guards: CLAN maps the authored malformed %mor finding on source line 7 to line 6 and
///   preserves its bare message. Shifted, same-length or missing replacement source
///   refuses navigation using the prior revision. Restoring the original bytes admits it.
/// Kind: journey
/// Not a type: The source revision and checked coordinates travel together. A later
///   filesystem read can supply different or missing bytes, and the CLAN line mapping
///   uses the physical headers of the current transcript.
/// State: [src-tauri-validation-bridge-state-4]
/// Concurrency: [src-tauri-validation-bridge-isolation-4]
#[test]
// Reason: the desktop protocol carries absolute host paths as the host spells them; the test spells them the same way.
#[allow(clippy::disallowed_methods)]
fn open_in_clan_refuses_source_changed_after_validation() {
    let fixture = workspace_root().join("spec/rules/E601/malformed-mor.cha");
    let original = std::fs::read_to_string(&fixture).unwrap();
    let temporary = tempfile::tempdir().unwrap();
    let path = temporary.path().join(fixture.file_name().unwrap());
    std::fs::write(&path, &original).unwrap();
    let diagnostic = collect_events(&path)
        .into_iter()
        .find_map(|event| {
            let FrontendEvent::Errors { diagnostics, .. } = event else {
                return None;
            };
            diagnostics.into_iter().next()
        })
        .expect("reference diagnostic");
    let context = serde_json::to_value(&diagnostic.source_context).unwrap();
    assert_eq!(context["kind"], "available");
    let location = &context["location"];
    let request = OpenInClanRequest {
        file: path.to_string_lossy().into_owned(),
        source_revision: serde_json::from_value(context["sourceRevision"].clone()).unwrap(),
        line: location["line"].as_i64().unwrap() as i32,
        col: location["column"].as_i64().unwrap() as i32,
        byte_offset: location["start"].as_u64().unwrap() as usize,
        msg: diagnostic.error.message,
    };
    let first = resolve_open_in_clan(request.clone()).expect("original revision is current");
    assert_eq!(first.line(), 6, "CLAN omits the authored @UTF8 line");
    assert_eq!(first.column(), 1);
    assert_eq!(first.message(), request.msg.as_str());
    std::fs::write(
        &path,
        format!("@Comment:\tchanged since validation\n{original}"),
    )
    .unwrap();
    assert!(matches!(
        resolve_open_in_clan(request.clone()),
        Err(chatter_desktop_lib::errors::ClanError::SourceChanged { .. })
    ));
    // A same-length edit is still different content; restoring the bytes is valid.
    std::fs::write(&path, original.replacen("@UTF8", "@utf8", 1)).unwrap();
    assert!(matches!(
        resolve_open_in_clan(request.clone()),
        Err(chatter_desktop_lib::errors::ClanError::SourceChanged { .. })
    ));
    std::fs::write(&path, &original).unwrap();
    assert!(resolve_open_in_clan(request.clone()).is_ok());
    std::fs::remove_file(&path).unwrap();
    assert!(matches!(
        resolve_open_in_clan(request),
        Err(chatter_desktop_lib::errors::ClanError::ReadSource { .. })
    ));
}

/// REGRESSION GUARD (2026-07-30): `ValidationState`'s cache must be keyed to
/// the PER-REQUEST active `RuleSelection`, not opened once at app
/// startup and reused regardless of what a later request asks for.
///
/// Before this fix, `ValidationState` held exactly one cache pool
/// (`RulesVersion::current()`, oblivious to `strict_linkers`) for the
/// app's whole lifetime, so a request with strict-linkers OFF could
/// poison the cache with a "Valid" verdict that a LATER request with
/// strict-linkers ON would then be served, even though E351
/// (self-completion linker `+,` with no preceding interrupted utterance)
/// only fires under strict mode. This is the same bug class
/// `RulesVersion::current_with_rule_selection` closed for the CLI's
/// `chatter validate` path (see `crates/talkbank-cache/src/rules_version.rs`);
/// this test is that fix's desktop-side counterpart.
///
/// Drives `ValidationState` exactly the way the `validate` Tauri command
/// does (`cache_for_config` then `validate_target_streaming_with_config`),
/// which is the highest boundary reachable in this crate without adding
/// Tauri's `test` feature and a mocked `AppHandle`/window (this crate has
/// no precedent for that anywhere; the actual `#[tauri::command] async fn
/// validate(...)` wrapper, with real event emission, is one level above
/// what this test reaches).
/// Guards: A lenient cached verdict cannot suppress strict linker invalidity
/// Kind: journey
/// Not a type: ValidationRun binds each immutable configuration to its admitted cache identity, and
///   CompletedRun retains completed native status accounting. The same canonical E351 source must
///   change outcome under strict rules through the real per-identity cache map.
/// State: [src-tauri-validation-bridge-state-3]
/// Concurrency: [src-tauri-validation-bridge-isolation-3]
#[test]
fn cache_does_not_leak_a_verdict_across_strict_linkers_toggle() {
    let cache_owner = tempfile::tempdir().expect("owned cache directory");
    let cache_dir = cache_owner.path().to_path_buf();

    // Self-completion linker (`+,`) with no preceding interrupted
    // utterance: valid under lenient rules, E351 under strict-linkers.
    // Same fixture `crates/chatter/tests/integration/integration_tests.rs`'s
    // `CHAT_WITH_SELF_COMPLETION_ORPHAN` uses for the CLI-level version of
    // this exact distinction.
    let fixture = cache_owner.path().join("orphan.cha");
    std::fs::copy(
        workspace_root().join("spec/rules/E351/a-self-completion-with-no-earlier-turn.cha"),
        &fixture,
    )
    .expect("canonical self-completion orphan");

    let state = ValidationState::new_at(cache_dir);

    let lenient = ValidationConfig::default();
    let strict = ValidationConfig {
        rules: talkbank_model::RuleSelection::new().with_strict_linkers(),
        ..ValidationConfig::default()
    };

    let run = |config: ValidationConfig| -> CompletedRun {
        let cache = state.cache_for_config(&config).expect("test cache opens");
        let (rx, _cancel_tx) =
            validate_target_streaming_with_config(fixture.clone(), &bound(config, cache))
                .expect("desktop validation should start");
        let mut events = Vec::new();
        while let Ok(event) = rx.recv() {
            events.push(event);
        }
        CompletedRun::admit(events)
    };

    let lenient_run = run(lenient);
    let lenient_summary = summarize(&lenient_run);
    assert_eq!(
        lenient_summary.valid_files, 1,
        "the self-completion orphan must be Valid WITHOUT strict-linkers: {:?}",
        lenient_summary.hard_errors_by_file
    );

    let strict_run = run(strict);
    let strict_summary = summarize(&strict_run);
    assert_eq!(
        strict_summary.invalid_files, 1,
        "the SAME file, now with strict-linkers ON, must be Invalid (E351): \
         a cached Valid verdict from the lenient run above must not be reused. \
         valid={} invalid={} errors={:?}",
        strict_summary.valid_files, strict_summary.invalid_files, strict_summary.errors_by_file
    );
}

// ============================================================================
// Starting a run from inside the async runtime
// ============================================================================

/// A validation run must start when the command is driven by an async runtime.
///
/// This is the boundary every other test in this file skips, as its own module
/// docs admit ("without the Tauri runtime"), and skipping it cost four weeks.
/// Tauri runs an `async fn` command ON its async runtime, so the real `validate`
/// command opens the cache from inside a runtime context. `CachePool` owns a
/// runtime of its own and blocks on it; nesting runtimes panics, the panic
/// unwound out of the command, the IPC promise never settled, and the app sat on
/// "Starting..." forever with no error to show. Introduced 2026-07-07 in
/// `5cea49bd`, shipped in v0.6.0 and v0.7.0, and invisible to every green test
/// because the CLI and these tests all run on plain threads.
///
/// The fix is confinement in `talkbank_cache::blocking`, so this is a regression
/// guard rather than the enforcement. It stays because it pins the CONTEXT (an
/// async caller), which no signature can express.
/// Guards: Native desktop validation opens cache emits events and finishes inside async caller
///   context
/// Kind: journey
/// Not a type: ValidationRun binds each immutable configuration to its admitted cache identity, and
///   CompletedRun retains completed native status accounting. Runtime nesting and actual event
///   delivery are properties of Tauri and the cache adapter that the cancellation double cannot
///   establish.
/// State: [src-tauri-validation-bridge-state-3]
/// Concurrency: [src-tauri-validation-bridge-isolation-3]
#[test]
// Reason: the desktop protocol carries absolute host paths as the host spells them; the test spells them the same way.
#[allow(clippy::disallowed_methods)]
fn a_run_starts_when_the_caller_is_driving_an_async_runtime() {
    let corpus = reference_corpus();

    let cache_owner = tempfile::tempdir().expect("owned async cache");
    let state = ValidationState::new_at(cache_owner.path().to_path_buf());

    let request = ValidateRequest {
        run_id: serde_json::from_value(serde_json::json!("async-start")).unwrap(),
        path: corpus.to_string_lossy().into_owned(),
        jobs: Some(std::num::NonZeroUsize::MIN),
        roundtrip: false,
        parser_kind: protocol::commands::ParserKindRequest::TreeSitter,
        strict_linkers: false,
    };
    let config = talkbank_transform::ValidationConfig::from(&request);

    // The load-bearing part: this mirrors what Tauri does to `validate`.
    let started = tauri::async_runtime::block_on(async {
        let cache = state.cache_for_config(&config).expect("test cache opens");
        chatter_desktop_lib::validation::validate_target_streaming_with_config(
            PathBuf::from(&request.path),
            &bound(config, cache),
        )
    });

    let (events, _cancel) = match started {
        Ok(pair) => pair,
        Err(error) => panic!(
            "starting a run from inside an async runtime must succeed, got: {error}\n\
             This is the desktop app's actual validate path."
        ),
    };

    // A started run is not enough: the frontend hangs on SILENCE, so the first
    // event has to actually arrive.
    let first = events.recv_timeout(std::time::Duration::from_secs(60));
    assert!(
        first.is_ok(),
        "a run started from an async caller must emit its first event; \
         silence here is exactly what the user saw"
    );

    let first = first.unwrap();
    assert!(matches!(first, FrontendEvent::Discovering));
    CompletedRun::admit(std::iter::once(first).chain(events.iter()).collect());
}

#[path = "validation_bridge/parser_identity.rs"]
mod parser_identity;
