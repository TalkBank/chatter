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

//! Execution-coverage tests for shipping top-level subcommands.
//!
//! `command_surface_manifest.rs` proves every published subcommand is
//! listed in `--help`, but that is only a help-contract check: several
//! shipping subcommands had no test that actually RAN them against real
//! input. The gap (confirmed 2026-06-13) covered `clean`,
//! `lint`, `new-file`, `schema`, `validate-utseg`, and `watch`.
//!
//! This file closes the gap with subprocess-level characterization tests
//! that pin each command's current, known-good behavior. They run the real
//! CLI seam (the boundary a user hits), use reference-corpus fixtures
//! (never ad hoc CHAT, per the test-file policy), and isolate the
//! validation cache through `CliHarness` (mandated for every CLI
//! integration test). A red here is a real regression in a command we
//! ship, not a flaky expectation.

#[cfg(not(unix))]
use std::fs;
use std::path::Path;

use predicates::prelude::*;
use talkbank_parser_tests::test_error::TestError;
use tempfile::tempdir;

use crate::common::{CliHarness, assert_success, parse_json, reference_fixture};

/// Content-rich reference fixture: two speakers, several utterances with
/// real words.
const CONVERSATION_FIXTURE: &str = "corpus/reference/core/basic-conversation.cha";

// ============================================================================
// schema
// ============================================================================

// Test concurrency chatter-command-execution-tests-isolation: awaited independent children and
// unique directories; logging environment changes are child-local.

// Test state chatter-command-execution-tests-state: each contract owns isolated CliHarness child
// state; only output/path/zero-limit cases create temporary paths. Canonical inspection inputs are
// immutable; argv0 uses child arg0 or an owned executable alias.

/// `chatter schema` prints the CHAT JSON Schema as a valid JSON document
/// (JSON Schema 2020-12, so it carries a `$defs` section).
/// Guards: schema command emits a JSON object with definitions
/// Kind: wire
/// Not a type: Cli/ToJsonTarget/ValidationPresentation and NonZeroUsize admit raw arguments before
///   execution, schema output uses the checked schema artifact, and CliHarness binds a selected
///   program to its isolated environment. Actual process stdout must carry parseable schema bytes.
/// State: [chatter-command-execution-tests-state]
/// Concurrency: [chatter-command-execution-tests-isolation]
#[test]
fn schema_prints_valid_json_schema() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let output = harness.chatter_cmd().arg("schema").output()?;
    assert_success(&output, "schema");
    let value = parse_json(&output)?;
    assert!(
        value.get("$defs").is_some(),
        "schema output missing $defs section"
    );
    Ok(())
}

/// Enabled tracing cannot become part of the command's JSON result stream.
/// Guards: both logging activations and encodings keep schema stdout separate from stderr records
/// Kind: journey
/// Not a type: Cli/ToJsonTarget/ValidationPresentation and NonZeroUsize admit raw arguments before
///   execution, schema output uses the checked schema artifact, and CliHarness binds a selected
///   program to its isolated environment. Process-level logger setup and stream routing are real
///   external effects.
/// State: [chatter-command-execution-tests-state]
/// Concurrency: [chatter-command-execution-tests-isolation]
#[test]
fn enabled_logging_keeps_schema_json_on_stdout_and_logs_on_stderr() -> Result<(), TestError> {
    #[derive(Clone, Copy)]
    enum Activation {
        Environment,
        Verbosity,
    }
    #[derive(Clone, Copy)]
    enum Encoding {
        Text,
        Json,
    }
    let harness = CliHarness::new()?;
    for activation in [Activation::Environment, Activation::Verbosity] {
        for encoding in [Encoding::Text, Encoding::Json] {
            let mut command = harness.chatter_cmd();
            command.env_remove("RUST_LOG");
            match activation {
                Activation::Environment => {
                    command.env("RUST_LOG", "debug");
                }
                Activation::Verbosity => {
                    command.arg("-vvv");
                }
            }
            command.args([
                "--log-format",
                match encoding {
                    Encoding::Text => "text",
                    Encoding::Json => "json",
                },
                "schema",
            ]);
            let output = command.output()?;
            assert_success(&output, "schema with enabled logging");
            assert!(parse_json(&output)?.get("$defs").is_some());
            let stderr = std::str::from_utf8(&output.stderr).expect("UTF-8 trace records");
            assert!(stderr.contains("Logging initialized"), "{stderr:?}");
            match encoding {
                Encoding::Text => {}
                Encoding::Json => {
                    for record in stderr.lines() {
                        assert!(serde_json::from_str::<serde_json::Value>(record)?.is_object());
                    }
                }
            }
        }
    }
    Ok(())
}

