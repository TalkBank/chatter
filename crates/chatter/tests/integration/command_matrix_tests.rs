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

//! Matrix-style integration coverage for representative `chatter` command families.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::Duration;

use serde_json::Value;
use talkbank_parser_tests::test_error::TestError;
use tempfile::tempdir;

use crate::common::command_surface::{CoverageExpectation, SurfaceFamily, surface_group};
use crate::common::json_output::CompletedValidation;
use crate::common::{
    CliHarness, assert_failure, assert_success, combined_output, parse_json, stderr_string,
    stdout_string, write_fixture,
};

// Test concurrency chatter-command-matrix-tests-isolation: unique homes, cache roots and source
// paths isolate tests. Each journey sequences child completion before observing the next state. No
// parent environment or resource limit changes.

// Test state chatter-command-matrix-tests-state: each retained command contract owns its real
// CliHarness and temporary source/report tree. Cache journeys require actual cross-process SQLite
// persistence. Flush failure applies a resource limit only inside its child.

/// Long version identifies its source stamp explicitly; short version remains
/// the package version for existing scripts.
/// Guards: Native version output distinguishes package version from source fingerprint
/// Kind: contract
/// Not a type: CliHarness owns the admitted executable and isolated cache/home roots.
///   CompletedValidation now binds native exit status, all decoded records and one summary, and
///   only a consuming singleton transition exposes file(). The closed Rewrite matrix derives each
///   source and expected output together, consolidating three writer journeys. The real executable
///   must emit the exact short package version and a sixteen-hex build-input fingerprint in long
///   output, with no clock component or stderr.
/// State: [chatter-command-matrix-tests-state]
/// Concurrency: [chatter-command-matrix-tests-isolation]
#[test]
fn version_display_distinguishes_source_stamp_from_package_version() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let short = harness.chatter_cmd().arg("-V").output()?;
    assert_success(&short, "short version");
    assert_eq!(
        stdout_string(&short).trim(),
        concat!("chatter ", env!("CARGO_PKG_VERSION"))
    );
    let long = harness.chatter_cmd().arg("--version").output()?;
    assert_success(&long, "long version");
    let text = stdout_string(&long);
    // Exactly `chatter <version> (build <version>-source-<16 hex>)`: the
    // build-input fingerprint and nothing else, in particular no clock
    // component, which would differ between builds of identical inputs.
    let fingerprint = text
        .trim()
        .strip_prefix(concat!(
            "chatter ",
            env!("CARGO_PKG_VERSION"),
            " (build ",
            env!("CARGO_PKG_VERSION"),
            "-source-"
        ))
        .and_then(|rest| rest.strip_suffix(')'))
        .expect("explicit source stamp");
    assert_eq!(fingerprint.len(), 16);
    assert!(fingerprint.bytes().all(|byte| byte.is_ascii_hexdigit()));
    assert!(long.stderr.is_empty());
    Ok(())
}

const VALID_CHAT: &str = "@UTF8
@Begin
@Languages:	eng
@Participants:	CHI Target_Child
@ID:	eng|corpus|CHI|2;06.|male|||Target_Child|||
*CHI:	hello world .
%mor:	n|hello n|world .
@End
";

const SECOND_VALID_CHAT: &str = "@UTF8
@Begin
@Languages:	eng
@Participants:	CHI Target_Child
@ID:	eng|corpus|CHI|2;07.|female|||Target_Child|||
*CHI:	bye cookie .
%mor:	n|bye n|cookie .
@End
";

const INVALID_CHAT_MISSING_END: &str = "@UTF8
@Begin
@Languages:	eng
@Participants:	CHI Target_Child
@ID:	eng|corpus|CHI|2;06.|male|||Target_Child|||
*CHI:	want cookie .
%mor:	v|want n|cookie .
";

const WHOLE_UTTERANCE_SHORTCUT_CHAT: &str = "@UTF8
@Begin
@Languages:	eng, spa
@Participants:	CHI Target_Child
@ID:	eng|corpus|CHI|2;06.|male|||Target_Child|||
*CHI:	hola@s amiga@s .
%mor:	n|hola n|amiga .
@End
";

