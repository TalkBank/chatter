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

// Test state chatter-languages-journey-state: each test runs the built binary as a child over
// committed fixtures under test-fixtures/; the child only reads them and writes nothing to disk,
// and no cache is touched.

// Test concurrency chatter-languages-journey-isolation: each test spawns its own child process
// and reads only that child's stdout and exit status; no file, environment variable or other
// process-wide state is shared or mutated.

/// Guards: the shipped command, with the real lingua detector, reports the authored reversed
///   `@Languages: ita, deu` transcript as `default-language-mismatch` naming German, as one
///   `type: file` JSON line followed by a `type: summary` line, and exits 0 because a finding is
///   the audit's result, not a failure.
/// Kind: journey
/// Not a type: the record shape on stdout, the exit status and the detector's real answer on
///   real words are only observable by running the binary.
/// State: [chatter-languages-journey-state]
/// Concurrency: [chatter-languages-journey-isolation]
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

/// Guards: `--format precodes` writes one `type: precodes` record per file, carrying the digest
///   of the exact bytes read and, for each `[- ita]` precode of the reversed fixture, its
///   utterance's main-tier line,
///   its role (`primary`: redundant, E780) and the real detector's confirmation that the Italian
///   utterance is Italian; then the summary. This record is what `chatter experimental transform
///   drop-redundant-precodes --vetting` reads back.
/// Kind: journey
/// Not a type: the record shape on stdout and the detector's real answer on real words are only
///   observable by running the binary.
/// State: [chatter-languages-journey-state]
/// Concurrency: [chatter-languages-journey-isolation]
#[test]
fn precodes_format_reports_each_precode_with_the_bytes_digest() {
    let fixture = talkbank_repo::root()
        .expect("runtime chatter checkout")
        .join("test-fixtures/language-audit/reversed-languages.cha");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_chatter-languages"))
        .args(["--format", "precodes"])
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
    assert_eq!(file["type"], "precodes");
    let source = std::fs::read_to_string(&fixture).expect("fixture readable");
    assert_eq!(
        file["source"],
        talkbank_transform::language_vetting::SourceDigest::of(&source).to_string()
    );
    let precodes = file["items"].as_array().expect("items");
    let seen: Vec<_> = precodes
        .iter()
        .map(|precode| {
            (
                precode["line"].as_u64(),
                precode["code"].as_str(),
                precode["role"].as_str(),
                precode["evidence"].as_str(),
            )
        })
        .collect();
    assert_eq!(
        seen,
        [17, 18, 19]
            .map(|line| (Some(line), Some("ita"), Some("primary"), Some("confirmed")))
            .to_vec()
    );
    assert_eq!(records[1]["type"], "summary");
}

/// Guards: `--format unmarked` writes one `type: unmarked` record per file, bound to the exact
///   bytes read, in the shape the shared reader `talkbank_transform::language_vetting::ReadRecord`
///   reads:
///   every unmarked line of the reversed `ita, deu` fixture (7 to 16, German) has a record, read with the real
///   detector as the declared `deu` or, below the confidence bar, as unjudged (never in force),
///   and the precoded lines (17 to 19) have no record. These are
///   the candidates a reader decides on, never a repair's input.
/// Kind: journey
/// Not a type: the record shape on stdout and the detector's answer on real words are only
///   observable by running the binary.
/// State: [chatter-languages-journey-state]
/// Concurrency: [chatter-languages-journey-isolation]
#[test]
fn unmarked_format_reads_every_unmarked_utterance() {
    use talkbank_transform::language_tagging::UnmarkedEvidence;
    use talkbank_transform::language_vetting::{EvidenceRecord, ReadRecord};

    let fixture = talkbank_repo::root()
        .expect("runtime chatter checkout")
        .join("test-fixtures/language-audit/reversed-languages.cha");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_chatter-languages"))
        .args(["--format", "unmarked"])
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
    assert_eq!(records[0]["type"], "unmarked");
    assert_eq!(records[0]["primary"], "ita");
    let record: ReadRecord =
        serde_json::from_value(records[0].clone()).expect("an evidence record");
    let EvidenceRecord::Unmarked(unmarked) = record else {
        panic!("an unmarked record: {stdout}");
    };
    let vetting = unmarked.vetting;
    let source = std::fs::read_to_string(&fixture).expect("fixture readable");
    assert_eq!(
        vetting.source,
        talkbank_transform::language_vetting::SourceDigest::of(&source)
    );
    let lines: Vec<_> = vetting
        .items
        .iter()
        .map(|record| record.line.get().get())
        .collect();
    assert_eq!(lines, (7..=16).collect::<Vec<_>>(), "{stdout}");
    // German under an Italian primary: each line is German, or below the
    // confidence bar (the real detector reads short lines near 0.9), never
    // the language in force nor anything else.
    let deu = talkbank_model::model::LanguageCode::new("deu").expect("code");
    let german = vetting
        .items
        .iter()
        .filter(|record| record.evidence == UnmarkedEvidence::Declared(deu.clone()))
        .count();
    assert!(
        vetting.items.iter().all(|record| matches!(
            &record.evidence,
            UnmarkedEvidence::Declared(code) if *code == deu
        ) || record.evidence == UnmarkedEvidence::Unjudged),
        "{stdout}"
    );
    assert!(german >= 8, "{stdout}");
    assert_eq!(records[1]["type"], "summary");
}

