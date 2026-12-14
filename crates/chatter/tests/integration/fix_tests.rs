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

//! CLI-boundary tests for `chatter fix`: the batch-safety tiering that is
//! the whole point of the command, and byte-identity for a broken region
//! elsewhere in the file.
//!
//! Fixtures here are deliberately hand-built rather than pulled from
//! `corpus/reference/`: each one exists to make one exact, named diagnostic
//! fire, and every fixture below was verified against a real `chatter
//! validate` run before being pinned into an assertion here, per the
//! project rule against assuming which code a construct triggers.

use std::fs;
use std::path::PathBuf;

use talkbank_parser_tests::test_error::TestError;

use crate::common::{CliHarness, write_fixture};

/// One owner keeps the child environment and its written source associated.
struct FixFixture {
    harness: CliHarness,
    path: PathBuf,
}

impl FixFixture {
    fn write(name: &str, contents: &str) -> Result<Self, TestError> {
        let harness = CliHarness::new()?;
        let path = write_fixture(harness.home_dir(), name, contents)?;
        Ok(Self { harness, path })
    }

    fn run(&self, flags: &[&str]) -> Result<std::process::Output, TestError> {
        Ok(self
            .harness
            .chatter_cmd()
            .arg("fix")
            .arg(&self.path)
            .args(flags)
            .output()?)
    }

    fn validate(&self) -> Result<std::process::Output, TestError> {
        self.harness.run_validate(&self.path, &["--refresh-cache"])
    }

    fn contents(&self) -> Result<String, TestError> {
        Ok(fs::read_to_string(&self.path)?)
    }
}

/// The authored E241 recovery control supplies two structurally owned
/// utterances: the first is clean; malformed morphology taints only the second.
const PARTIAL_FIXTURE: &str =
    include_str!("../../../../spec/rules/E241/xx-before-an-utterance-with-a-broken-mor-tier.cha");

/// A single clean utterance carrying one `BatchSafety::Mechanical`
/// diagnostic (E241 `IllegalUntranscribed`, `"xx"` is not legal) and one
/// `BatchSafety::Semantic` diagnostic (E259 `CommaAfterNonSpokenContent`,
/// the leading comma has no spoken word before it in the utterance).
///
/// Verified against `chatter validate`: exactly E241 and E259 fire, and no
/// other code does, so bare `--apply` versus `--apply --code E259` gates
/// on exactly these two, with no other diagnostic muddying either result.
const MECHANICAL_AND_SEMANTIC_FIXTURE: &str = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Child\n@ID:\teng|test|CHI|||||Child|||\n*CHI:\t, xx .\n@End\n";

// Test concurrency chatter-fix-tests-isolation: unique directories and awaited children; no global
// environment mutation or canonical fixture writes.

// Test state chatter-fix-tests-state: each fixture owns isolated home/cache and real source path;
// publication/content checks reread actual bytes. Read-only case alone changes owned file mode and
// restores it before assertions.

/// Naming E305 is not permission to choose one of its authored alternatives.
/// Guards: explicit E305 remains ambiguous and publishes no repair
/// Kind: journey
/// Not a type: FixFixture owns one written source and child environment and passes Path directly
///   without a UTF-8 argv conversion; production diagnosis/selection/verified splice and
///   publication are consuming phase owners. Code selection does not resolve actual semantic
///   alternatives and CLI must report that choice.
/// State: [chatter-fix-tests-state]
/// Concurrency: [chatter-fix-tests-isolation]
#[test]
fn an_explicit_ambiguous_code_is_reported_and_never_written() -> Result<(), TestError> {
    let source = include_str!("../../../../spec/rules/E305/delete-only-turn-1-s-terminator.cha");
    let fixture = FixFixture::write("alternatives.cha", source)?;
    let output = fixture.run(&["--apply", "--code", "E305"])?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fixture.contents()?, source);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("skip E305: ambiguous, several valid fixes"),
        "{stdout}"
    );
    assert!(stdout.contains("0 fix(es) applied"), "{stdout}");
    Ok(())
}

