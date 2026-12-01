//! Qualify CA census totals and retained source evidence through the command.

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::process::Command;

fn write_transcript(root: &Path, name: &str, options: &str, main: &str) -> Result<PathBuf> {
    let path = root.join(name);
    std::fs::write(
        &path,
        format!(
            "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n@ID:\teng|sample|CHI|||||Target_Child|||\n{options}*CHI:\t{main} .\n@End\n"
        ),
    )?;
    Ok(path)
}

/// Guards: Word-internal and top-level CA marks contribute to the file totals,
///   preserve per-mark roles, and distinguish repeated occurrences from distinct listed files.
/// Kind: journey
/// Not a type: CensusMarks issues the exclusive file scope and its ordinal. A real
///   source-bound parse and JSON command must still count word-internal pitch in the
///   same rollup as an overlap, and attribute their occurrences to declared or undeclared CA.
/// State: An isolated temp directory holds three authored transcripts, the actual CLI list,
///   and its JSON output. The child uses the compiled CHAT parser and consumes only those files.
/// Concurrency: Each run owns its directory and child; the test waits for output before reading.
#[test]
fn word_internal_marks_contribute_to_file_totals() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    // The pitch spelling is the word-interior control from the authored spec.
    let word_only = write_transcript(root, "pitch.cha", "", "he↑llo he↑llo")?;
    let mixed = write_transcript(root, "mixed.cha", "@Options:\tCA\n", "⌈ he↑llo ⌉")?;
    let plain = write_transcript(root, "plain.cha", "", "hello")?;
    let paths = [word_only, mixed, plain];
    let list = root.join("files.txt");
    let listing = paths
        .iter()
        .map(|path| path.to_str().context("representable fixture path"))
        .collect::<Result<Vec<_>>>()?
        .join("\n");
    std::fs::write(&list, listing)?;
    let output = root.join("report.json");
    let result = Command::new(env!("CARGO_BIN_EXE_ca_census"))
        .arg("--file-list")
        .arg(&list)
        .arg("--data-root")
        .arg(root)
        .arg("--out")
        .arg(&output)
        .output()?;
    assert!(result.status.success(), "{result:?}");
    let report: serde_json::Value = serde_json::from_slice(&std::fs::read(output)?)?;
    assert_eq!(report["files_parsed"], 3);
    assert_eq!(report["files_with_marks"], 2);
    assert_eq!(report["files_with_marks_without_ca_option"], 1);

    let pitch = &report["marks"]["element:PitchUp"];
    assert_eq!(pitch["role"], "word_element");
    assert_eq!(pitch["files"], 2);
    assert_eq!(pitch["total"], 3);
    assert_eq!(pitch["ca_declared"], 1);
    assert_eq!(pitch["ca_undeclared"], 2);
    assert_eq!(pitch["slot"]["medial"], 3);
    assert_eq!(pitch["glue"]["both_glued"], 3);
    let opening = &report["marks"]["overlap:top_overlap_begin"];
    let closing = &report["marks"]["overlap:top_overlap_end"];
    assert_eq!(opening["slot"]["first"], 1);
    assert_eq!(closing["slot"]["last"], 1);
    Ok(())
}
