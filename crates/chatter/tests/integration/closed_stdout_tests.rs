//! A consumer that closes standard output (`chatter ... | head`) ends the
//! command with exit status 1, the status `validate --format json` gives,
//! never a panic (exit 101) and never a success: a failed run must not exit
//! 0 because its summary had nowhere to go. Every text writer shares one
//! route, so each surface here is one sample of it.

use std::process::{Output, Stdio};

/// Run chatter in the reference fixture with a standard output whose only
/// reader is closed before the program starts (see `common::closed_stdout`).
fn run_with_closed_stdout(args: &[&str]) -> Output {
    let harness = crate::common::CliHarness::new().expect("isolated CLI");
    let mut command = harness.streaming_command();
    command
        .args(args)
        .current_dir(crate::common::reference_fixture(""))
        .stdin(Stdio::null())
        .stderr(Stdio::piped());
    crate::common::closed_stdout::attach(&mut command)
        .output()
        .expect("chatter ends")
}

// Test state chatter-closed-stdout-tests-state: each invocation owns a CliHarness and private
// filesystem population for actual input and cache effects. Child-only environment and cwd prevent
// process-global mutation. Native stdout stderr exit and file bytes are the measured effects. The
// shared descriptor helper creates and closes the pipe reader inside the child to prevent
// descriptor leaks into concurrent children. Sidecar cases own separate staged-file destinations.

/// Guards: Every text-writing surface returns status one when its actual stdout is closed
/// Kind: contract
/// Not a type: CliHarness owns isolated child-only home and cache roots. Public argument parsing
///   and source admission establish typed command and transcript capabilities. Native outcomes must
///   still be observed at the actual filesystem process descriptor or OS boundary. The shared
///   writer doubles cover failure propagation internally. Eleven actual command paths must map a
///   real closed descriptor to the process status and suppress panic or secondary write-error
///   messages.
/// State: [chatter-closed-stdout-tests-state]
/// Concurrency: [cli-harness-children]
#[test]
fn a_closed_stdout_ends_every_text_writer_with_status_one() {
    for args in [
        &["schema"][..],
        &["--help"],
        &["--version"],
        &["commands", "list", "--format", "json"],
        &["checks", "list"],
        &["cache", "stats"],
        &["new"],
        &["format", "corpus/reference/core/basic-conversation.cha"],
        &["validate", "corpus/reference/core", "--tui-mode", "disable"],
        &[
            "inspect",
            "alignment",
            "corpus/reference/core/basic-conversation.cha",
        ],
        &["validate", "corpus/reference/core", "--format", "json"],
    ] {
        let output = run_with_closed_stdout(args);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{args:?}: {stderr}");
        assert!(!stderr.contains("panicked"), "{args:?}: {stderr}");
        assert!(!stderr.contains("cannot write"), "{args:?}: {stderr}");
    }
}

/// A broken summary stream must drop the audit's staged writer, preserving an
/// existing destination and removing the newly allocated temporary file.
/// Guards: A closed summary stream drops staging and preserves an existing audit report
/// Kind: journey
/// Not a type: CliHarness owns isolated child-only home and cache roots. Public argument parsing
///   and source admission establish typed command and transcript capabilities. Native outcomes must
///   still be observed at the actual filesystem process descriptor or OS boundary. Actual child
///   descriptor failure must leave exact destination bytes and remove the temporary audit stage.
///   Pure publication doubles cannot certify native cleanup wiring.
/// State: [chatter-closed-stdout-tests-state]
/// Concurrency: [cli-harness-children]
#[test]
fn closed_stdout_discards_the_unpublished_audit_stage() {
    let scratch = tempfile::tempdir().unwrap();
    let report = scratch.path().join("audit.jsonl");
    std::fs::write(&report, "retained report\n").unwrap();
    let output = run_with_closed_stdout(&[
        "validate",
        "corpus/reference/core/basic-conversation.cha",
        "--audit",
        report.to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(
        std::fs::read_to_string(&report).unwrap(),
        "retained report\n"
    );
    let entries: Vec<_> = std::fs::read_dir(scratch.path())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(entries, vec![report], "no abandoned audit staging file");
}

/// Publishing the transcript on stdout must complete before a sidecar can be
/// written. An existing summary remains byte-for-byte intact on a closed pipe.
/// Guards: Failed transcript stdout prevents later summary publication
/// Kind: journey
/// Not a type: CliHarness owns isolated child-only home and cache roots. Public argument parsing
///   and source admission establish typed command and transcript capabilities. Native outcomes must
///   still be observed at the actual filesystem process descriptor or OS boundary. The actual
///   rediarization command reads external turn JSON then encounters a closed stdout. The existing
///   native summary file must retain its exact prior bytes.
/// State: [chatter-closed-stdout-tests-state]
/// Concurrency: [cli-harness-children]
#[test]
fn closed_stdout_prevents_later_rediarization_sidecar_writes() {
    let scratch = tempfile::tempdir().unwrap();
    let turns = scratch.path().join("turns.json");
    let summary = scratch.path().join("summary.json");
    std::fs::write(
        &turns,
        r#"{"turns":[{"track":"PAR0","start_ms":0,"end_ms":6000000}]}"#,
    )
    .unwrap();
    std::fs::write(&summary, "retained summary\n").unwrap();
    let output = run_with_closed_stdout(&[
        "experimental",
        "speakers",
        "rediarize",
        "corpus/reference/content/media-bullets.cha",
        "--turns",
        turns.to_str().unwrap(),
        "--summary-json",
        summary.to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(
        std::fs::read_to_string(summary).unwrap(),
        "retained summary\n"
    );
    assert!(
        !String::from_utf8_lossy(&output.stderr).contains("Error"),
        "{output:?}"
    );
}