/// `chatter schema --url` prints only the canonical schema URL, not the
/// full schema body.
/// Guards: schema URL mode prints the current canonical URL without embedded schema
/// Kind: wire
/// Not a type: Cli/ToJsonTarget/ValidationPresentation and NonZeroUsize admit raw arguments before
///   execution, schema output uses the checked schema artifact, and CliHarness binds a selected
///   program to its isolated environment. Exact process output mode is a user-visible textual
///   contract.
/// State: [chatter-command-execution-tests-state]
/// Concurrency: [chatter-command-execution-tests-isolation]
#[test]
fn schema_url_prints_canonical_url_only() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    harness
        .chatter_cmd()
        .args(["schema", "--url"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "https://talkbank.org/schemas/v0.2/chat-file.json",
        ))
        .stdout(predicate::str::contains("\"$defs\"").not());
    Ok(())
}

// ============================================================================
// new-file
// ============================================================================

/// `chatter new-file` scaffolds a minimal valid CHAT skeleton with the
/// documented defaults (CHI / eng / Target_Child) and no utterance line.
/// Guards: The default new command writes the complete scaffold to stdout.
/// Kind: journey
/// Not a type: Only a validated model reaches the writer. Binary defaults,
///   canonical header ordering, and the absence of an utterance are stdout contracts.
/// State: [chatter-command-execution-tests-state]
/// Concurrency: [chatter-command-execution-tests-isolation]
#[test]
fn new_file_default_scaffold() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    harness
        .chatter_cmd()
        .arg("new")
        .assert()
        .success()
        .stdout(concat!(
            "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n",
            "@ID:\teng|corpus|CHI|||||Target_Child|||\n@End\n",
        ));
    Ok(())
}

/// `chatter new-file` honors `--speaker`, `--language`, and `--utterance`.
/// Guards: new argv values reach actual custom output headers and speech
/// Kind: journey
/// Not a type: A validated transcript can carry other valid identities. The
///   subprocess must bind the supplied flags to both headers and utterance output.
/// State: [chatter-command-execution-tests-state]
/// Concurrency: [chatter-command-execution-tests-isolation]
#[test]
fn new_file_custom_speaker_language_utterance() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    harness
        .chatter_cmd()
        .args([
            "new",
            "--speaker",
            "MOT",
            "--language",
            "fra",
            "--role",
            "Mother",
            "--corpus",
            "custom",
            "--utterance",
            "bonjour .",
        ])
        .assert()
        .success()
        .stdout(concat!(
            "@UTF8\n@Begin\n@Languages:\tfra\n@Participants:\tMOT Mother\n",
            "@ID:\tfra|custom|MOT|||||Mother|||\n*MOT:\tbonjour .\n@End\n",
        ));
    Ok(())
}

/// A file scaffolded by `new-file --output` is itself valid CHAT: it
/// round-trips cleanly through `chatter validate`.
/// Guards: new-file publication validates in a separate CLI invocation
/// Kind: journey
/// Not a type: A validated model and staged writer protect construction and
///   publication. The requested destination and absence of stdout output
///   still need a real subprocess and independent parser readback.
/// State: [chatter-command-execution-tests-state]
/// Concurrency: [chatter-command-execution-tests-isolation]
#[test]
fn new_file_output_is_valid_chat() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let path = dir.path().join("scaffold.cha");

    harness
        .chatter_cmd()
        .arg("new")
        .arg("--output")
        .arg(&path)
        .args(["--utterance", "hello world ."])
        .assert()
        .success()
        .stdout(predicate::str::is_empty());

    assert_success(
        &harness.run_validate(&path, &[])?,
        "validate scaffolded file",
    );
    Ok(())
}

// ============================================================================
// to-xml: REMOVED 2026-07-27
// ============================================================================
//
// `chatter to-xml` and the whole XML surface were removed. TalkBank stopped
// generating TalkBank XML on 2025-10-29, when the last consumer said he no
// longer used it. Three `to_xml_*` tests lived here; the
// removal is guarded instead by `help_offers_no_xml_command` in
// `cli/args/core_tests.rs`, which asserts the CLI offers no XML command in
// either direction.

