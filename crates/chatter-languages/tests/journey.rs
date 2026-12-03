//! `chatter-languages` as a real process: JSON records and exit status over
//! an authored reversed-`@Languages` transcript.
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

/// Guards: the shipped command, with the real lingua detector, reports the authored reversed
///   `@Languages: ita, deu` transcript as `default-language-mismatch` naming German, as one
///   `type: file` JSON line followed by a `type: summary` line, and exits 0 because a finding is
///   the audit's result, not a failure.
/// Kind: journey
/// Not a type: the record shape on stdout, the exit status and the detector's real answer on
///   real words are only observable by running the binary.
/// State: reads one committed fixture; the child writes nothing; no cache is touched.
/// Concurrency: one child process per test with its own stdout; nothing shared.
#[test]
fn reversed_languages_fixture_reports_a_default_language_mismatch_as_json() {
    let fixture = talkbank_repo::root()
        .expect("runtime chatter checkout")
        .join("test-fixtures/language-audit/reversed-languages.cha");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_chatter-languages"))
        .args(["--format", "json"])
        .arg(&fixture)
        .output()
        .expect("audit process");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).expect("UTF-8 stdout");
    let records: Vec<serde_json::Value> = stdout
        .lines()
        .map(|line| serde_json::from_str(line).expect("one JSON object per line"))
        .collect();
    assert_eq!(records.len(), 2, "{stdout}");
    let file = &records[0];
    assert_eq!(file["type"], "file");
    assert_eq!(file["status"], "audited");
    assert_eq!(
        file["verdicts"],
        serde_json::json!(["default-language-mismatch"])
    );
    let default = &file["audit"]["default_language"];
    assert_eq!(default["status"], "mismatch");
    assert_eq!(default["primary"], "ita");
    assert_eq!(default["winner"], serde_json::json!({"language": "deu"}));
    assert_eq!(default["examples"][0]["line"], 7);
    let summary = &records[1];
    assert_eq!(summary["type"], "summary");
    assert_eq!(summary["total_files"], 1);
    assert_eq!(summary["default_language_mismatch"], 1);
    assert_eq!(summary["not_audited"], 0);
}
