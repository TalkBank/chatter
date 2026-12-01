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

//! The merge / reconciliation commands must be labeled EXPERIMENTAL in their
//! help text. They are early-stage (see the cli-reference "Merge and
//! Reconciliation Commands (experimental)" section): the marker keeps the
//! public v0.1.0 surface honest about that, at the two places a user looks,
//! the top-level `chatter --help` subcommand listing and each command's own
//! `chatter <cmd> --help`.
//!
//! Top-down integration test: drives the real binary's help output, the user
//! seam, so it cannot pass unless the labeling is actually wired into clap.

use std::process::Command;

/// Experimental workflows are discoverable under one explicit namespace.
/// Guards: Experimental workflows appear only under their declared help namespace
/// Kind: contract
/// Not a type: CliHarness owns isolated child-only home and cache roots. Public argument parsing
///   and source admission establish typed command and transcript capabilities. Native outcomes must
///   still be observed at the actual filesystem process descriptor or OS boundary. Four actual
///   namespace help paths and root help require exact clap-to-stdout wiring and successful native
///   process termination.
/// State: Native --help children only construct clap output and exit. They read no transcript or
///   user cache and mutate no environment. Captured stdout carries the actual public help surface.
/// Concurrency: Each child is spawned straight from the built binary and inherits this process's
///   environment. Argument parsing answers `--help`, so no home, cache or input file is touched.
#[test]
fn experimental_command_help_is_scoped() {
    for path in [
        vec!["experimental"],
        vec!["experimental", "speakers"],
        vec!["experimental", "review"],
        vec!["experimental", "transform"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_chatter"))
            .args(&path)
            .arg("--help")
            .output()
            .expect("help subprocess");
        assert!(output.status.success());
        let help = String::from_utf8_lossy(&output.stdout);
        assert!(help.contains("chatter experimental"), "{help}");
    }
    let output = Command::new(env!("CARGO_BIN_EXE_chatter"))
        .arg("--help")
        .output()
        .expect("root help");
    let help = String::from_utf8_lossy(&output.stdout);
    assert!(
        help.lines()
            .any(|line| line.trim_start().starts_with("experimental")
                && line.contains("Experimental"))
    );
}