// ============================================================================
// clean
// ============================================================================

/// `chatter clean` reports cleaned text per word, grouped by speaker line.
/// Guards: word inspection text identifies speaker and source line
/// Kind: journey
/// Not a type: Cli/ToJsonTarget/ValidationPresentation and NonZeroUsize admit raw arguments before
///   execution, schema output uses the checked schema artifact, and CliHarness binds a selected
///   program to its isolated environment. Native source parsing must reach the real CLI text
///   adapter.
/// State: [chatter-command-execution-tests-state]
/// Concurrency: [chatter-command-execution-tests-isolation]
#[test]
fn clean_reports_cleaned_words() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    harness
        .chatter_cmd()
        .args(["inspect", "words"])
        .arg(reference_fixture(CONVERSATION_FIXTURE))
        .assert()
        .success()
        .stdout(predicate::str::starts_with(concat!(
            "*CHI: (line 9)\n",
            "  I                       I\n",
            "  want                    want\n",
            "  some                    some\n",
            "  cookies                 cookies\n\n",
            "*MOT: (line 10)\n",
        )));
    Ok(())
}

/// Guards: Diff-only word inspection emits exactly the shortened words with
///   their original speaker and source line.
/// Kind: wire
/// Not a type: The report borrows word text from the source model. The fixture
///   bytes determine which rendered spellings differ and where they occur.
/// State: [chatter-command-execution-tests-state]
/// Concurrency: [chatter-command-execution-tests-isolation]
#[test]
fn clean_json_diff_keeps_changed_words_at_their_source_lines() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let output = harness
        .chatter_cmd()
        .args(["inspect", "words"])
        .arg(reference_fixture(
            "corpus/reference/content/shortenings-in-words.cha",
        ))
        .args(["--diff-only", "--format", "json"])
        .output()?;
    assert_success(&output, "clean --format json");

    assert_eq!(
        parse_json(&output)?,
        serde_json::json!([
            {"speaker": "CHI", "line": 10, "words": [{"raw": "parc(e)", "cleaned": "parce"}]},
            {"speaker": "MOT", "line": 11, "words": [{"raw": "parcequ(e)", "cleaned": "parceque"}]},
            {"speaker": "CHI", "line": 12, "words": [{"raw": "do(n't)", "cleaned": "don't"}]},
        ])
    );
    Ok(())
}

// ============================================================================
// lint (removed; the span-splicing `fix` command is the intended successor)
// ============================================================================

/// `chatter lint` was deleted (unmaintained span-driven byte writer with no
/// dummy-span, char-boundary, or overlap protection; zero production
/// callers). Clap must reject the unknown subcommand rather than silently
/// accepting it.
/// Guards: retired lint command refuses as an unrecognized subcommand
/// Kind: boundary
/// Not a type: Cli/ToJsonTarget/ValidationPresentation and NonZeroUsize admit raw arguments before
///   execution, schema output uses the checked schema artifact, and CliHarness binds a selected
///   program to its isolated environment. External obsolete command bytes must not acquire a
///   current command variant.
/// State: [chatter-command-execution-tests-state]
/// Concurrency: [chatter-command-execution-tests-isolation]
#[test]
fn lint_subcommand_is_gone() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    harness
        .chatter_cmd()
        .args(["lint", "--help"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("unrecognized subcommand"));
    Ok(())
}

// ============================================================================
// watch (non-blocking surface checks only)
// ============================================================================