const WHOLE_UTTERANCE_PRECODE_CHAT: &str = "@UTF8
@Begin
@Languages:	eng, spa
@Participants:	CHI Target_Child
@ID:	eng|corpus|CHI|2;06.|male|||Target_Child|||
*CHI:	[- spa] hola amiga .
%mor:	n|hola n|amiga .
@End
";

/// A single-word utterance whose one word carries `@s`. E255 deliberately
/// fires here and `debug fix-s` deliberately rewrites it to the `[- spa]`
/// precode (maintainer reassessment, 2026-07-30): linguistically one word
/// is a judgment call, but the Batchalign morphotag pipeline routes
/// precoded utterances wholesale to the right Stanza model, while its L2
/// `@s` splice machinery assumes an `@s` span is a proper SUBSET of the
/// utterance, so the precode coding is the operationally correct form for
/// a whole-utterance switch of any length, one word included.
const SINGLE_WORD_SWITCH_CHAT: &str = "@UTF8
@Begin
@Languages:	eng, spa
@Participants:	CHI Target_Child
@ID:	eng|corpus|CHI|2;06.|male|||Target_Child|||
*CHI:	si@s .
%mor:	co|si .
@End
";

/// What `debug fix-s` must turn [`SINGLE_WORD_SWITCH_CHAT`] into.
const SINGLE_WORD_PRECODE_CHAT: &str = "@UTF8
@Begin
@Languages:	eng, spa
@Participants:	CHI Target_Child
@ID:	eng|corpus|CHI|2;06.|male|||Target_Child|||
*CHI:	[- spa] si .
%mor:	co|si .
@End
";

const MISSING_EXPLICIT_LANGUAGE_HEADER_CHAT: &str = "@UTF8
@Begin
@Languages:	eng
@Participants:	CHI Target_Child
@ID:	eng|corpus|CHI|2;06.|male|||Target_Child|||
*CHI:	hola@s:spa friend .
%mor:	n|hola n|friend .
@End
";

const APPENDED_EXPLICIT_LANGUAGE_HEADER_CHAT: &str = "@UTF8
@Begin
@Languages:	eng, spa
@Participants:	CHI Target_Child
@ID:	eng|corpus|CHI|2;06.|male|||Target_Child|||
*CHI:	hola@s:spa friend .
%mor:	n|hola n|friend .
@End
";

fn assert_manifest_contracts(
    family: SurfaceFamily,
    command: &str,
    expectations: &[CoverageExpectation],
) {
    let group = surface_group(family);
    assert!(
        group.commands.contains(&command),
        "{family:?} manifest is missing representative command `{command}`"
    );
    for expectation in expectations {
        assert!(
            group.coverage.contains(expectation),
            "{family:?} manifest is missing {:?} coverage",
            expectation
        );
    }
}

fn run_command(harness: &CliHarness, args: &[&str]) -> Result<Output, TestError> {
    harness.run_output(args)
}

fn run_path_command(
    harness: &CliHarness,
    prefix: &[&str],
    path: &Path,
    suffix: &[&str],
) -> Result<Output, TestError> {
    let mut cmd = harness.chatter_cmd();
    cmd.args(prefix);
    cmd.arg(path);
    cmd.args(suffix);
    Ok(cmd.output()?)
}

pub(crate) enum CacheClearAction {
    Preview,
    Apply,
}

pub(crate) fn run_prefix_clear(
    harness: &CliHarness,
    prefix: &Path,
    mode: CacheClearAction,
) -> Result<Output, TestError> {
    let mut args = vec![
        OsString::from("cache"),
        OsString::from("clear"),
        OsString::from("--prefix"),
        prefix.as_os_str().to_os_string(),
    ];
    match mode {
        CacheClearAction::Preview => {}
        CacheClearAction::Apply => args.push(OsString::from("--apply")),
    }
    Ok(harness.chatter_cmd().args(args).output()?)
}

pub(crate) fn cache_stats_json(harness: &CliHarness) -> Result<Value, TestError> {
    let stats = run_command(harness, &["cache", "stats", "--format", "json"])?;
    assert_success(&stats, "cache stats --format json");
    parse_json(&stats)
}

