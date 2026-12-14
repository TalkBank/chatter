//! Tests for this subsystem.
//!

use super::*;

// Test state diagnostic-sinks-local: raw diagnostics and synchronized collector and counter
// adapters are local; channel cases use their own sender and receiver pairs, including a
// deliberately closed receiver, and miette cases use the real in-memory formatter.

// Test concurrency diagnostic-sinks-owned: each collector and channel belongs to its test, senders
// close before draining, and no test sets global miette configuration.

// Test state error-pages-tracked: reads, never writes, the repository's tracked `docs/errors/`
// directory, located from this crate's manifest; no other file is touched.

// Test concurrency error-pages-read-only: concurrent tests may read the same tracked pages; none
// writes them.

/// Every diagnostic's link opens a page that exists.
/// Guards: For every live code, `documentation_url` is
///   `DOCUMENTATION_BASE` plus a path naming a tracked page under
///   `docs/errors/`, so no diagnostic prints a dead link.
/// Kind: contract
/// Not a type: The URL is text served by an outside host from files in the
///   repository; whether a page exists for each code is a fact about tracked
///   files, which no Rust type can see. Moving or deleting `docs/errors/`
///   without moving the base is the drift this catches. (It replaced three
///   tests that only restated the URL string, which had pointed at a host
///   answering 404.)
/// State: [error-pages-tracked]
/// Concurrency: [error-pages-read-only]
#[test]
fn every_documentation_url_names_a_tracked_error_page() -> Result<(), String> {
    let pages = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/errors");
    let repository_base = concat!(
        env!("CARGO_PKG_REPOSITORY"),
        "/blob/v",
        env!("CARGO_PKG_VERSION"),
        "/"
    );
    for code in ErrorCode::iter() {
        let url = code.documentation_url();
        let page = url
            .strip_prefix(ErrorCode::DOCUMENTATION_BASE)
            .ok_or_else(|| format!("{code}: {url} is not under the documentation base"))?;
        let path = ErrorCode::DOCUMENTATION_BASE
            .strip_prefix(repository_base)
            .ok_or_else(|| "the documentation base is not a repository path".to_owned())?;
        if path != "docs/errors/" {
            return Err(format!(
                "the documentation base names {path}, not docs/errors/"
            ));
        }
        if !pages.join(page).is_file() {
            return Err(format!(
                "{code} links to {url}, but docs/errors/{page} does not exist"
            ));
        }
    }
    Ok(())
}