/// The ruling, at the CLI boundary: a broken region must not block a fix
/// elsewhere, and must itself come out byte-identical.
/// Guards: clean recovery domain is repaired while malformed neighboring domain stays
///   byte-identical
/// Kind: journey
/// Not a type: FixFixture owns one written source and child environment and passes Path directly
///   without a UTF-8 argv conversion; production diagnosis/selection/verified splice and
///   publication are consuming phase owners. Actual parser domain geometry and native publication
///   must preserve untouched rejected source.
/// State: [chatter-fix-tests-state]
/// Concurrency: [chatter-fix-tests-isolation]
#[test]
fn a_broken_region_does_not_block_a_fix_elsewhere() -> Result<(), TestError> {
    use talkbank_model::{ErrorCollector, ParseHealthState};
    let parser = talkbank_parser::TreeSitterParser::new()
        .map_err(|error| TestError::Failure(error.to_string()))?;
    let errors = ErrorCollector::new();
    let file = parser.parse_chat_file_streaming(PARTIAL_FIXTURE, &errors);
    let utterances: Vec<_> = file.utterances().collect();
    assert_eq!(utterances.len(), 2, "two owned recovery domains");
    assert_eq!(utterances[0].parse_health(), ParseHealthState::Clean);
    assert!(matches!(
        utterances[1].parse_health(),
        ParseHealthState::Tainted(_)
    ));
    let fixture = FixFixture::write("partial.cha", PARTIAL_FIXTURE)?;

    let output = fixture.run(&["--apply"])?;
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let after = fixture.contents()?;
    assert!(
        after.contains("*CHI:\tI said xxx today ."),
        "the clean utterance was not fixed: {after}\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        after.contains("*CHI:\thello .\n%mor no_tab_separator\n"),
        "the broken utterance was rewritten: {after}"
    );
    Ok(())
}

/// A bare `fix` is report mode: it names what it would change and leaves
/// the file byte-identical. `--apply` is the only way to write, so this pins
/// the mapping the hand-written clap parser in `cli/args/fix_mode.rs` owns;
/// no type checks which flag means which mode.
/// Guards: bare fix reports a proposed E241 and preserves original bytes
/// Kind: journey
/// Not a type: FixFixture owns one written source and child environment and passes Path directly
///   without a UTF-8 argv conversion; production diagnosis/selection/verified splice and
///   publication are consuming phase owners. Real command default and write suppression remain
///   user-visible effects.
/// State: [chatter-fix-tests-state]
/// Concurrency: [chatter-fix-tests-isolation]
#[test]
fn a_bare_fix_reports_and_writes_nothing() -> Result<(), TestError> {
    let fixture = FixFixture::write("report.cha", MECHANICAL_AND_SEMANTIC_FIXTURE)?;
    let output = fixture.run(&[])?;
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("would apply") && stdout.contains("E241"),
        "a bare fix did not name what it would change: {stdout}"
    );
    assert_eq!(
        fixture.contents()?,
        MECHANICAL_AND_SEMANTIC_FIXTURE,
        "a bare fix wrote the file"
    );
    Ok(())
}

/// `--dry-run` is gone (a bare `fix` already reports without writing), so
/// clap refuses it as an unknown argument, alone or beside `--apply`, and
/// nothing is written. An old `--apply --dry-run` script must fail loudly
/// rather than have its `--dry-run` ignored and the fixes written.
/// Guards: removed dry-run flag is usage error with or without apply and writes nothing
/// Kind: boundary
/// Not a type: FixFixture owns one written source and child environment and passes Path directly
///   without a UTF-8 argv conversion; production diagnosis/selection/verified splice and
///   publication are consuming phase owners. External argv can request an obsolete selector before
///   typed fix mode admission.
/// State: [chatter-fix-tests-state]
/// Concurrency: [chatter-fix-tests-isolation]
#[test]
fn dry_run_is_an_unknown_argument() -> Result<(), TestError> {
    let fixture = FixFixture::write("refused.cha", MECHANICAL_AND_SEMANTIC_FIXTURE)?;
    for flags in [&["--dry-run"][..], &["--apply", "--dry-run"][..]] {
        let output = fixture.run(flags)?;
        assert_eq!(
            output.status.code(),
            Some(2),
            "{flags:?} is not a usage error: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("unexpected argument '--dry-run'"),
            "{flags:?} was not refused as an unknown argument: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            fixture.contents()?,
            MECHANICAL_AND_SEMANTIC_FIXTURE,
            "{flags:?} wrote the file"
        );
    }
    Ok(())
}