/// Guards: Language rewrite publishes exact bytes for three source policies
/// Kind: journey
/// Not a type: CliHarness owns the admitted executable and isolated cache/home roots.
///   CompletedValidation now binds native exit status, all decoded records and one summary, and
///   only a consuming singleton transition exposes file(). The closed Rewrite matrix derives each
///   source and expected output together, consolidating three writer journeys. Whole-utterance,
///   single-word and missing-declaration inputs must reach the real apply command and publish the
///   three authored outputs. Typed fixture selection cannot prove native argument wiring and actual
///   replacement bytes.
/// State: [chatter-command-matrix-tests-state]
/// Concurrency: [chatter-command-matrix-tests-isolation]
#[test]
fn debug_fix_s_rewrites_whole_utterance_switch_in_place() -> Result<(), TestError> {
    enum Rewrite {
        WholeUtterance,
        SingleWord,
        MissingDeclaration,
    }
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    for case in [
        Rewrite::WholeUtterance,
        Rewrite::SingleWord,
        Rewrite::MissingDeclaration,
    ] {
        let (name, source, expected) = match case {
            Rewrite::WholeUtterance => (
                "whole.cha",
                WHOLE_UTTERANCE_SHORTCUT_CHAT,
                WHOLE_UTTERANCE_PRECODE_CHAT,
            ),
            Rewrite::SingleWord => (
                "single.cha",
                SINGLE_WORD_SWITCH_CHAT,
                SINGLE_WORD_PRECODE_CHAT,
            ),
            Rewrite::MissingDeclaration => (
                "declaration.cha",
                MISSING_EXPLICIT_LANGUAGE_HEADER_CHAT,
                APPENDED_EXPLICIT_LANGUAGE_HEADER_CHAT,
            ),
        };
        let file = write_fixture(dir.path(), name, source)?;
        let output = run_path_command(
            &harness,
            &["experimental", "transform", "language-runs", "--apply"],
            &file,
            &[],
        )?;
        assert_success(&output, "apply language rewrite");
        assert_eq!(fs::read_to_string(file)?, expected, "{name}");
    }
    Ok(())
}

/// Guards: An already-correct language file preserves bytes and modification time
/// Kind: contract
/// Not a type: CliHarness owns the admitted executable and isolated cache/home roots.
///   CompletedValidation now binds native exit status, all decoded records and one summary, and
///   only a consuming singleton transition exposes file(). The closed Rewrite matrix derives each
///   source and expected output together, consolidating three writer journeys. The actual apply
///   command must leave a predated filesystem timestamp intact. Explicitly setting that timestamp
///   replaces a one-second sleep and prevents filesystem timestamp granularity from hiding a
///   rewrite.
/// State: [chatter-command-matrix-tests-state]
/// Concurrency: [chatter-command-matrix-tests-isolation]
#[test]
fn debug_fix_s_leaves_already_correct_file_unmodified() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let file_path = write_fixture(
        dir.path(),
        "already-fixed.cha",
        WHOLE_UTTERANCE_PRECODE_CHAT,
    )?;

    // Setting a file time needs write access on Windows.
    fs::File::options()
        .write(true)
        .open(&file_path)?
        .set_modified(std::time::UNIX_EPOCH + Duration::from_secs(1_000_000))?;
    let before_modified = fs::metadata(&file_path)?.modified()?;

    let output = run_path_command(
        &harness,
        &["experimental", "transform", "language-runs", "--apply"],
        &file_path,
        &[],
    )?;
    assert_success(&output, "debug fix-s no-op");

    let after_modified = fs::metadata(&file_path)?.modified()?;
    let content = fs::read_to_string(&file_path)?;
    assert_eq!(content, WHOLE_UTTERANCE_PRECODE_CHAT);
    assert_eq!(
        before_modified, after_modified,
        "fix-s should not rewrite files that need no changes"
    );
    Ok(())
}

/// Guards: Native validation reports E255 for a whole single-word switch
/// Kind: contract
/// Not a type: CliHarness owns the admitted executable and isolated cache/home roots.
///   CompletedValidation now binds native exit status, all decoded records and one summary, and
///   only a consuming singleton transition exposes file(). The closed Rewrite matrix derives each
///   source and expected output together, consolidating three writer journeys. Actual native exit
///   failure and rendered E255 must both occur for the authored single-word source, exercising
///   command routing and user-visible diagnostic output.
/// State: [chatter-command-matrix-tests-state]
/// Concurrency: [chatter-command-matrix-tests-isolation]
#[test]
fn validate_flags_single_word_language_switch_with_e255() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let file_path = write_fixture(
        dir.path(),
        "single-word-switch.cha",
        SINGLE_WORD_SWITCH_CHAT,
    )?;

    let output = run_path_command(&harness, &["validate"], &file_path, &["--refresh-cache"])?;
    assert_failure(&output, "single-word switch validation");
    let text = combined_output(&output);
    assert!(
        text.contains("E255"),
        "E255 fires on a single-word whole-utterance @s switch (the precode \
         coding is the operationally correct form for Batchalign morphotag \
         routing), got:\n{text}"
    );
    Ok(())
}

