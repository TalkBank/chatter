//! Linker anomaly reports share the audit output lifecycle, not a validity verdict.

use std::path::{Path, PathBuf};

fn fixture() -> PathBuf {
    talkbank_repo::root()
        .expect("runtime chatter checkout")
        .join("corpus/reference/edge-cases/linker-patterns.cha")
}

fn audit(input: &Path, report: &Path) -> std::process::Output {
    crate::common::chatter_cmd()
        .args(["inspect", "linkers"])
        .arg(input)
        .arg("--anomalies")
        .arg(report)
        .output()
        .unwrap()
}

// Test concurrency chatter-linker-audit-tests-isolation: isolated paths and child environments
// with awaited outputs.

// Test state chatter-linker-audit-tests-state: per-test temporary output/source alias and
// immutable linker fixture; real CLI children establish report publication.

/// Guards: input/report alias refuses preserving bytes and omitting success message
/// Kind: contract
/// Not a type: The audit lifecycle binds completed anomaly observations to no-clobber publication;
///   an anomaly report is not a validity certificate. Actual source/destination identity remains a
///   native effect boundary.
/// State: [chatter-linker-audit-tests-state]
/// Concurrency: [chatter-linker-audit-tests-isolation]
#[test]
fn linker_audit_refuses_existing_input_alias() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("source.cha");
    std::fs::copy(fixture(), &input).unwrap();
    let original = std::fs::read(&input).unwrap();
    let output = audit(&input, &input);
    assert!(!output.status.success());
    assert_eq!(std::fs::read(&input).unwrap(), original);
    assert!(!String::from_utf8_lossy(&output.stderr).contains("Anomalies written:"));
}

/// Guards: missing source never publishes an empty anomaly report
/// Kind: contract
/// Not a type: The audit lifecycle binds completed anomaly observations to no-clobber publication;
///   an anomaly report is not a validity certificate. Filesystem discovery failure must stop report
///   publication.
/// State: [chatter-linker-audit-tests-state]
/// Concurrency: [chatter-linker-audit-tests-isolation]
#[test]
fn linker_audit_failed_discovery_leaves_destination_absent() {
    let dir = tempfile::tempdir().unwrap();
    let report = dir.path().join("report.jsonl");
    let output = audit(&dir.path().join("missing.cha"), &report);
    assert!(!output.status.success());
    assert!(!report.exists());
}

/// Guards: two canonical linker anomalies retain typed wire fields and successful publication
///   message
/// Kind: journey
/// Not a type: The audit lifecycle binds completed anomaly observations to no-clobber publication;
///   an anomaly report is not a validity certificate. Exact JSONL ordering and payloads require
///   actual source analysis/serialization evidence.
/// State: [chatter-linker-audit-tests-state]
/// Concurrency: [chatter-linker-audit-tests-isolation]
#[test]
fn linker_audit_new_report_retains_anomaly_wire_fields() {
    let dir = tempfile::tempdir().unwrap();
    let report = dir.path().join("report.jsonl");
    let output = audit(&fixture(), &report);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = std::fs::read_to_string(report).unwrap();
    let rows: Vec<serde_json::Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["type"], "qf_wrong_terminator");
    assert_eq!(rows[1]["type"], "sc_wrong_terminator");
    for row in rows {
        assert!(row["utt_index"].is_number());
        assert_eq!(row["speaker"], "CHI");
        assert!(row["text"].is_string());
        assert!(row["suggested_fix"].is_object());
    }
    assert!(String::from_utf8_lossy(&output.stderr).contains("Anomalies written:"));
}