/// An apparent line boundary is not authority to split a recovered domain.
/// Preserve the original regression input and require fail-closed behavior.
/// Guards: unstructured following recovery prevents unsafe partial repair
/// Kind: journey
/// Not a type: FixFixture owns one written source and child environment and passes Path directly
///   without a UTF-8 argv conversion; production diagnosis/selection/verified splice and
///   publication are consuming phase owners. Actual enclosing ownership can be uncertain even when
///   a local lexical edit looks mechanical.
/// State: [chatter-fix-tests-state]
/// Concurrency: [chatter-fix-tests-isolation]
#[test]
fn unstructured_following_content_does_not_license_a_partial_fix() -> Result<(), TestError> {
    // The tier holding the fix target still needs native recovery after it:
    // the shortening never closes.
    let source = "@UTF8\n@Begin\n*CHI:\txx ˈhelˌl(o .\n@End\n";
    let fixture = FixFixture::write("recovered.cha", source)?;
    let output = fixture.run(&["--apply"])?;
    assert!(output.status.success());
    assert_eq!(fixture.contents()?, source);
    assert!(
        String::from_utf8_lossy(&output.stdout)
            .contains("the enclosing utterance needed parser recovery")
    );
    Ok(())
}

/// Bare `--apply` must not touch a semantic code.
/// Guards: orphaned GRA deletion requires explicit E604 and matches authored control
/// Kind: journey
/// Not a type: FixFixture owns one written source and child environment and passes Path directly
///   without a UTF-8 argv conversion; production diagnosis/selection/verified splice and
///   publication are consuming phase owners. Semantic opt-in and exact native output remain
///   policy/publication obligations.
/// State: [chatter-fix-tests-state]
/// Concurrency: [chatter-fix-tests-isolation]
#[test]
fn orphaned_gra_removal_requires_opt_in_and_preserves_other_tiers() -> Result<(), TestError> {
    let source = include_str!("../../../../spec/rules/E604/gra-continued-without-mor.cha");
    let expected = include_str!("../../../../spec/rules/E604/no-gra.cha");
    let fixture = FixFixture::write("orphaned.cha", source)?;
    let preview = fixture.run(&["--apply"])?;
    assert!(preview.status.success());
    assert_eq!(fixture.contents()?, source, "no implicit semantic opt-in");
    let applied = fixture.run(&["--apply", "--code", "E604"])?;
    assert!(
        applied.status.success(),
        "{}",
        String::from_utf8_lossy(&applied.stderr)
    );
    assert_eq!(fixture.contents()?, expected);
    Ok(())
}

/// Bare `--apply` must not touch a semantic code.
/// Guards: implicit apply fixes E241 while retaining/reporting E259
/// Kind: journey
/// Not a type: FixFixture owns one written source and child environment and passes Path directly
///   without a UTF-8 argv conversion; production diagnosis/selection/verified splice and
///   publication are consuming phase owners. Closed safety categories still require the selected
///   user policy to reach actual file effects.
/// State: [chatter-fix-tests-state]
/// Concurrency: [chatter-fix-tests-isolation]
#[test]
fn bare_apply_writes_mechanical_codes_only() -> Result<(), TestError> {
    let fixture = FixFixture::write("mixed.cha", MECHANICAL_AND_SEMANTIC_FIXTURE)?;

    let output = fixture.run(&["--apply"])?;
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let after = fixture.contents()?;
    assert!(
        after.contains("*CHI:\t, xxx ."),
        "expected the mechanical E241 fix applied and the leading comma \
         (the semantic E259 site) left untouched, got: {after}"
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("E259"),
        "the semantic E259 diagnostic was not reported: {stdout}"
    );
    assert!(
        stdout.contains("--code"),
        "the report did not explain how to opt the semantic fix in: {stdout}"
    );
    Ok(())
}