/// Guards: One-file JSON streams report the actual cache miss then hit
/// Kind: journey
/// Not a type: CliHarness owns the admitted executable and isolated cache/home roots.
///   CompletedValidation now binds native exit status, all decoded records and one summary, and
///   only a consuming singleton transition exposes file(). The closed Rewrite matrix derives each
///   source and expected output together, consolidating three writer journeys. Two native runs over
///   one unchanged source must carry the same path and valid status, with exact miss and hit
///   summary counters. The consuming stream owner proves unique file and summary association before
///   policy assertions.
/// State: [chatter-command-matrix-tests-state]
/// Concurrency: [chatter-command-matrix-tests-isolation]
#[test]
fn validate_matrix_single_file_json_reports_cached_state() -> Result<(), TestError> {
    assert_manifest_contracts(
        SurfaceFamily::Validation,
        "validate",
        &[
            CoverageExpectation::OptionMatrix,
            CoverageExpectation::StatefulPath,
        ],
    );

    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let file_path = write_fixture(dir.path(), "sample.cha", VALID_CHAT)?;

    let first =
        CompletedValidation::admit(harness.run_validate(&file_path, &["--format", "json"])?)?
            .into_single()?;
    assert_success(first.output(), "first validate --format json");
    let first_file = first.file();
    let first_summary = first.summary();
    assert_eq!(first_file["status"].as_str(), Some("valid"));
    assert_eq!(first_file["file"].as_str(), file_path.to_str());
    assert_eq!(first_file["cache_hit"].as_bool(), Some(false));
    assert_eq!(first_summary["cache_hits"].as_u64(), Some(0));
    assert_eq!(first_summary["cache_misses"].as_u64(), Some(1));

    let second =
        CompletedValidation::admit(harness.run_validate(&file_path, &["--format", "json"])?)?
            .into_single()?;
    assert_success(second.output(), "second validate --format json");
    let second_file = second.file();
    let second_summary = second.summary();
    assert_eq!(second_file["status"].as_str(), Some("valid"));
    assert_eq!(second_file["file"].as_str(), file_path.to_str());
    assert_eq!(second_file["cache_hit"].as_bool(), Some(true));
    assert_eq!(second_summary["cache_hits"].as_u64(), Some(1));
    assert_eq!(second_summary["cache_misses"].as_u64(), Some(0));

    Ok(())
}

