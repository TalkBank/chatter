//! Unit tests for the audit reporter boundary.

use std::fs;

use serde_json::Value;
use talkbank_model::{DiagnosticLocation, ErrorCode, ParseError, PositionedDiagnostics};

use super::{AuditDestination, AuditReporter, tally::SeverityCounts};

// Test concurrency validate-audit-reporter-isolation: unbounded local policy queues need no
// threads. Real workers are joined before observations and unique temporary directories
// isolate publication. Atomic writer counters are shared solely with the typed effect double.

// Test state validate-audit-reporter-state: warning and failure matrices use Vec and
// RefusingWriter over in-memory channels. Three focused publication/drop/abort contracts own
// real temporary reports and worker threads. The panic contract owns one intentionally failing
// worker.

/// Sequential reports should produce matching JSONL output and summary stats.
/// Guards: Completed native writer publishes exact JSONL and aggregate statistics
/// Kind: journey
/// Not a type: RunningAudit consumes its worker join into FinishedAudit, whose pending
///   publication remains separate from run completion. AuditOutput withdraws the writer
///   permanently after its first failure. Existing generic Write is the effect seam. Vec and a
///   typed RefusingWriter now exercise policy without filesystem state, while focused native
///   publication and worker journeys retain real effects. Actual channel ordering, worker join,
///   buffered flush and staged report publication must retain ordered wire records with
///   exact severity and coordinates. A repeated code on one file contributes
///   two findings and one file to its tally, even with an intervening warning.
/// State: [validate-audit-reporter-state]
/// Concurrency: [validate-audit-reporter-isolation]
#[test]
fn finish_returns_stats_and_jsonl_output() {
    let temp_dir = tempfile::tempdir().expect("tempdir should be created");
    let output_path = temp_dir.path().join("audit.jsonl");
    let destination = AuditDestination::admit(
        &output_path,
        &talkbank_transform::paths::expand_transcript_arguments(&[]),
    )
    .expect("separate report destination");
    let (reporter, handle) =
        AuditReporter::new(destination).expect("audit reporter should be created");

    handle.report_file_results(
        "one.cha".into(),
        placed(vec![test_error("first error", 2, 4)]),
    );
    handle.report_file_results(
        "two.cha".into(),
        placed(vec![
            test_error("second error", 5, 1),
            test_diagnostic(ErrorCode::UnresolvedOverlapStart, "a warning", 6, 1),
            test_error("third error", 8, 3),
        ]),
    );

    let stats = reporter
        .finish()
        .expect("audit reporter should finish cleanly")
        .publish()
        .expect("publish completed report");
    let output = fs::read_to_string(&output_path).expect("audit output should be readable");
    let lines: Vec<Value> = output
        .lines()
        .map(|line| serde_json::from_str(line).expect("line should be valid JSON"))
        .collect();

    assert_eq!(
        stats.0.diagnostics,
        SeverityCounts {
            errors: 3,
            warnings: 1
        }
    );
    let errors = &stats.0.by_code[&ErrorCode::TestError];
    assert_eq!(errors.diagnostics.errors, 3);
    assert_eq!(errors.files, 2);
    let warnings = &stats.0.by_code[&ErrorCode::UnresolvedOverlapStart];
    assert_eq!(warnings.files, 1);

    let [first, second, warning, last] = lines.as_slice() else {
        panic!("expected three errors and one warning, got {lines:?}");
    };
    assert_eq!(first["file"], "one.cha");
    assert_eq!(first["severity"], "Error");
    assert_eq!(second["message"], "second error");
    assert_eq!(warning["severity"], "Warning");
    assert_eq!(last["line"], 8);
    assert_eq!(last["column"], 3);
}