/// Naming the code opts in to the semantic tier.
/// Guards: explicit E259 repairs only that code and leaves unnamed E241
/// Kind: journey
/// Not a type: FixFixture owns one written source and child environment and passes Path directly
///   without a UTF-8 argv conversion; production diagnosis/selection/verified splice and
///   publication are consuming phase owners. Source selection policy must not widen to unrelated
///   eligible repairs.
/// State: [chatter-fix-tests-state]
/// Concurrency: [chatter-fix-tests-isolation]
#[test]
fn naming_a_semantic_code_opts_into_it() -> Result<(), TestError> {
    let fixture = FixFixture::write("mixed.cha", MECHANICAL_AND_SEMANTIC_FIXTURE)?;

    let output = fixture.run(&["--apply", "--code", "E259"])?;
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let after = fixture.contents()?;
    // Not "*CHI:\t xx .": the comma sat directly against the tab that opens
    // the tier, so deleting only the comma byte would leave a space after
    // the tab. That space is extra whitespace (trimmed, never an error since
    // 2026-11-18), but the fix writes the canonical form, which is why the
    // catalog fix widens a tier-initial comma's deletion to consume it too.
    assert!(
        after.contains("*CHI:\txx ."),
        "the semantic E259 fix (comma removal) was not applied cleanly: {after}"
    );
    assert!(
        !after.contains("xxx"),
        "--code E259 must not also apply the un-named E241 fix: {after}"
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("E259"),
        "the opted-in semantic fix was not reported: {stdout}"
    );
    Ok(())
}

/// A typo'd `--code` must FAIL CLOSED, not silently widen the run to every
/// code. Regression for the 2026-05-06-shaped incident this review finding
/// names: `resolve_requested_codes` used to warn and drop an unrecognized
/// value, leaving an empty `HashSet` that the narrowing check read as "no
/// narrowing at all", so `--code E2411` (a typo for `E241`) behaved
/// identically to bare `--apply` and applied every mechanical fix in the
/// file.
/// Guards: E2411 refuses naming the typo and preserves all bytes
/// Kind: boundary
/// Not a type: FixFixture owns one written source and child environment and passes Path directly
///   without a UTF-8 argv conversion; production diagnosis/selection/verified splice and
///   publication are consuming phase owners. Raw code text must cross active code admission before
///   any repair effect.
/// State: [chatter-fix-tests-state]
/// Concurrency: [chatter-fix-tests-isolation]
#[test]
fn typo_code_fails_closed_and_writes_nothing() -> Result<(), TestError> {
    let fixture = FixFixture::write("typo.cha", MECHANICAL_AND_SEMANTIC_FIXTURE)?;

    let output = fixture.run(&["--apply", "--code", "E2411"])?;
    assert!(
        !output.status.success(),
        "a typo'd --code must exit non-zero, not silently widen to every code"
    );

    let after = fixture.contents()?;
    assert_eq!(
        after, MECHANICAL_AND_SEMANTIC_FIXTURE,
        "a typo'd --code must write nothing, not apply the mechanical fix anyway"
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("E2411"),
        "the error must name the offending value: {stderr}"
    );
    Ok(())
}

/// A REAL code that the file simply never fires must select nothing: it is
/// not a typo (so it must not fail closed like the case above), and it must
/// not fall back to "every code" either.
/// Guards: absent selected E316 reports zero changes and preserves source
/// Kind: journey
/// Not a type: FixFixture owns one written source and child environment and passes Path directly
///   without a UTF-8 argv conversion; production diagnosis/selection/verified splice and
///   publication are consuming phase owners. A valid code can have no source finding and cannot
///   license another edit.
/// State: [chatter-fix-tests-state]
/// Concurrency: [chatter-fix-tests-isolation]
#[test]
fn a_real_code_absent_from_the_file_selects_nothing() -> Result<(), TestError> {
    let fixture = FixFixture::write("absent.cha", MECHANICAL_AND_SEMANTIC_FIXTURE)?;

    // E316 UnparsableContent never fires against this fixture.
    let output = fixture.run(&["--apply", "--code", "E316"])?;
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let after = fixture.contents()?;
    assert_eq!(
        after, MECHANICAL_AND_SEMANTIC_FIXTURE,
        "naming a real code the file never fires must not touch the file"
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("0 fix(es) applied across 0 file(s)"),
        "nothing should have been selected: {stdout}"
    );
    Ok(())
}