/// Guards: Directory JSON streams retain discovered files and complete cache counters
/// Kind: journey
/// Not a type: CliHarness owns the admitted executable and isolated cache/home roots.
///   CompletedValidation now binds native exit status, all decoded records and one summary, and
///   only a consuming singleton transition exposes file(). The closed Rewrite matrix derives each
///   source and expected output together, consolidating three writer journeys. Actual recursive
///   discovery must emit both valid file records and a complete summary, then report two persisted
///   SQLite hits on the next process. Admitted stream structure cannot prove filesystem discovery
///   or persistence.
/// State: [chatter-command-matrix-tests-state]
/// Concurrency: [chatter-command-matrix-tests-isolation]
#[test]
fn validate_matrix_directory_json_stream_reports_summary_and_cache_hits() -> Result<(), TestError> {
    assert_manifest_contracts(
        SurfaceFamily::Validation,
        "validate",
        &[
            CoverageExpectation::OptionMatrix,
            CoverageExpectation::StatefulPath,
        ],
    );

    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let corpus = dir.path().join("corpus");
    fs::create_dir_all(&corpus)?;
    write_fixture(&corpus, "a.cha", VALID_CHAT)?;
    write_fixture(&corpus, "nested/b.cha", SECOND_VALID_CHAT)?;

    let first = CompletedValidation::admit(harness.run_validate(&corpus, &["--format", "json"])?)?;
    assert_success(first.output(), "first directory validate --format json");
    let first_summary = first.summary();
    let first_file_events = first.files();
    assert_eq!(first_file_events.len(), 2);
    assert!(
        first_file_events
            .iter()
            .all(|event| event["status"].as_str() == Some("valid"))
    );
    assert!(
        first_file_events
            .iter()
            .all(|event| event["cache_hit"].as_bool() == Some(false))
    );
    assert_eq!(first_summary["total_files"].as_u64(), Some(2));
    assert_eq!(first_summary["valid"].as_u64(), Some(2));
    assert_eq!(first_summary["invalid"].as_u64(), Some(0));
    assert_eq!(first_summary["cache_hits"].as_u64(), Some(0));
    assert_eq!(first_summary["cache_misses"].as_u64(), Some(2));
    assert_eq!(first_summary["outcome"].as_str(), Some("complete"));

    let second = CompletedValidation::admit(harness.run_validate(&corpus, &["--format", "json"])?)?;
    assert_success(second.output(), "second directory validate --format json");
    let second_summary = second.summary();
    let second_file_events = second.files();
    assert_eq!(second_file_events.len(), 2);
    assert!(
        second_file_events
            .iter()
            .all(|event| event["cache_hit"].as_bool() == Some(true))
    );
    assert_eq!(second_summary["cache_hits"].as_u64(), Some(2));
    assert_eq!(second_summary["cache_misses"].as_u64(), Some(0));
    assert_eq!(second_summary["cache_hit_rate"].as_f64(), Some(100.0));

    Ok(())
}

/// Guards: Audit publication carries exact findings while leaving the cache absent
/// Kind: journey
/// Not a type: CliHarness owns the admitted executable and isolated cache/home roots.
///   CompletedValidation now binds native exit status, all decoded records and one summary, and
///   only a consuming singleton transition exposes file(). The closed Rewrite matrix derives each
///   source and expected output together, consolidating three writer journeys. The native
///   mixed-corpus audit must publish the actual E321 and E502 records at the authored line and
///   EOF byte column once even when the same file is also supplied as an argument. The
///   summary must count the runner's two distinct inputs and leave the SQLite database absent.
/// State: [chatter-command-matrix-tests-state]
/// Concurrency: [chatter-command-matrix-tests-isolation]
#[test]
fn validate_matrix_audit_mode_writes_jsonl_without_cache_writes() -> Result<(), TestError> {
    assert_manifest_contracts(
        SurfaceFamily::Validation,
        "validate",
        &[
            CoverageExpectation::OptionMatrix,
            CoverageExpectation::StatefulPath,
        ],
    );

    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let corpus = dir.path().join("audit-corpus");
    fs::create_dir_all(&corpus)?;
    write_fixture(&corpus, "good.cha", VALID_CHAT)?;
    let damaged = include_str!("../../../../spec/rules/E321/unparsable-last-line.cha");
    write_fixture(&corpus, "bad.cha", damaged)?;
    let audit_path = dir.path().join("audit.jsonl");

    let mut cmd = harness.chatter_cmd();
    cmd.arg("validate")
        .arg(&corpus)
        .arg(corpus.join("bad.cha"))
        .arg("--audit")
        .arg(&audit_path);
    let output = cmd.output()?;

    assert_failure(&output, "validate --audit on invalid corpus");
    let stdout = stdout_string(&output);
    assert!(stdout.contains("VALIDATION AUDIT SUMMARY"));
    assert!(stdout.contains("Total files processed: 2"), "{stdout}");
    assert!(stdout.contains("Files that failed: 1 (50.0%)"), "{stdout}");
    assert!(stdout.contains("Detailed errors written to"));
    assert!(
        stdout.contains(
            audit_path
                .to_str()
                .expect("temporary audit path should be valid UTF-8")
        )
    );
    assert!(audit_path.exists(), "audit output file should be created");

    let audit_records = crate::common::parse_json_lines(&fs::read(&audit_path)?)?;

    let [rejected, missing_end] = audit_records.as_slice() else {
        panic!("expected two records for the damaged terminal turn: {audit_records:?}");
    };
    for finding in [rejected, missing_end] {
        assert_eq!(
            finding["file"]
                .as_str()
                .map(|path| path.ends_with("bad.cha")),
            Some(true)
        );
        assert_eq!(finding["severity"].as_str(), Some("Error"));
        assert_eq!(finding["line"].as_u64(), Some(8));
    }
    assert_eq!(rejected["code"].as_str(), Some("E321"));
    assert_eq!(rejected["column"].as_u64(), Some(1));
    assert_eq!(missing_end["code"].as_str(), Some("E502"));
    assert_eq!(missing_end["column"].as_u64(), Some(21));

    // The audit only reads the cache, and with none it made none: stats
    // finds no database (and, since it only reads too, makes none either).
    let stats = cache_stats_json(&harness)?;
    assert_eq!(stats["database"].as_str(), Some("absent"), "{stats}");

    Ok(())
}

