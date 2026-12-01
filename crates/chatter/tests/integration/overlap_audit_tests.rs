//! Real-process report preservation and completion contracts.

use std::path::Path;
use std::process::Output;

fn audit(inputs: &[&Path], report: &Path) -> Output {
    crate::common::chatter_cmd()
        .args(["inspect", "overlaps"])
        .args(inputs)
        .arg("--database")
        .arg(report)
        .output()
        .expect("audit process")
}

fn fixture() -> std::path::PathBuf {
    talkbank_repo::root()
        .expect("runtime chatter checkout")
        .join("corpus/reference/ca/overlap-siblings.cha")
}

// Test concurrency chatter-overlap-audit-tests-isolation: unique directories/children; no shared
// mutable report or source.

// Test state chatter-overlap-audit-tests-state: owned temporary destinations and links plus
// immutable canonical overlap source; real CLI children establish publication ordering.

/// Guards: existing report or hardlink refuses without changing input/report bytes
/// Kind: contract
/// Not a type: Audit publication requires a completed source-derived report and no-clobber
///   destination admission; current filesystem aliases remain outside an immutable report proof.
///   Kernel alias identity and destination existence are native publication observations.
/// State: [chatter-overlap-audit-tests-state]
/// Concurrency: [chatter-overlap-audit-tests-isolation]
#[test]
fn overlap_audit_preserves_existing_report_and_input_aliases() {
    for alias in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("source.cha");
        std::fs::copy(fixture(), &input).unwrap();
        let report = dir.path().join("report.jsonl");
        if alias {
            std::fs::hard_link(&input, &report).unwrap();
        } else {
            std::fs::write(&report, "retained report\n").unwrap();
        }
        let original = std::fs::read(&input).unwrap();
        let retained = std::fs::read(&report).unwrap();
        let result = audit(&[&input], &report);
        assert!(!result.status.success(), "existing destination must refuse");
        assert_eq!(std::fs::read(&input).unwrap(), original);
        assert_eq!(std::fs::read(&report).unwrap(), retained);
        assert!(!String::from_utf8_lossy(&result.stderr).contains("Database written:"));
    }
}

/// Guards: missing source refuses before report creation
/// Kind: contract
/// Not a type: Audit publication requires a completed source-derived report and no-clobber
///   destination admission; current filesystem aliases remain outside an immutable report proof.
///   Actual discovery failure must not be turned into an empty successful report.
/// State: [chatter-overlap-audit-tests-state]
/// Concurrency: [chatter-overlap-audit-tests-isolation]
#[test]
fn overlap_audit_discovery_failure_does_not_create_report() {
    let dir = tempfile::tempdir().unwrap();
    let report = dir.path().join("report.jsonl");
    let result = audit(&[&dir.path().join("missing.cha")], &report);
    assert!(!result.status.success());
    assert!(!report.exists());
}

#[cfg(unix)]
/// Guards: dangling report symlink refuses without creating target or replacing link
/// Kind: contract
/// Not a type: Audit publication requires a completed source-derived report and no-clobber
///   destination admission; current filesystem aliases remain outside an immutable report proof.
///   Native symlink identity must be preserved at publication.
/// State: [chatter-overlap-audit-tests-state]
/// Concurrency: [chatter-overlap-audit-tests-isolation]
#[test]
fn overlap_audit_refuses_symlink_without_touching_target() {
    let dir = tempfile::tempdir().unwrap();
    let report = dir.path().join("report.jsonl");
    let missing_target = dir.path().join("absent.jsonl");
    std::os::unix::fs::symlink(&missing_target, &report).unwrap();
    let result = audit(&[&fixture()], &report);
    assert!(!result.status.success());
    assert!(!missing_target.exists());
    assert!(
        std::fs::symlink_metadata(&report)
            .unwrap()
            .file_type()
            .is_symlink()
    );
}

/// Guards: A complete report carries settled openings and missing-index refusals.
///   Only a unique candidate supplies an associated opening in the JSON report.
/// Kind: journey
/// Not a type: Audit publication requires a completed source-derived report and no-clobber
///   destination admission; current filesystem aliases remain outside an immutable report proof.
///   Actual authored marker order and JSON serialization determine which source
///   opening is reported, and whether ambiguity omits the opening field.
/// State: [chatter-overlap-audit-tests-state]
/// Concurrency: [chatter-overlap-audit-tests-isolation]
#[test]
fn overlap_audit_new_report_is_complete_jsonl() {
    let dir = tempfile::tempdir().unwrap();
    let report = dir.path().join("report.jsonl");
    let specs = talkbank_repo::root().unwrap().join("spec/rules/E348");
    let unique = specs.join("a-bare-end-needs-the-opening-index.cha");
    let ambiguous = specs.join("a-bare-end-cannot-choose-a-number.cha");
    let result = audit(&[&fixture(), &unique, &ambiguous], &report);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let output = std::fs::read_to_string(&report).unwrap();
    let records: Vec<serde_json::Value> = output
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(records[0]["record"], "file");
    assert!(records[0]["tops"]["indexed"].as_u64().unwrap() > 0);
    let starts: Vec<_> = records
        .iter()
        .filter(|record| record["record"] == "start")
        .collect();
    assert!(!starts.is_empty());
    assert!(starts.iter().all(|start| start["status"] == "settled"));
    for (input, expected, opening_index) in [(&unique, 2, Some(2)), (&ambiguous, 1, None)] {
        let file: Vec<_> = records
            .iter()
            .filter(|record| record["file"] == input.to_str().unwrap())
            .collect();
        assert_eq!(file[0]["stray_ends"]["missing_index"], expected);
        let ends: Vec<_> = file
            .iter()
            .filter(|record| record["record"] == "stray_end")
            .collect();
        assert_eq!(ends.len(), expected);
        for end in ends {
            assert_eq!(end["fault"], "missing_index");
            match opening_index {
                Some(index) => {
                    assert_eq!(end["open"]["index"], index);
                    assert_eq!(end["open"]["speaker"], end["speaker"]);
                }
                None => assert!(end.get("open").is_none()),
            }
        }
    }
    assert!(String::from_utf8_lossy(&result.stderr).contains("Database written:"));
}