/// The post-write safety net (the write gate plus the re-parse check in
/// `crates/chatter/src/commands/fix.rs::verify_fix_result`) must not block a
/// legitimate fix, and its own claim that the targeted diagnostic is gone
/// must hold up under an INDEPENDENT `chatter validate` run on the written
/// file, not merely under `fix`'s own report line.
/// Guards: published mechanical repair clears E241 in a separate validation process
/// Kind: journey
/// Not a type: FixFixture owns one written source and child environment and passes Path directly
///   without a UTF-8 argv conversion; production diagnosis/selection/verified splice and
///   publication are consuming phase owners. Post-publication independent file read verifies the
///   actual published artifact rather than retained pre-write proof.
/// State: [chatter-fix-tests-state]
/// Concurrency: [chatter-fix-tests-isolation]
#[test]
fn fixed_file_clears_the_targeted_code_under_independent_validation() -> Result<(), TestError> {
    let fixture = FixFixture::write("mechanical.cha", MECHANICAL_AND_SEMANTIC_FIXTURE)?;

    let fix_output = fixture.run(&["--apply"])?;
    assert!(
        fix_output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&fix_output.stderr)
    );
    let fix_stdout = String::from_utf8_lossy(&fix_output.stdout);
    assert!(
        !fix_stdout.contains("safety check refused"),
        "the post-write safety check refused a legitimate mechanical fix: {fix_stdout}"
    );

    let validate_output = fixture.validate()?;
    let validate_stderr = String::from_utf8_lossy(&validate_output.stderr);
    assert!(
        !validate_stderr.contains("E241"),
        "E241 still fires under independent validation after the fix that was \
         supposed to clear it: {validate_stderr}"
    );
    Ok(())
}

/// A fix that is SELECTED but fails to WRITE is not counted as applied,
/// and it fails the command: `--apply` asked for the file to change and it
/// did not, so the exit status says so to a script.
/// Guards: read-only output refusal reports zero applied fixes and failed command
/// Kind: contract
/// Not a type: FixFixture owns one written source and child environment and passes Path directly
///   without a UTF-8 argv conversion; production diagnosis/selection/verified splice and
///   publication are consuming phase owners. Native permission/write failure occurs after candidate
///   admission and must not create a success count.
/// State: [chatter-fix-tests-state]
/// Concurrency: [chatter-fix-tests-isolation]
#[test]
fn a_failed_write_is_not_counted_and_fails_the_command() -> Result<(), TestError> {
    let fixture = FixFixture::write("readonly.cha", MECHANICAL_AND_SEMANTIC_FIXTURE)?;
    let writable = std::fs::metadata(&fixture.path)?.permissions();
    let mut readonly = writable.clone();
    readonly.set_readonly(true);
    std::fs::set_permissions(&fixture.path, readonly)?;

    let run = fixture.run(&["--apply"]);
    // Restore write permission unconditionally so the harness's temp-dir
    // cleanup can remove the file regardless of how the assertions below
    // turn out.
    std::fs::set_permissions(&fixture.path, writable)?;
    let output = run?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("cannot write"),
        "expected a write-failure error, got stderr: {stderr}"
    );
    assert!(
        stdout.contains("0 fix(es) applied across 0 file(s)"),
        "a failed write must not be counted as applied: {stdout}"
    );
    assert_eq!(
        output.status.code(),
        Some(1),
        "a write failure must fail the command: {stderr}"
    );
    assert!(
        stderr.contains("1 file(s) could not be written"),
        "the run did not say what failed: {stderr}"
    );
    assert_eq!(fixture.contents()?, MECHANICAL_AND_SEMANTIC_FIXTURE);
    Ok(())
}
