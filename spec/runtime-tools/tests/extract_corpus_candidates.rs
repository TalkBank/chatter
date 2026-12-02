//! Candidate reports must not hide selected-input I/O failures.
use anyhow::{Context, Result};
use std::path::Path;
use std::process::{Command, Output};
use tempfile::TempDir;

#[derive(Clone, Copy)]
enum Validation {
    Required,
    Skipped,
}

fn extract(
    input: &Path,
    output: Option<&Path>,
    cap: Option<usize>,
    validation: Validation,
) -> Result<Output> {
    let root = talkbank_repo::root().context("resolve the Chatter test checkout")?;
    let mut command = Command::new(env!("CARGO_BIN_EXE_extract_corpus_candidates"));
    command
        .arg("--data-dir")
        .arg(input)
        .args(["--languages", "eng", "--json", "--node-types"])
        .arg(root.as_path().join("grammar/src/node-types.json"));
    if let Some(path) = output {
        command.arg("--output").arg(path);
    }
    if let Some(limit) = cap {
        command.arg("--max-files").arg(limit.to_string());
    }
    if let Validation::Skipped = validation {
        command.args(["--require-rust-validation", "false"]);
    }
    Ok(command.output()?)
}

// Test concurrency runtime-tools-extract-corpus-candidates-isolation: unique roots and children;
// all child results are awaited.

// Test state runtime-tools-extract-corpus-candidates-state: per-test owned temporary trees, actual
// extractor children and committed grammar/reference inputs establish native I/O behavior.

/// Guards: selected invalid UTF-8 refuses stdout and preserves an existing report
/// Kind: journey
/// Not a type: The command selection retains selected inputs and only publishes a completed
///   candidate report; temporary directory ownership keeps actual effect evidence scoped. Actual
///   selected file bytes must fail before native output publication.
/// State: [runtime-tools-extract-corpus-candidates-state]
/// Concurrency: [runtime-tools-extract-corpus-candidates-isolation]
#[test]
fn selected_read_failure_refuses_stdout_and_preserves_report() -> anyhow::Result<()> {
    let dir = TempDir::new()?;
    let input = dir.path().join("inputs");
    std::fs::create_dir(&input)?;
    // An encoding fault at the filesystem boundary, not an authored CHAT case.
    let bad = input.join("unreadable.cha");
    std::fs::write(&bad, [0xff])?;
    let report = dir.path().join("report.json");
    std::fs::write(&report, b"retained report")?;
    for destination in [None, Some(report.as_path())] {
        let result = extract(&input, destination, None, Validation::Required)?;
        assert!(!result.status.success(), "{result:?}");
        assert!(result.stdout.is_empty());
        assert!(String::from_utf8_lossy(&result.stderr).contains("unreadable.cha"));
        assert_eq!(std::fs::read(&report)?, b"retained report");
    }
    Ok(())
}

/// Guards: missing input refuses without creating an output parent
/// Kind: journey
/// Not a type: The command selection retains selected inputs and only publishes a completed
///   candidate report; temporary directory ownership keeps actual effect evidence scoped.
///   Filesystem absence must stop directory/report publication.
/// State: [runtime-tools-extract-corpus-candidates-state]
/// Concurrency: [runtime-tools-extract-corpus-candidates-isolation]
#[test]
fn missing_input_does_not_create_output() -> anyhow::Result<()> {
    let dir = TempDir::new()?;
    let output_directory = dir.path().join("new");
    let report = output_directory.join("report.json");
    let result = extract(
        &dir.path().join("missing"),
        Some(&report),
        None,
        Validation::Required,
    )?;
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    assert!(!output_directory.exists());
    Ok(())
}

/// Guards: zero selection cap succeeds without reading an invalid unselected file
/// Kind: journey
/// Not a type: The command selection retains selected inputs and only publishes a completed
///   candidate report; temporary directory ownership keeps actual effect evidence scoped. Selection
///   policy must precede actual file decoding effects.
/// State: [runtime-tools-extract-corpus-candidates-state]
/// Concurrency: [runtime-tools-extract-corpus-candidates-isolation]
#[test]
fn explicit_zero_cap_does_not_read_unselected_files() -> anyhow::Result<()> {
    let dir = TempDir::new()?;
    std::fs::write(dir.path().join("unreadable.cha"), [0xff])?;
    let result = extract(dir.path(), None, Some(0), Validation::Required)?;
    assert!(result.status.success(), "{result:?}");
    let report: serde_json::Value = serde_json::from_slice(&result.stdout)?;
    assert_eq!(report["eng"], serde_json::json!([]));
    Ok(())
}

/// Guards: The candidate report identifies its source and distinguishes successful validation
///   from a skipped run. Enabled validation excludes a documented undeclared speaker.
/// Kind: journey
/// Not a type: CandidateReview owns the syntax and model facts from one parse and records
///   validation as optional. The real CLI must honor both options and serialize their difference
///   while keeping the selected path. The authored transcript and its one-speaker mutation
///   exercise the actual parser and validator.
/// State: [runtime-tools-extract-corpus-candidates-state]
/// Concurrency: [runtime-tools-extract-corpus-candidates-isolation]
#[test]
// Reason: the report carries host paths as the host spells them; the test spells its own the same way.
#[allow(clippy::disallowed_methods)]
fn candidate_output_distinguishes_completed_and_skipped_validation() -> Result<()> {
    let dir = TempDir::new()?;
    let control = dir.path().join("valid.cha");
    let undeclared = dir.path().join("undeclared.cha");
    let source = include_str!("../../../corpus/reference/content/terminators-standard.cha");
    std::fs::write(&control, source)?;
    let invalid = source.replacen("*CHI:", "*XYZ:", 1);
    assert_ne!(invalid, source, "control must contain a CHI tier");
    std::fs::write(&undeclared, invalid)?;

    let result = extract(dir.path(), None, None, Validation::Required)?;
    assert!(result.status.success(), "{result:?}");
    let report: serde_json::Value = serde_json::from_slice(&result.stdout)?;
    assert_eq!(report["eng"][0]["path"], control.to_string_lossy().as_ref());
    assert_eq!(report["eng"][0]["rust_validation_errors"], 0);
    assert_eq!(report["eng"].as_array().map(Vec::len), Some(1));

    let result = extract(dir.path(), None, None, Validation::Skipped)?;
    assert!(result.status.success(), "{result:?}");
    let report: serde_json::Value = serde_json::from_slice(&result.stdout)?;
    let candidates = report["eng"].as_array().context("English candidate list")?;
    let candidate = candidates
        .iter()
        .find(|candidate| candidate["path"] == undeclared.to_string_lossy().as_ref())
        .context("skipped validation must keep the undeclared speaker")?;
    assert_eq!(candidate["rust_parse_errors"], 0);
    assert_eq!(
        candidate.get("rust_validation_errors"),
        Some(&serde_json::Value::Null)
    );
    Ok(())
}
