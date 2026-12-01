//! Exercise the syntax survey on an isolated authored input population.

use std::fs;
use std::process::Command;

use anyhow::Result;

/// Guards: An unreadable selected CHAT file prevents publishing a completed syntax survey.
/// Kind: journey
/// Not a type: Only parsed files enter the typed census. The command must still propagate an
///   actual UTF-8 read failure, leave the earlier summary intact and separate pruned paths from
///   the selected population.
/// State: One temporary scope contains an authored transcript and a pruned directory. The test
///   introduces the same invalid byte at an admitted path after the first successful CLI run.
/// Concurrency: The child processes and all paths are owned by this invocation.
#[test]
fn an_unreadable_file_cannot_replace_a_completed_summary() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path().join("selected");
    let pruned = root.join("Password");
    fs::create_dir_all(&pruned)?;
    fs::write(pruned.join("outside.cha"), [255])?;
    fs::write(
        root.join("control.cha"),
        include_str!("../../../corpus/reference/core/basic-conversation.cha"),
    )?;
    let output_dir = temp.path().join("output");
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_perturb_corpus"))
            .arg("--mine")
            .arg(&root)
            .arg("--output-dir")
            .arg(&output_dir)
            .arg("--json")
            .output()
    };
    let complete = run()?;
    assert!(complete.status.success(), "{complete:?}");
    let summary: serde_json::Value = serde_json::from_slice(&complete.stdout)?;
    assert_eq!(summary["total_files_scanned"], 1);
    assert_eq!(summary["files_with_errors"], 0);
    let path = output_dir.join("mining_summary.json");
    let previous = fs::read(&path)?;
    assert_eq!(previous, complete.stdout.trim_ascii_end());

    fs::write(root.join("unreadable.cha"), [255])?;
    let refused = run()?;
    assert_eq!(refused.status.code(), Some(1));
    assert!(refused.stdout.is_empty());
    let error = String::from_utf8(refused.stderr)?;
    assert!(
        error.contains("unreadable.cha") && error.contains("UTF-8"),
        "{error}"
    );
    assert_eq!(fs::read(path)?, previous);
    Ok(())
}