/// `chatter watch --help` documents the watch command. The watch loop
/// itself is long-running and is deliberately never started here; the
/// help and argument-validation contracts are the testable seam.
/// Guards: watch help publishes actual command purpose and pinned usage
/// Kind: contract
/// Not a type: Cli/ToJsonTarget/ValidationPresentation and NonZeroUsize admit raw arguments before
///   execution, schema output uses the checked schema artifact, and CliHarness binds a selected
///   program to its isolated environment. Generated command help text remains a user-visible output
///   contract.
/// State: [chatter-command-execution-tests-state]
/// Concurrency: [chatter-command-execution-tests-isolation]
#[test]
fn watch_help_documents_command() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    harness
        .chatter_cmd()
        .args(["watch", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Watch CHAT file"))
        .stdout(predicate::str::contains("Usage: chatter watch"));
    Ok(())
}

/// `chatter watch` with no path is a clap usage error (exit 2), proving
/// the required-argument contract without entering the watch loop.
/// Guards: watch without PATH is usage exit two naming the missing argument
/// Kind: boundary
/// Not a type: Cli/ToJsonTarget/ValidationPresentation and NonZeroUsize admit raw arguments before
///   execution, schema output uses the checked schema artifact, and CliHarness binds a selected
///   program to its isolated environment. Untrusted argv can omit required source identity before
///   mode admission.
/// State: [chatter-command-execution-tests-state]
/// Concurrency: [chatter-command-execution-tests-isolation]
#[test]
fn watch_requires_path_argument() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    harness
        .chatter_cmd()
        .arg("watch")
        .assert()
        .code(2)
        .stderr(predicate::str::contains("required arguments"))
        .stderr(predicate::str::contains("<PATH>"));
    Ok(())
}

/// `--max-errors 0` is a usage error (exit 2): a limit of zero errors is not
/// a limit anything can reach. The count is parsed as a `NonZeroUsize` at
/// the argument boundary, as `--jobs` is.
/// Guards: zero error limit refuses as usage error before work
/// Kind: boundary
/// Not a type: Cli/ToJsonTarget/ValidationPresentation and NonZeroUsize admit raw arguments before
///   execution, schema output uses the checked schema artifact, and CliHarness binds a selected
///   program to its isolated environment. Raw numeric argv must fail nonzero admission rather than
///   creating a sentinel.
/// State: [chatter-command-execution-tests-state]
/// Concurrency: [chatter-command-execution-tests-isolation]
#[test]
fn max_errors_zero_is_a_usage_error() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    harness
        .chatter_cmd()
        .arg("validate")
        .arg(dir.path())
        .args(["--max-errors", "0"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("invalid value '0'"))
        .stderr(predicate::str::contains("--max-errors"));
    Ok(())
}

/// `--jobs 0` is a usage error (exit 2) on every command that takes it, not a
/// request the runner quietly turns into one worker. The count is parsed as a
/// `NonZeroUsize` at the argument boundary, so no zero reaches the runner.
/// Guards: zero jobs in long short and conversion spellings refuses consistently
/// Kind: boundary
/// Not a type: Cli/ToJsonTarget/ValidationPresentation and NonZeroUsize admit raw arguments before
///   execution, schema output uses the checked schema artifact, and CliHarness binds a selected
///   program to its isolated environment. Independent argv spellings must reach the same nonzero
///   worker-count admission.
/// State: [chatter-command-execution-tests-state]
/// Concurrency: [chatter-command-execution-tests-isolation]
#[test]
fn jobs_zero_is_a_usage_error() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let out_dir = dir.path().join("json");
    let validate_long = harness
        .chatter_cmd()
        .arg("validate")
        .arg(dir.path())
        .args(["--jobs", "0"])
        .assert();
    let validate_short = harness
        .chatter_cmd()
        .arg("validate")
        .arg(dir.path())
        .args(["-j", "0"])
        .assert();
    let to_json = harness
        .chatter_cmd()
        .args(["convert", "to-json"])
        .arg(dir.path())
        .arg("--output-dir")
        .arg(&out_dir)
        .args(["--jobs", "0"])
        .assert();
    for refused in [validate_long, validate_short, to_json] {
        refused
            .code(2)
            .stderr(predicate::str::contains("invalid value '0'"))
            .stderr(predicate::str::contains("--jobs"));
    }
    Ok(())
}

// ============================================================================
// program name (cross-platform identity)
// ============================================================================

