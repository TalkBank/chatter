//! Unit tests for `args::core`.

use std::path::PathBuf;

use clap::{CommandFactory, Parser};

use super::Commands;
use crate::cli::args::{Cli, DebugCommands, ExperimentalCommands};

fn run_with_large_stack(test: impl FnOnce() + Send + 'static) {
    let join_result = std::thread::Builder::new()
        .name("core-args-test".into())
        .stack_size(8 * 1024 * 1024)
        .spawn(test)
        .expect("spawn core args test thread")
        .join();
    match join_result {
        Ok(()) => {}
        Err(payload) => std::panic::resume_unwind(payload),
    }
}

// Test concurrency args-core-tests-isolation: owned joined worker stack; no global argument
// mutation.

// Test state args-core-tests-state: local command parser/help buffers on an owned large-stack
// worker; no subprocess or filesystem effects.

/// The CLI offers no XML command in either direction.
///
/// TalkBank stopped generating TalkBank XML on 2025-10-29, when the last
/// consumer said he no longer used it, and the emitter was removed from
/// chatter on 2026-07-27. This test replaces the former
/// `help_shows_to_xml_and_not_from_xml`, which asserted the opposite for
/// `to-xml`; it is kept as a removal guard so the surface cannot quietly
/// come back.
/// Guards: current CLI help exposes no retired XML commands
/// Kind: contract
/// Not a type: Cli and nested command enums carry parsed argument structure; command construction
///   uses the required program stack. Generated help text is an actual user-visible projection of
///   the command graph.
/// State: [args-core-tests-state]
/// Concurrency: [args-core-tests-isolation]
#[test]
fn help_offers_no_xml_command() {
    run_with_large_stack(|| {
        let mut command = Cli::command();
        let mut help = Vec::new();
        command.write_long_help(&mut help).expect("render help");
        let rendered = String::from_utf8(help).expect("utf8 help");

        assert!(!rendered.contains("to-xml"));
        assert!(!rendered.contains("from-xml"));
    });
}

/// Guards: language-runs argv reaches its intended nested command and path vector
/// Kind: boundary
/// Not a type: Cli and nested command enums carry parsed argument structure; command construction
///   uses the required program stack. Raw command spelling/argument placement must decode to the
///   intended closed variants.
/// State: [args-core-tests-state]
/// Concurrency: [args-core-tests-isolation]
#[test]
fn debug_fix_s_parses_path_arguments() {
    run_with_large_stack(|| {
        let parsed = Cli::parse_from([
            "chatter",
            "experimental",
            "transform",
            "language-runs",
            "sample.cha",
        ]);

        let Commands::Experimental {
            command:
                ExperimentalCommands::Transform {
                    command: DebugCommands::LanguageRuns { path, .. },
                },
        } = parsed.command
        else {
            panic!("expected debug fix-s command");
        };

        assert_eq!(path, vec![PathBuf::from("sample.cha")]);
    });
}