/// A refused write withdraws the writer, drains pending commands and returns
/// the original failure. The shared Write seam makes its exact call sequence observable.
/// Guards: First write failure withdraws the writer and drains pending commands
/// Kind: contract
/// Not a type: RunningAudit consumes its worker join into FinishedAudit, whose pending
///   publication remains separate from run completion. AuditOutput withdraws the writer
///   permanently after its first failure. Existing generic Write is the effect seam. Vec and a
///   typed RefusingWriter now exercise policy without filesystem state, while focused native
///   publication and worker journeys retain real effects. RefusingWriter returns
///   PermissionDenied on its first actual write call. The loop must return that exact error,
///   make one write and zero flush attempts and consume the queue through Shutdown. Filesystem
///   behavior is covered by the native flush-failure contract.
/// State: [validate-audit-reporter-state]
/// Concurrency: [validate-audit-reporter-isolation]
#[test]
fn a_refused_write_is_the_writers_result() {
    use std::cell::Cell;
    use std::io::{Error, ErrorKind, Write};
    use std::rc::Rc;
    #[derive(Default)]
    struct WriterCalls {
        writes: Cell<usize>,
        flushes: Cell<usize>,
    }
    struct RefusingWriter(Rc<WriterCalls>);
    impl Write for RefusingWriter {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            self.0.writes.set(self.0.writes.get() + 1);
            Err(Error::new(
                ErrorKind::PermissionDenied,
                "scripted refused record",
            ))
        }
        fn flush(&mut self) -> std::io::Result<()> {
            self.0.flushes.set(self.0.flushes.get() + 1);
            Ok(())
        }
    }
    let calls = Rc::new(WriterCalls::default());
    let writer = RefusingWriter(Rc::clone(&calls));
    let (sender, receiver) = crossbeam_channel::unbounded();
    let drained = receiver.clone();
    sender
        .send(super::AuditCommand::File(super::AuditFile {
            path: "one.cha".into(),
            diagnostics: placed(vec![test_error("first", 1, 1), test_error("later", 2, 1)]),
        }))
        .unwrap();
    sender
        .send(super::AuditCommand::File(super::AuditFile {
            path: "two.cha".into(),
            diagnostics: placed(vec![test_error("next file", 1, 1)]),
        }))
        .unwrap();
    sender.send(super::AuditCommand::Shutdown).unwrap();
    let error = super::run_audit_writer(writer, receiver).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::PermissionDenied);
    assert_eq!(calls.writes.get(), 1);
    assert_eq!(calls.flushes.get(), 0);
    assert!(
        drained.is_empty(),
        "failure must still drain through shutdown"
    );
}

/// Guards: Dropping the live reporter joins and discards staged records
/// Kind: contract
/// Not a type: RunningAudit consumes its worker join into FinishedAudit, whose pending
///   publication remains separate from run completion. AuditOutput withdraws the writer
///   permanently after its first failure. Existing generic Write is the effect seam. Vec and a
///   typed RefusingWriter now exercise policy without filesystem state, while focused native
///   publication and worker journeys retain real effects. Actual thread shutdown and RAII
///   staged-file cleanup must leave the requested report absent despite queued diagnostics.
///   Compile-time consuming finish cannot model callers abandoning the live owner.
/// State: [validate-audit-reporter-state]
/// Concurrency: [validate-audit-reporter-isolation]
#[test]
fn drop_joins_without_publishing_pending_records() {
    let temp_dir = tempfile::tempdir().expect("temporary report directory");
    let output_path = temp_dir.path().join("audit.jsonl");
    let destination = AuditDestination::admit(
        &output_path,
        &talkbank_transform::paths::expand_transcript_arguments(&[]),
    )
    .expect("separate destination");
    let (reporter, handle) = AuditReporter::new(destination).expect("writer");
    handle.report_file_results("one.cha".into(), placed(vec![test_error("pending", 1, 1)]));
    drop(reporter);
    assert!(
        !output_path.exists(),
        "abandoned report must stay unpublished"
    );
}

