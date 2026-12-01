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

//! CLI-boundary coverage for invariant 1 of the span-splicing engine design
//! (`ParseProduct`, `crates/talkbank-parser/src/parser/chat_file_parser/chat_file/product.rs`):
//! parsing never discards a model it built.
//!
//! Real consequence this closes: `chatter debug fix-s` on a real transcript
//! had the target utterance parsed and healthy, and
//! threw the whole file away over an unrelated `&-` error hundreds of lines
//! later, then `die()`d the entire run. These tests exercise the real CLI
//! subprocess boundary, not an in-process parser call, because the bug lived
//! in how each `chatter debug` command reacted to the parser's return value,
//! not in the parser itself.

use talkbank_parser_tests::test_error::TestError;

use crate::common::{CliHarness, combined_output, write_fixture};

/// A minimal CHAT header for a single-language, single-participant fixture.
const HEADER: &str = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n@ID:\teng|test|CHI||female|||Target_Child|||\n";

/// A well-formed first utterance followed by an utterance whose `%mor` tier
/// has an empty POS field (a construct proven, in
/// `talkbank-parser`'s `built_with_diagnostics_is_not_unbuildable` unit
/// test, to produce a diagnostic while the document still builds a model).
fn healthy_then_diagnostic_body() -> String {
    format!("{HEADER}*CHI:\thello world .\n*CHI:\tgoodbye .\n%mor:\t|goodbye .\n@End\n")
}

/// A healthy earlier region does not authorize publishing a document whose
/// later MOR has a parse error: a sanitized copy is written only from an
/// error-free source.
/// Guards: Redaction refuses a later parse error without publishing healthy-prefix output
/// Kind: journey
/// Not a type: CliHarness owns isolated child-only home and cache roots. Public argument parsing
///   and source admission establish typed command and transcript capabilities. Native outcomes must
///   still be observed at the actual filesystem process descriptor or OS boundary. A real CLI must
///   return status one emit the exact admission refusal leave the input unchanged and produce no
///   partial sanitized stdout for the mixed source.
/// State: [cli-harness-private-files]
/// Concurrency: [cli-harness-children]
#[test]
fn sanitize_refuses_a_parse_error_after_healthy_content() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let input = healthy_then_diagnostic_body();
    let fixture = write_fixture(harness.home_dir(), "mixed.cha", &input)?;
    let output = harness
        .chatter_cmd()
        .args(["experimental", "transform", "redact"])
        .arg(&fixture)
        .output()?;
    assert_eq!(
        output.status.code(),
        Some(1),
        "{}",
        combined_output(&output)
    );
    assert!(output.stdout.is_empty(), "no partial sanitized document");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("diagnostic"), "{stderr}");
    assert!(
        stderr.contains("has parse errors and must be fixed first"),
        "{stderr}"
    );
    assert_eq!(std::fs::read(&fixture)?, input.as_bytes());
    Ok(())
}

/// A fix-s fixture whose whole-utterance `@s` shortcuts qualify for
/// rewrite: every word in the utterance carries `@s`, so `chatter debug
/// fix-s` rewrites it to a `[- spa]` precode. Proven in
/// `talkbank-transform`'s `rewrites_whole_utterance_shortcuts_to_precode`.
fn fix_s_qualifying_body() -> String {
    "@UTF8\n@Begin\n@Languages:\teng, spa\n@Participants:\tCHI Target_Child\n\
@ID:\teng|corpus|CHI|||||Target_Child|||\n*CHI:\thola@s amiga@s .\n@End\n"
        .to_string()
}

/// `chatter debug fix-s` over TWO paths, the first of which has a parse
/// error partway through (mirroring a real transcript whose unrelated error
/// sat far below the target utterance). An in-place edit takes only an
/// error-free file, so the first is refused, reported and left untouched;
/// the second must still be processed and rewritten, and the refusal must
/// not abort the run (the `die()` behaviour this closes). The run exits
/// unsuccessfully, because a named file was not rewritten.
/// Guards: A refused first rewrite leaves its bytes intact and permits the second rewrite
/// Kind: journey
/// Not a type: CliHarness owns isolated child-only home and cache roots. Public argument parsing
///   and source admission establish typed command and transcript capabilities. Native outcomes must
///   still be observed at the actual filesystem process descriptor or OS boundary. Two real input
///   paths exercise command continuation and atomic per-file effects. Source-bound admissions
///   cannot prove the CLI processes the second path after a refusal.
/// State: [cli-harness-private-files]
/// Concurrency: [cli-harness-children]
#[test]
fn fix_s_processes_the_second_file_after_a_diagnostic_in_the_first() -> Result<(), TestError> {
    let harness = CliHarness::new()?;

    let first = write_fixture(
        harness.home_dir(),
        "diagnostic_first.cha",
        &healthy_then_diagnostic_body(),
    )?;
    let second = write_fixture(
        harness.home_dir(),
        "qualifies.cha",
        &fix_s_qualifying_body(),
    )?;

    let first_before = std::fs::read(&first)?;
    let run = harness
        .chatter_cmd()
        .args(["experimental", "transform", "language-runs", "--apply"])
        .arg(&first)
        .arg(&second)
        .output()?;
    assert_eq!(
        run.status.code(),
        Some(1),
        "a refused file is a failure, not an abort; output: {}",
        combined_output(&run)
    );

    let report = combined_output(&run);
    assert!(
        report.contains("has parse errors and must be fixed first"),
        "the first file's refusal must be reported, got:\n{report}"
    );
    assert_eq!(
        std::fs::read(&first)?,
        first_before,
        "the refused file is untouched"
    );

    let rewritten = std::fs::read_to_string(&second)?;
    assert!(
        rewritten.contains("[- spa] hola amiga ."),
        "the second file must still be processed and rewritten, got:\n{rewritten}"
    );

    Ok(())
}