/// Tests error json serialization.
/// Guards: Error JSON retains the code, message and suggestion fields, writes the derived
///   severity, and reading ignores a stored severity in favor of the code's.
/// Kind: wire
/// Not a type: The serializer must preserve these actual bytes and keys.
/// State: [diagnostic-sinks-local]
/// Concurrency: [diagnostic-sinks-owned]
#[test]
fn test_error_json_serialization() -> Result<(), String> {
    let error = ParseError::new(
        ErrorCode::InternalError,
        DiagnosticLocation::from_offsets(0, 4),
        "Invalid speaker name",
    )
    .with_suggestion("Use only ASCII characters in speaker names");

    let json = serde_json::to_string_pretty(&error)
        .map_err(|err| format!("Failed to serialize ParseError: {err}"))?;
    assert!(json.contains("E001"));
    assert!(json.contains(r#""severity": "error""#), "{json}");
    assert!(json.contains("Invalid speaker name"));
    assert!(json.contains("suggestion"));
    // Reading ignores a stored severity and derives it from the code again.
    let stale = json.replace(r#""severity": "error""#, r#""severity": "warning""#);
    let read: ParseError =
        serde_json::from_str(&stale).map_err(|err| format!("Failed to read ParseError: {err}"))?;
    assert_eq!(read, error);
    assert_eq!(read.severity(), Severity::Error);
    Ok(())
}

// =========================================================================
// ErrorSink Tests
// =========================================================================

/// Builds test error.
///
/// Takes the VARIANT, not a code string. The `&str` form let a caller name a
/// code that does not exist and get `UnknownError` without a word said, which
/// is the same silent coercion that hid three live checks in `alignment/mor.rs`.
fn make_test_error(code: ErrorCode) -> ParseError {
    ParseError::new(
        code,
        DiagnosticLocation::from_offsets(0, 4),
        format!("Test error {code}"),
    )
}

/// Tests parse tracker counting for errors and warnings.
/// Guards: The real tracker counts error and warning reports independently.
/// Kind: contract
/// Not a type: Atomic storage cannot establish the adapter's severity routing.
/// State: [diagnostic-sinks-local]
/// Concurrency: [diagnostic-sinks-owned]
#[test]
fn test_parse_tracker_counts_severities() {
    let tracker = ParseTracker::new();
    assert!(!tracker.has_error());

    tracker.report(make_test_error(ErrorCode::InternalError));
    tracker.report(ParseError::new(
        ErrorCode::MediaFilenameCaseDiffers,
        DiagnosticLocation::from_offsets(0, 4),
        "Warning",
    ));

    assert_eq!(tracker.error_count(), 1);
    assert_eq!(tracker.warning_count(), 1);
    assert!(tracker.has_error());
}

/// Tests the canonical in-memory error collector.
/// Guards: A local collector retains ordered E001/E002 delivery through consumption.
/// Kind: contract
/// Not a type: The real `ErrorSink` adapter must preserve emitted values and their
///   order.
/// State: [diagnostic-sinks-local]
/// Concurrency: [diagnostic-sinks-owned]
#[test]
fn test_error_collector_basic() {
    let sink = ErrorCollector::new();
    assert!(sink.is_empty());
    assert_eq!(sink.len(), 0);

    sink.report(make_test_error(ErrorCode::InternalError));
    assert!(!sink.is_empty());
    assert_eq!(sink.len(), 1);

    sink.report(make_test_error(ErrorCode::TestError));
    assert_eq!(sink.len(), 2);

    let errors = sink.into_vec();
    assert_eq!(errors.len(), 2);
    assert_eq!(errors[0].code.as_str(), "E001");
    assert_eq!(errors[1].code.as_str(), "E002");
}

/// Tests collector severity inspection.
/// Guards: Warning-only delivery stays nonblocking until an error is reported.
/// Kind: policy
/// Not a type: Severity-based blocking remains a policy over observed reports.
/// State: [diagnostic-sinks-local]
/// Concurrency: [diagnostic-sinks-owned]
#[test]
fn test_error_collector_has_errors() {
    let sink = ErrorCollector::new();
    assert!(!sink.has_errors());

    // Add a warning
    sink.report(ParseError::new(
        ErrorCode::MediaFilenameCaseDiffers,
        DiagnosticLocation::from_offsets(0, 4),
        "Warning",
    ));
    assert!(!sink.has_errors());

    // Add an error
    sink.report(make_test_error(ErrorCode::InternalError));
    assert!(sink.has_errors());
}

/// Tests collector batch reporting.
/// Guards: Batch reporting retains all three emitted findings.
/// Kind: contract
/// Not a type: The trait adapter must actually deliver each supplied value.
/// State: [diagnostic-sinks-local]
/// Concurrency: [diagnostic-sinks-owned]
#[test]
fn test_error_collector_report_all() {
    let sink = ErrorCollector::new();
    let errors = vec![
        make_test_error(ErrorCode::InternalError),
        make_test_error(ErrorCode::TestError),
        make_test_error(ErrorCode::EmptyString),
    ];

    sink.report_all(errors);
    assert_eq!(sink.len(), 3);
}

/// Tests collector cloning without consuming stored diagnostics.
/// Guards: An observed copy remains independent while later reports extend the collector.
/// Kind: contract
/// Not a type: The real mutable sink can change after its earlier snapshot.
/// State: [diagnostic-sinks-local]
/// Concurrency: [diagnostic-sinks-owned]
#[test]
fn test_error_collector_to_vec() {
    let sink = ErrorCollector::new();
    sink.report(make_test_error(ErrorCode::InternalError));

    // to_vec doesn't consume the sink
    let errors1 = sink.to_vec();
    assert_eq!(errors1.len(), 1);

    // Can still use the sink
    sink.report(make_test_error(ErrorCode::TestError));
    let errors2 = sink.to_vec();
    assert_eq!(errors2.len(), 2);
}

/// Tests channel error sink.
#[cfg(feature = "channels")]
/// Guards: A channel delivers both diagnostic codes in order before sender closure.
/// Kind: contract
/// Not a type: Receiver delivery is an external effect beyond payload ownership.
/// State: [diagnostic-sinks-local]
/// Concurrency: [diagnostic-sinks-owned]
#[test]
fn test_channel_error_sink() {
    let (tx, rx) = crossbeam_channel::bounded(10);
    let sink = ChannelErrorSink::new(tx);

    sink.report(make_test_error(ErrorCode::InternalError));
    sink.report(make_test_error(ErrorCode::TestError));
    drop(sink); // Close the sender

    let mut received = Vec::new();
    while let Ok(error) = rx.recv() {
        received.push(error);
    }

    assert_eq!(received.len(), 2);
    assert_eq!(received[0].code.as_str(), "E001");
    assert_eq!(received[1].code.as_str(), "E002");
}

/// Tests channel error sink handles closed receiver.
#[cfg(feature = "channels")]
/// Guards: Reporting to a dropped receiver completes without panic.
/// Kind: contract
/// Not a type: The receiver can disappear dynamically after sender construction.
/// State: [diagnostic-sinks-local]
/// Concurrency: [diagnostic-sinks-owned]
#[test]
fn test_channel_error_sink_handles_closed_receiver() {
    let (tx, rx) = crossbeam_channel::bounded(10);
    let sink = ChannelErrorSink::new(tx);

    drop(rx); // Close the receiver

    // Should not panic, just silently ignore
    sink.report(make_test_error(ErrorCode::InternalError));
}

/// Tests error sink reference impl.
/// Guards: Dynamic `ErrorSink` reference dispatch reaches its actual collector.
/// Kind: contract
/// Not a type: Trait-object dispatch still requires the correct forwarding
///   effect.
/// State: [diagnostic-sinks-local]
/// Concurrency: [diagnostic-sinks-owned]
#[test]
fn test_error_sink_reference_impl() {
    let sink = ErrorCollector::new();
    let sink_ref: &dyn ErrorSink = &sink;

    sink_ref.report(make_test_error(ErrorCode::InternalError));
    assert_eq!(sink.len(), 1);
}

/// Tests miette output uses source line numbers.
/// Guards: Miette reports the finding on the source's third line.
/// Kind: transcript
/// Not a type: The real report formatter must consume the supplied source offset
///   correctly.
/// State: [diagnostic-sinks-local]
/// Concurrency: [diagnostic-sinks-owned]
#[test]
fn test_miette_output_uses_source_line() -> Result<(), String> {
    let source = "alpha\nbeta\ngamma error\ndelta\n";
    let error_start = source
        .find("error")
        .ok_or_else(|| "Expected 'error' in source".to_string())?;
    let error_end = error_start + "error".len();

    let errors = vec![ParseError::new(
        ErrorCode::UnknownError,
        DiagnosticLocation::from_offsets(error_start, error_end),
        "Test error".to_string(),
    )];

    let errors: Vec<_> =
        enhance_errors_with_source(&errors, source, crate::SourceName::new("sample.cha")).collect();

    let output = format!("{:?}", miette::Report::new(errors[0].clone()));
    assert!(
        output.contains("sample.cha:3:") || output.contains("line 3"),
        "Miette output should reference line 3, got:\n{output}"
    );

    assert!(
        !(output.contains("sample.cha:1:") || output.contains("line 1")),
        "Miette output incorrectly references line 1 instead of line 3:\n{output}"
    );
    Ok(())
}