/// Guards: An aborted run yields neither a published report nor a run summary
/// Kind: journey
/// Not a type: RunningAudit consumes its worker join into FinishedAudit, whose pending
///   publication remains separate from run completion. AuditOutput withdraws the writer
///   permanently after its first failure. Existing generic Write is the effect seam. Vec and a
///   typed RefusingWriter now exercise policy without filesystem state, while focused native
///   publication and worker journeys retain real effects. A real flushed worker result must
///   preserve old report bytes before and after RunEnding::Aborted and leave one final
///   directory entry. The consuming publication owner cannot determine the external run
///   outcome.
/// State: [validate-audit-reporter-state]
/// Concurrency: [validate-audit-reporter-isolation]
#[test]
fn aborted_run_discards_even_successfully_flushed_records() {
    use talkbank_transform::validation_runner::{AbortReason, RunEnding};
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("audit.jsonl");
    fs::write(&path, "retained report").unwrap();
    let destination = AuditDestination::admit(
        &path,
        &talkbank_transform::paths::expand_transcript_arguments(&[]),
    )
    .unwrap();
    let (reporter, handle) = AuditReporter::new(destination).unwrap();
    handle.report_file_results("one.cha".into(), placed(vec![test_error("pending", 1, 1)]));
    let finished = reporter.finish().unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "retained report");
    let result = finished
        .conclude(&RunEnding::Aborted(AbortReason::NoEnding))
        .unwrap();
    assert!(matches!(result, super::AuditCompletion::Withheld(None)));
    assert_eq!(fs::read_to_string(&path).unwrap(), "retained report");
    assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
}

/// Guards: Actual writer panic propagates through consuming completion
/// Kind: contract
/// Not a type: RunningAudit consumes its worker join into FinishedAudit, whose pending
///   publication remains separate from run completion. AuditOutput withdraws the writer
///   permanently after its first failure. Existing generic Write is the effect seam. Vec and a
///   typed RefusingWriter now exercise policy without filesystem state, while focused native
///   publication and worker journeys retain real effects. A genuinely panicking thread must
///   make the join return the named I/O failure instead of admitting FinishedAudit. Worker
///   panic is a real runtime effect outside the successful state graph.
/// State: [validate-audit-reporter-state]
/// Concurrency: [validate-audit-reporter-isolation]
#[test]
fn panicked_worker_cannot_supply_success_statistics() {
    let (shutdown, receiver) = crossbeam_channel::bounded(1);
    let worker = std::thread::spawn(move || {
        drop(receiver);
        panic!("injected audit worker failure");
    });
    let reporter = AuditReporter {
        running: Some(super::RunningAudit { shutdown, worker }),
    };
    let error = reporter
        .finish()
        .err()
        .expect("worker failure is not empty success");
    assert_eq!(error.to_string(), "audit writer thread panicked");
}

/// Ten lines of ten letters: the text the test errors are placed in.
const TEST_SOURCE: &str = "abcdefghij\nabcdefghij\nabcdefghij\nabcdefghij\nabcdefghij\n\
                           abcdefghij\nabcdefghij\nabcdefghij\nabcdefghij\nabcdefghij\n";

/// A test error whose span starts at 1-based `line` and `column` of
/// [`TEST_SOURCE`], so projecting it gives exactly that position.
fn test_error(message: &str, line: usize, column: usize) -> ParseError {
    test_diagnostic(ErrorCode::TestError, message, line, column)
}

/// Like [`test_error`], with a chosen code: its kind decides the severity.
fn test_diagnostic(code: ErrorCode, message: &str, line: usize, column: usize) -> ParseError {
    let start = (line - 1) * 11 + (column - 1);
    ParseError::new(
        code,
        DiagnosticLocation::from(talkbank_model::Span::new(start, start + 1)),
        Option::<talkbank_model::ErrorContext>::None,
        message,
    )
}

/// The errors placed in [`TEST_SOURCE`], as a file's findings arrive.
fn placed(errors: Vec<ParseError>) -> PositionedDiagnostics {
    PositionedDiagnostics::project(errors, TEST_SOURCE)
}