/// A file-size limit makes the final buffered flush fail on Unix, including
/// macOS where /dev/full is unavailable. Only this child inherits the limit.
#[cfg(unix)]
/// Guards: A real flush failure preserves previous reports without completion claims
/// Kind: contract
/// Not a type: CliHarness owns the admitted executable and isolated cache/home roots.
///   CompletedValidation now binds native exit status, all decoded records and one summary, and
///   only a consuming singleton transition exposes file(). The closed Rewrite matrix derives each
///   source and expected output together, consolidating three writer journeys. The child alone
///   receives a zero file-size limit. Actual write failure must keep new output absent or preserve
///   existing bytes and refuse both success messages. The shared Write double covers pure failure
///   decisions, while this qualifies real buffered filesystem failure.
/// State: [chatter-command-matrix-tests-state]
/// Concurrency: [chatter-command-matrix-tests-isolation]
#[test]
fn validate_matrix_audit_flush_failure_never_claims_report_completion() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let input = write_fixture(dir.path(), "bad.cha", INVALID_CHAT_MISSING_END)?;
    let report = dir.path().join("audit.jsonl");
    for previous in [None, Some("retained previous report")] {
        if let Some(previous) = previous {
            fs::write(&report, previous)?;
        }
        let base = harness.chatter_cmd();
        let mut command = std::process::Command::new("/bin/sh");
        command.args([
            "-c",
            "trap '' XFSZ; ulimit -f 0 || exit 90; exec \"$@\"",
            "audit-limit",
        ]);
        command.arg(base.get_program());
        for (name, value) in base.get_envs() {
            match value {
                Some(value) => {
                    command.env(name, value);
                }
                None => {
                    command.env_remove(name);
                }
            }
        }
        let output = command
            .arg("validate")
            .arg(&input)
            .arg("--audit")
            .arg(&report)
            .output()?;
        assert_eq!(
            output.status.code(),
            Some(1),
            "{}",
            combined_output(&output)
        );
        assert!(
            stderr_string(&output).contains("could not be written"),
            "{}",
            combined_output(&output)
        );
        let stdout = stdout_string(&output);
        assert!(!stdout.contains("Detailed errors written to"), "{stdout}");
        assert!(!stdout.contains("VALIDATION AUDIT SUMMARY"), "{stdout}");
        match previous {
            Some(previous) => assert_eq!(fs::read_to_string(&report)?, previous),
            None => assert!(
                !report.exists(),
                "failed staged output must remain unpublished"
            ),
        }
    }
    Ok(())
}

/// Guards: A stopped validation run withholds staged audit publication
/// Kind: journey
/// Not a type: CliHarness owns the admitted executable and isolated cache/home roots.
///   CompletedValidation now binds native exit status, all decoded records and one summary, and
///   only a consuming singleton transition exposes file(). The closed Rewrite matrix derives each
///   source and expected output together, consolidating three writer journeys. Actual jobs-one
///   max-errors-one execution over twenty invalid files must leave the previous report intact and
///   issue the withheld-publication diagnostic. A finished writer alone cannot prove the current
///   run ended completely.
/// State: [chatter-command-matrix-tests-state]
/// Concurrency: [chatter-command-matrix-tests-isolation]
#[test]
fn validate_matrix_audit_stopped_run_preserves_report() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let corpus = dir.path().join("corpus");
    fs::create_dir(&corpus)?;
    for number in 0..20 {
        write_fixture(
            &corpus,
            &format!("bad-{number}.cha"),
            INVALID_CHAT_MISSING_END,
        )?;
    }
    let report = dir.path().join("audit.jsonl");
    fs::write(&report, "retained previous report")?;
    let output = harness
        .chatter_cmd()
        .arg("validate")
        .arg(&corpus)
        .args(["--jobs", "1", "--max-errors", "1", "--audit"])
        .arg(&report)
        .output()?;
    assert_failure(&output, "stopped audit");
    assert!(
        stderr_string(&output).contains("staged report was not published"),
        "{}",
        combined_output(&output)
    );
    assert_eq!(fs::read_to_string(report)?, "retained previous report");
    assert!(!stdout_string(&output).contains("Detailed errors written to"));
    Ok(())
}

