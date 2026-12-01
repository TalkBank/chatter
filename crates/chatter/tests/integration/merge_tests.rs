//! Removed structural workflow commands must refuse before reading or writing.
use predicates::prelude::*;

const REMOVED: &[&str] = &["merge", "pipeline", "batch"];

/// Guards: Retired structural workflow names refuse before creating an output
/// Kind: contract
/// Not a type: Clap admission turns raw arguments into typed commands, but what the real binary
///   prints and exits with must be observed at the process boundary. Three raw
///   command names cross clap admission before missing input paths and a private destination. Exact
///   status two refusal text and noncreation are native interface contracts.
/// State: Each child comes from common::chatter_cmd, whose cache is the one test-only cache shared
///   by this binary. A private temporary directory holds the output path that must not be created;
///   the two input paths do not exist.
/// Concurrency: Argument parsing refuses each command before any command runs, so the shared cache
///   is never read or written. The temporary directory belongs to this test alone.
#[test]
fn removed_workflow_commands_are_rejected_before_io() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let output = dir.path().join("merged.cha");
    for command in REMOVED {
        crate::common::chatter_cmd()
            .args([*command, "missing-reference.cha", "missing-donor.cha", "-o"])
            .arg(&output)
            .assert()
            .code(2)
            .stderr(predicate::str::contains(format!(
                "unrecognized subcommand '{command}'"
            )));
        assert!(!output.exists());
    }
    Ok(())
}

/// Guards: Root help omits each retired structural workflow command
/// Kind: contract
/// Not a type: Clap admission turns raw arguments into typed commands, but what the real binary
///   prints and exits with must be observed at the process boundary. The actual
///   emitted root help is an external textual surface whose first-column command population must
///   exclude the three retired names.
/// State: [cli-no-input]
/// Concurrency: The child answers `--help` during argument parsing, so the shared test cache from
///   common::chatter_cmd is never read or written; no other resource is involved.
#[test]
fn removed_workflow_commands_are_absent_from_help() {
    let output = crate::common::chatter_cmd()
        .arg("--help")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let help = String::from_utf8_lossy(&output);
    for command in REMOVED {
        assert!(
            !help
                .lines()
                .any(|line| line.split_whitespace().next() == Some(command))
        );
    }
}