/// Guards: `--format orders` writes one `type: orders` record per file, bound to the exact
///   bytes read: for the reversed `ita, deu` fixture, the transcriber's order and the one other
///   choice of first and second code, each with its counts, and with the real detector the
///   proposal to reorder to `deu, ita`, whose German unmarked runs it contradicts least; the
///   shared evidence reader recognizes the record and passes over it.
/// Kind: journey
/// Not a type: the record shape on stdout and the real detector's answers on real words are
///   only observable by running the binary.
/// State: [chatter-languages-journey-state]
/// Concurrency: [chatter-languages-journey-isolation]
#[test]
fn orders_format_proposes_the_order_the_words_support() {
    use talkbank_transform::language_vetting::{EvidenceRecord, ReadRecord};

    let fixture = talkbank_repo::root()
        .expect("runtime chatter checkout")
        .join("test-fixtures/language-audit/reversed-languages.cha");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_chatter-languages"))
        .args(["--format", "orders"])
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
    assert_eq!(file["type"], "orders");
    let source = std::fs::read_to_string(&fixture).expect("fixture readable");
    assert_eq!(
        file["source"],
        talkbank_transform::language_vetting::SourceDigest::of(&source).to_string()
    );
    assert_eq!(file["declared"], serde_json::json!(["ita", "deu"]));
    assert_eq!(file["status"], "assessed");
    assert_eq!(
        file["transcriber"]["order"],
        serde_json::json!(["ita", "deu"])
    );
    assert_eq!(file["transcriber"]["standing"], "comparable");
    let alternatives = file["alternatives"].as_array().expect("alternatives");
    assert_eq!(alternatives.len(), 1, "{stdout}");
    assert_eq!(alternatives[0]["order"], serde_json::json!(["deu", "ita"]));
    let proposal = &file["proposal"];
    assert_eq!(proposal["outcome"], "reorder", "{stdout}");
    assert_eq!(proposal["order"], serde_json::json!(["deu", "ita"]));
    assert!(
        proposal["transcriber_contradicted"].as_u64() > proposal["contradicted"].as_u64(),
        "{stdout}"
    );
    let record: ReadRecord =
        serde_json::from_value(records[0].clone()).expect("an evidence record");
    assert!(matches!(record, EvidenceRecord::Orders(_)), "{stdout}");
    assert_eq!(records[1]["type"], "summary");
}

/// Guards: `--format shortcuts` writes one `type: shortcuts` record per file, bound to the exact
///   bytes read, listing every bare `@s` word in file order with its line, the word, its scope
///   (`word@s` on line 8, the two words of `<la pilota> [@s]` on line 9), the utterance's
///   language and the word's under the transcriber's `spa, cat, eng` (Catalan) and under the
///   proposed order (the same, since a file this short stands), and the detector's abstention
///   on words too short to read.
/// Kind: journey
/// Not a type: the record shape on stdout is only observable by running the binary.
/// State: [chatter-languages-journey-state]
/// Concurrency: [chatter-languages-journey-isolation]
#[test]
fn shortcuts_format_lists_every_bare_shortcut_word() {
    let fixture = talkbank_repo::root()
        .expect("runtime chatter checkout")
        .join("test-fixtures/tag-languages/third-code.cha");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_chatter-languages"))
        .args(["--format", "shortcuts"])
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
    assert_eq!(file["type"], "shortcuts");
    let source = std::fs::read_to_string(&fixture).expect("fixture readable");
    assert_eq!(
        file["source"],
        talkbank_transform::language_vetting::SourceDigest::of(&source).to_string()
    );
    assert_eq!(file["status"], "read");
    assert_eq!(file["proposal"]["outcome"], "stands", "{stdout}");
    assert_eq!(file["proposed"], serde_json::json!(["spa", "cat", "eng"]));
    let items = file["items"].as_array().expect("items");
    let seen: Vec<_> = items
        .iter()
        .map(|item| {
            (
                item["line"].as_u64(),
                item["word"].as_str(),
                item["scope"].as_str(),
                item["transcriber"]["code"].as_str(),
                item["proposed"]["code"].as_str(),
                item["detector"]["reason"].as_str(),
            )
        })
        .collect();
    assert_eq!(
        seen,
        vec![
            (
                Some(8),
                Some("pilota"),
                Some("word"),
                Some("cat"),
                Some("cat"),
                Some("too_short")
            ),
            (
                Some(9),
                Some("la"),
                Some("span"),
                Some("cat"),
                Some("cat"),
                Some("too_short")
            ),
            (
                Some(9),
                Some("pilota"),
                Some("span"),
                Some("cat"),
                Some("cat"),
                Some("too_short")
            ),
        ],
        "{stdout}"
    );
    assert_eq!(
        items[0]["transcriber"]["utterance"],
        serde_json::json!({"status": "resolved_default", "code": "spa"})
    );
    assert_eq!(records[1]["type"], "summary");
}