/// Guards: Empty discovery leaves audit output absent without completion claims
/// Kind: contract
/// Not a type: CliHarness owns the admitted executable and isolated cache/home roots.
///   CompletedValidation now binds native exit status, all decoded records and one summary, and
///   only a consuming singleton transition exposes file(). The closed Rewrite matrix derives each
///   source and expected output together, consolidating three writer journeys. Real empty-directory
///   discovery and command conclusion must return failure and leave the report absent, exercising
///   the external no-work path beyond admitted destination types.
/// State: [chatter-command-matrix-tests-state]
/// Concurrency: [chatter-command-matrix-tests-isolation]
#[test]
fn validate_matrix_audit_nothing_found_leaves_report_absent() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let corpus = dir.path().join("empty");
    fs::create_dir(&corpus)?;
    let report = dir.path().join("audit.jsonl");
    let output = harness
        .chatter_cmd()
        .arg("validate")
        .arg(corpus)
        .arg("--audit")
        .arg(&report)
        .output()?;
    assert_failure(&output, "empty audit");
    assert!(!report.exists());
    assert!(!stdout_string(&output).contains("Detailed errors written to"));
    Ok(())
}

/// Guards: Stats preview prefix clear and full clear report exact persisted row transitions.
/// Kind: journey
/// Not a type: Typed Preview/Apply selection reaches the real command, while admitted path
///   discovery and cache identity own row selection before storage effects. The real SQLite-backed
///   two-prefix journey must preserve rows on preview remove one prefix then clear all and render
///   actual text and JSON metadata.
/// State: One isolated harness and two temporary corpus directories are required to observe actual
///   child commands SQLite persistence and reported metadata.
/// Concurrency: Unique harness home cache and source paths isolate every child process. Requests
///   run sequentially so each observed row count belongs to the previous completed transition.
#[test]
fn cache_matrix_stats_and_clear_commands_track_state() -> Result<(), TestError> {
    assert_manifest_contracts(
        SurfaceFamily::Cache,
        "cache",
        &[
            CoverageExpectation::OptionMatrix,
            CoverageExpectation::StatefulPath,
        ],
    );

    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let corpus_a = dir.path().join("corpus-a");
    let corpus_b = dir.path().join("corpus-b");
    fs::create_dir_all(&corpus_a)?;
    fs::create_dir_all(&corpus_b)?;
    let file_a = write_fixture(&corpus_a, "a.cha", VALID_CHAT)?;
    let file_b = write_fixture(&corpus_b, "b.cha", SECOND_VALID_CHAT)?;

    let validate_a = harness.run_validate(&file_a, &[])?;
    let validate_b = harness.run_validate(&file_b, &[])?;
    assert_success(&validate_a, "validate cache fixture A");
    assert_success(&validate_b, "validate cache fixture B");

    let text_stats = run_command(&harness, &["cache", "stats"])?;
    assert_success(&text_stats, "populated cache text stats");
    let text = stdout_string(&text_stats);
    for heading in ["Cache Statistics", "Cache Directory:", "Total Entries:"] {
        assert!(text.contains(heading), "{text}");
    }
    let initial_stats = cache_stats_json(&harness)?;
    assert_eq!(initial_stats["total_entries"].as_u64(), Some(2));
    let cache_dir = PathBuf::from(
        initial_stats["cache_dir"]
            .as_str()
            .expect("cache stats should report a cache directory"),
    );
    assert!(
        cache_dir.starts_with(harness.home_dir())
            || cache_dir.starts_with(harness.xdg_cache_home()),
        "cache directory {cache_dir:?} should stay inside the isolated harness roots"
    );
    // A number only when the database file exists; `null` means no file,
    // never a zero size. Validation has just written this cache's file.
    assert!(
        initial_stats["cache_size_bytes"]
            .as_u64()
            .is_some_and(|size| size > 0),
        "a cache with a file reports its size: {initial_stats}"
    );
    // UTC, `Z`, exactly three fractional digits: `2026-09-28T16:00:00.000Z`.
    let last_modified = initial_stats["last_modified"]
        .as_str()
        .expect("a cache with a file reports when it changed");
    assert_eq!(
        last_modified.len(),
        "2026-09-28T16:00:00.000Z".len(),
        "{last_modified}"
    );
    assert!(
        last_modified.ends_with('Z') && last_modified.as_bytes()[19] == b'.',
        "{last_modified}"
    );

    let dry_run = run_prefix_clear(&harness, &corpus_a, CacheClearAction::Preview)?;
    assert_success(&dry_run, "cache clear --prefix --dry-run");
    // The dry run counts what the prefix selects: corpus A's one entry.
    assert!(
        stdout_string(&dry_run).contains("Would clear 1 cache entries matching prefix"),
        "{}",
        stdout_string(&dry_run)
    );
    let stats_after_dry_run = cache_stats_json(&harness)?;
    assert_eq!(stats_after_dry_run["total_entries"].as_u64(), Some(2));

    let clear_prefix = run_prefix_clear(&harness, &corpus_a, CacheClearAction::Apply)?;
    assert_success(&clear_prefix, "cache clear --prefix");
    assert!(stdout_string(&clear_prefix).contains("Cleared"));
    let stats_after_prefix = cache_stats_json(&harness)?;
    assert_eq!(stats_after_prefix["total_entries"].as_u64(), Some(1));

    let clear_all = run_command(&harness, &["cache", "clear", "--all", "--apply"])?;
    assert_success(&clear_all, "cache clear --all");
    let final_stats = cache_stats_json(&harness)?;
    assert_eq!(final_stats["total_entries"].as_u64(), Some(0));

    Ok(())
}