/// The program name shown in usage/help/error output must be the pinned
/// brand name `chatter`, identical on every platform and independent of
/// how the binary was invoked.
///
/// clap otherwise derives the displayed name from `argv[0]`'s file name.
/// On Windows the binary is `chatter.exe`, so every usage line read
/// `Usage: chatter.exe ...`, diverging from the `chatter ...` invocation
/// documented throughout the book and breaking the help-contract tests
/// (`watch_help_documents_command` on windows-latest, cross-platform CI).
///
/// This reproduces the mechanism by running the real binary under a
/// deliberately different `argv[0]`: set it directly on Unix, and invoke a
/// renamed hard link on Windows. Without a pinned `bin_name` the usage line leaks the
/// renamed file; with it pinned the line is always `Usage: chatter ...`.
/// It would have caught the Windows regression on Ubuntu CI.
/// Guards: renamed process identity cannot change canonical usage spelling
/// Kind: contract
/// Not a type: Cli/ToJsonTarget/ValidationPresentation and NonZeroUsize admit raw arguments before
///   execution, schema output uses the checked schema artifact, and CliHarness binds a selected
///   program to its isolated environment. OS argv0 or executable alias is externally supplied
///   process state.
/// State: [chatter-command-execution-tests-state]
/// Concurrency: [chatter-command-execution-tests-isolation]
#[test]
fn program_name_is_pinned_regardless_of_argv0() -> Result<(), TestError> {
    let bin = Path::new(env!("CARGO_BIN_EXE_chatter"));
    // Unix exposes argv[0] directly. Keep the executable's filesystem identity
    // untouched while other tests launch it: macOS security logs have reported
    // denials for the hard-linked alias during concurrent CLI test runs.
    #[cfg(unix)]
    let executable = bin;

    // Windows has no CommandExt::arg0. A same-filesystem hard link changes the
    // name without introducing an open-for-write executable (ETXTBSY on Unix).
    #[cfg(not(unix))]
    let scratch = tempfile::Builder::new()
        .prefix("argv0-probe-")
        .tempdir_in(bin.parent().expect("test binary has a parent directory"))?;
    #[cfg(not(unix))]
    let executable = scratch
        .path()
        .join(format!("renamed-probe{}", std::env::consts::EXE_SUFFIX));
    #[cfg(not(unix))]
    fs::hard_link(bin, &executable)?;

    // The top-level command and a subcommand both build their usage line
    // from the program name; pin must hold for both.
    for args in [["--help"].as_slice(), ["watch", "--help"].as_slice()] {
        let mut command = std::process::Command::new(executable.as_os_str());
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.arg0("renamed-probe");
        }
        let output = command.args(args).output()?;
        assert_success(&output, "renamed argv[0] help");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            stdout.contains("Usage: chatter"),
            "usage line must use the pinned program name `chatter`, not the \
             executable file name; args={args:?}\nstdout:\n{stdout}"
        );
        assert!(
            !stdout.contains("renamed-probe"),
            "usage line leaked the executable file name instead of the pinned \
             program name; args={args:?}\nstdout:\n{stdout}"
        );
    }
    Ok(())
}

/// Output flags that name two surfaces are usage errors (exit 2), never a
/// silent winner: `--audit` beside `--format json`, and `--format json
/// --quiet`.
/// Guards: incompatible output selectors refuse before audit file creation
/// Kind: boundary
/// Not a type: Cli/ToJsonTarget/ValidationPresentation and NonZeroUsize admit raw arguments before
///   execution, schema output uses the checked schema artifact, and CliHarness binds a selected
///   program to its isolated environment. Actual clap admission and no-publication ordering are
///   native command effects.
/// State: [chatter-command-execution-tests-state]
/// Concurrency: [chatter-command-execution-tests-isolation]
#[test]
fn conflicting_output_flags_are_usage_errors() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let file = reference_fixture(CONVERSATION_FIXTURE);
    let audit = dir.path().join("out.jsonl");
    for (args, conflict) in [
        (
            vec![
                "--audit",
                audit.to_str().expect("utf-8"),
                "--format",
                "json",
            ],
            "--format",
        ),
        (
            vec!["--audit", audit.to_str().expect("utf-8"), "--quiet"],
            "--quiet",
        ),
        (vec!["--format", "json", "--quiet"], "--quiet"),
        (
            vec!["--format", "json", "--tui-mode", "force"],
            "--tui-mode",
        ),
        // Audit mode is read-only; refreshing cached results requires writes.
        (
            vec!["--audit", audit.to_str().expect("utf-8"), "--refresh-cache"],
            "--refresh-cache",
        ),
    ] {
        harness
            .chatter_cmd()
            .arg("validate")
            .arg(&file)
            .args(&args)
            .assert()
            .code(2)
            .stderr(predicate::str::contains("cannot be used with"))
            .stderr(predicate::str::contains(conflict));
        assert!(!audit.exists(), "{args:?} wrote the audit file");
    }
    Ok(())
}