/// Guards: Raw invalid cache selector arguments produce usage refusals
/// Kind: boundary
/// Not a type: CliHarness owns the admitted executable and isolated cache/home roots.
///   CompletedValidation now binds native exit status, all decoded records and one summary, and
///   only a consuming singleton transition exposes file(). The closed Rewrite matrix derives each
///   source and expected output together, consolidating three writer journeys. External missing and
///   conflicting argv selectors must reach clap rejection with exact selector guidance. The closed
///   admitted cache mode cannot represent these raw invalid argument strings.
/// State: [chatter-command-matrix-tests-state]
/// Concurrency: [chatter-command-matrix-tests-isolation]
#[test]
fn cache_matrix_invalid_clear_selector_cases_fail_fast() -> Result<(), TestError> {
    assert_manifest_contracts(
        SurfaceFamily::Cache,
        "cache",
        &[
            CoverageExpectation::OptionMatrix,
            CoverageExpectation::StatefulPath,
        ],
    );

    struct InvalidCacheCase {
        name: &'static str,
        args: Vec<OsString>,
        expected_stderr: &'static str,
    }

    let harness = CliHarness::new()?;
    let dir = tempdir()?;
    let prefix = dir.path().join("prefix");

    let cases = vec![
        InvalidCacheCase {
            name: "missing selector",
            args: vec![OsString::from("cache"), OsString::from("clear")],
            expected_stderr: "<--all|--prefix <PREFIX>>",
        },
        InvalidCacheCase {
            name: "conflicting selectors",
            args: vec![
                OsString::from("cache"),
                OsString::from("clear"),
                OsString::from("--all"),
                OsString::from("--prefix"),
                prefix.as_os_str().to_os_string(),
            ],
            expected_stderr: "cannot be used with '--prefix <PREFIX>'",
        },
    ];

    for case in cases {
        let output = harness.chatter_cmd().args(case.args).output()?;
        assert_failure(&output, case.name);
        assert!(
            stderr_string(&output).contains(case.expected_stderr),
            "{} stderr should mention `{}`\nactual stderr:\n{}",
            case.name,
            case.expected_stderr,
            stderr_string(&output)
        );
    }

    Ok(())
}
