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

//! CLI contracts for canonical Phon tiers and their diagnostic suppression.
//!
//! These tests exercise the real `chatter validate` boundary. Only canonical
//! Phon names select structured checks; custom x-prefixed tiers retain text.
//! Suppression names individual codes; the removed group names are refused.

use predicates::prelude::*;
use std::fs;
use talkbank_parser_tests::test_error::TestError;
use tempfile::tempdir;

// ============================================================================
// Fixtures (minimal, well-formed CHAT whose only defect is the named Phon tier)
// ============================================================================

/// Well-formed: stripping `:CODE` from each syllabification unit reproduces the
/// `%mod`/`%pho` word; every `%phoaln` pair concatenates back to `%mod`/`%pho`.
const PHON_CLEAN: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child
@ID:\teng|corpus|CHI|||||Target_Child|||
*CHI:\tcat dog .
%mod:\tkæt dɒɡ
%pho:\tkæt dɒɡ
%modsyl:\tk:Oæ:Nt:C d:Oɒ:Nɡ:C
%phosyl:\tk:Oæ:Nt:C d:Oɒ:Nɡ:C
%phoaln:\tk↔k,æ↔æ,t↔t d↔d,ɒ↔ɒ,ɡ↔ɡ
@End
";

/// `%phosyl` uses `Z`, which is not one of the legal codes O N C L R E A D U.
const PHON_ILLEGAL_CODE: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child
@ID:\teng|corpus|CHI|||||Target_Child|||
*CHI:\tcat dog .
%mod:\tkæt dɒɡ
%pho:\tkæt dɒɡ
%modsyl:\tk:Oæ:Nt:C d:Oɒ:Nɡ:C
%phosyl:\tk:Oæ:Nt:Z d:Oɒ:Nɡ:C
%phoaln:\tk↔k,æ↔æ,t↔t d↔d,ɒ↔ɒ,ɡ↔ɡ
@End
";

/// The one code [`PHON_ILLEGAL_CODE`] reports (the `Z` constituent code).
/// The suppression tests name it, so the file has nothing left to report.
const ONLY_FINDING_OF_PHON_ILLEGAL_CODE: &str = "E736";

/// `U` (Unknown) is a legal syllable-constituent code: a phone may have
/// unidentified syllabification status (confirmed by Phon's maintainers; the spec's
/// "every phone gets a concrete constituent" claim was wrong). Here the actual
/// production marks `/k/` as `U` while the model keeps the concrete onset,
/// exactly the model-vs-actual asymmetry Phon emits. The only difference from
/// `PHON_CLEAN` is the one `:O` that is now `:U`; reconstruction still holds.
const PHON_UNKNOWN_CODE: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child
@ID:\teng|corpus|CHI|||||Target_Child|||
*CHI:\tcat dog .
%mod:\tkæt dɒɡ
%pho:\tkæt dɒɡ
%modsyl:\tk:Oæ:Nt:C d:Oɒ:Nɡ:C
%phosyl:\tk:Uæ:Nt:C d:Oɒ:Nɡ:C
%phoaln:\tk↔k,æ↔æ,t↔t d↔d,ɒ↔ɒ,ɡ↔ɡ
@End
";

/// `%modsyl` first word drops the `t:C` unit, so stripping codes yields `kæ`,
/// which does not reproduce the `%mod` word `kæt`.
const PHON_BAD_RECONSTRUCTION: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child
@ID:\teng|corpus|CHI|||||Target_Child|||
*CHI:\tcat dog .
%mod:\tkæt dɒɡ
%pho:\tkæt dɒɡ
%modsyl:\tk:Oæ:N d:Oɒ:Nɡ:C
%phosyl:\tk:Oæ:Nt:C d:Oɒ:Nɡ:C
%phoaln:\tk↔k,æ↔æ,t↔t d↔d,ɒ↔ɒ,ɡ↔ɡ
@End
";

/// `%phoaln` opens with a `∅↔∅` pair, which is never legal (both sides null).
const PHON_PHOALN_EMPTY_BOTH: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Target_Child
@ID:\teng|corpus|CHI|||||Target_Child|||
*CHI:\tcat dog .
%mod:\tkæt dɒɡ
%pho:\tkæt dɒɡ
%modsyl:\tk:Oæ:Nt:C d:Oɒ:Nɡ:C
%phosyl:\tk:Oæ:Nt:C d:Oɒ:Nɡ:C
%phoaln:\t∅↔∅,k↔k,æ↔æ,t↔t d↔d,ɒ↔ɒ,ɡ↔ɡ
@End
";

/// Owns the directory that makes this authored file path usable. A borrowed
/// path cannot outlive its owner, so fixture cleanup cannot precede a request.
struct PhonFixture {
    directory: tempfile::TempDir,
    path: std::path::PathBuf,
}

impl PhonFixture {
    fn path(&self) -> &std::path::Path {
        &self.path
    }
    fn root(&self) -> &std::path::Path {
        self.directory.path()
    }
}

fn write_fixture(name: &str, body: &str) -> Result<PhonFixture, TestError> {
    let directory = tempdir()?;
    let path = directory.path().join(name);
    fs::write(&path, body)?;
    Ok(PhonFixture { directory, path })
}

// ============================================================================
// Tests
// ============================================================================

// Test concurrency chatter-phon-tier-validation-tests-isolation: each invocation owns its harness
// home XDG cache and temporary files. PhonFixture path borrows retain directory lifetime and
// repeated child requests execute sequentially without global environment mutation.

// Test state chatter-phon-tier-validation-tests-state: each journey requires real CLI processes
// and actual fixture output or audit files to qualify adapter wiring. In-memory Phon semantic
// matrices live in the parser-test suite. Only compiled references are read outside each owned
// temporary tree.

/// Intra-word pauses (`^`, U+005E) on `%modsyl`/`%phosyl` reconstruct
/// cleanly in both legal positions: mid-word (between units) and word-final
/// (after the last unit). The synthetic
/// `corpus/reference/tiers/phon-intra-word-pause.cha` exercises both positions.
/// Before the fix, word-final `^` wrongly errored `MissingColon` (surfaced
/// as E735) and a mid-word `^` silently fused into the following phone.
/// Guards: The CLI accepts intra-word pauses at both supported syllabification positions.
/// Kind: journey
/// Not a type: PhonFixture privately owns the written file and directory and lends its path for the
///   child lifetime. Structured tier variants carry their admitted identities while RuleSelection
///   owns suppression. Each journey retains one isolated CliHarness across its requests. The
///   compiled Phon pause reference must yield one valid file and zero invalid files through actual
///   validation output.
/// State: [chatter-phon-tier-validation-tests-state]
/// Concurrency: [chatter-phon-tier-validation-tests-isolation]
#[test]
fn phon_intra_word_pause_validates() -> Result<(), TestError> {
    let harness = crate::common::CliHarness::new()?;
    let path = crate::common::reference_fixture("corpus/reference/tiers/phon-intra-word-pause.cha");
    harness
        .chatter_cmd()
        .arg("validate")
        .arg(path)
        .assert()
        .success()
        .stdout(predicate::str::contains("Valid: 1"))
        .stdout(predicate::str::contains("Invalid: 0"));
    Ok(())
}

/// A well-formed Phon export validates cleanly with NO flags (validation is on
/// by default). Post-feature this passes because the tiers are parsed and every
/// rule holds, not because they are ignored.
/// Guards: The default CLI validates all structured Phon tiers in a clean export.
/// Kind: journey
/// Not a type: PhonFixture privately owns the written file and directory and lends its path for the
///   child lifetime. Structured tier variants carry their admitted identities while RuleSelection
///   owns suppression. Each journey retains one isolated CliHarness across its requests. Actual cat
///   dog model actual syllable and alignment bytes must be checked without opt-in flags.
/// State: [chatter-phon-tier-validation-tests-state]
/// Concurrency: [chatter-phon-tier-validation-tests-isolation]
#[test]
fn phon_tiers_clean_file_validates() -> Result<(), TestError> {
    let harness = crate::common::CliHarness::new()?;
    let fixture = write_fixture("clean.cha", PHON_CLEAN)?;
    let path = fixture.path();
    harness
        .chatter_cmd()
        .arg("validate")
        .arg(path)
        .assert()
        .success()
        .stdout(predicate::str::contains("Valid: 1"))
        .stdout(predicate::str::contains("Invalid: 0"));
    Ok(())
}

/// An illegal syllable-constituent code on `%phosyl` is rejected by default
/// with E736.
/// Guards: The CLI reports the illegal actual syllable code as E736.
/// Kind: journey
/// Not a type: PhonFixture privately owns the written file and directory and lends its path for the
///   child lifetime. Structured tier variants carry their admitted identities while RuleSelection
///   owns suppression. Each journey retains one isolated CliHarness across its requests. Raw Z
///   constituent bytes must appear as a failed actual JSON validation response.
/// State: [chatter-phon-tier-validation-tests-state]
/// Concurrency: [chatter-phon-tier-validation-tests-isolation]
#[test]
fn phon_phosyl_illegal_code_emits_e736() -> Result<(), TestError> {
    let harness = crate::common::CliHarness::new()?;
    let fixture = write_fixture("illegal.cha", PHON_ILLEGAL_CODE)?;
    let path = fixture.path();
    harness
        .chatter_cmd()
        .arg("validate")
        .arg("--format")
        .arg("json")
        .arg(path)
        .assert()
        .failure()
        .stdout(predicate::str::contains("E736"));
    Ok(())
}

/// `U` (Unknown) is a legal syllable-constituent code (Greg Hedlund,
/// 2026-06-23): the spec's "every phone gets a concrete constituent" claim was
/// wrong. A `:U` on `%phosyl` must validate cleanly, NOT trip E736.
/// Guards: The CLI accepts the explicitly supported unknown syllable constituent U.
/// Kind: journey
/// Not a type: PhonFixture privately owns the written file and directory and lends its path for the
///   child lifetime. Structured tier variants carry their admitted identities while RuleSelection
///   owns suppression. Each journey retains one isolated CliHarness across its requests. The
///   actual-versus-model onset asymmetry must remain accepted through the JSON validation adapter.
/// State: [chatter-phon-tier-validation-tests-state]
/// Concurrency: [chatter-phon-tier-validation-tests-isolation]
#[test]
fn phon_phosyl_unknown_code_validates() -> Result<(), TestError> {
    let harness = crate::common::CliHarness::new()?;
    let fixture = write_fixture("unknown.cha", PHON_UNKNOWN_CODE)?;
    let path = fixture.path();
    harness
        .chatter_cmd()
        .arg("validate")
        .arg("--format")
        .arg("json")
        .arg(path)
        .assert()
        .success()
        .stdout(predicate::str::contains("E736").not());
    Ok(())
}

/// A `%modsyl` word whose stripped phones do not reproduce its `%mod` word is
/// rejected by default with E737.
/// Guards: The CLI reports model syllabification reconstruction failure as E737.
/// Kind: journey
/// Not a type: PhonFixture privately owns the written file and directory and lends its path for the
///   child lifetime. Structured tier variants carry their admitted identities while RuleSelection
///   owns suppression. Each journey retains one isolated CliHarness across its requests. The
///   missing t:C unit must fail the actual request with its intended code.
/// State: [chatter-phon-tier-validation-tests-state]
/// Concurrency: [chatter-phon-tier-validation-tests-isolation]
#[test]
fn phon_modsyl_reconstruction_mismatch_emits_e737() -> Result<(), TestError> {
    let harness = crate::common::CliHarness::new()?;
    let fixture = write_fixture("badrecon.cha", PHON_BAD_RECONSTRUCTION)?;
    let path = fixture.path();
    harness
        .chatter_cmd()
        .arg("validate")
        .arg("--format")
        .arg("json")
        .arg(path)
        .assert()
        .failure()
        .stdout(predicate::str::contains("E737"));
    Ok(())
}

/// A `∅↔∅` alignment pair on `%phoaln` is rejected by default with E739.
/// Guards: The CLI refuses an alignment pair whose two sides are null.
/// Kind: journey
/// Not a type: PhonFixture privately owns the written file and directory and lends its path for the
///   child lifetime. Structured tier variants carry their admitted identities while RuleSelection
///   owns suppression. Each journey retains one isolated CliHarness across its requests. The raw
///   null-to-null pair must produce E739 through the JSON response.
/// State: [chatter-phon-tier-validation-tests-state]
/// Concurrency: [chatter-phon-tier-validation-tests-isolation]
#[test]
fn phon_phoaln_empty_both_emits_e739() -> Result<(), TestError> {
    let harness = crate::common::CliHarness::new()?;
    let fixture = write_fixture("phoaln.cha", PHON_PHOALN_EMPTY_BOTH)?;
    let path = fixture.path();
    harness
        .chatter_cmd()
        .arg("validate")
        .arg("--format")
        .arg("json")
        .arg(path)
        .assert()
        .failure()
        .stdout(predicate::str::contains("E739"));
    Ok(())
}

/// Suppression must reach the `--audit` JSONL sink, not only the human-readable
/// summary. `--suppress` is documented as "suppressed errors are not reported",
/// with no carve-out for bulk audit mode, and an audit stream is precisely where
/// a silent leak does the most damage: it is the machine-readable artifact that
/// downstream tallies and cleanup queues are built from, so a consumer that
/// trusts the flag would silently count suppressed diagnostics as real findings.
///
/// Discovered 2026-07-28 during a full-corpus assessment: a suppressed
/// `--audit` run over a corpus wrote every suppressed record into the JSONL.
/// (The run still fails: suppression hides lines, never the verdict.)
///
/// The fixture's one finding is E736, so that is the code suppressed.
/// Guards: Audit output contains no records for a fully suppressed Phon finding.
/// Kind: journey
/// Not a type: PhonFixture privately owns the written file and directory and lends its path for the
///   child lifetime. Structured tier variants carry their admitted identities while RuleSelection
///   owns suppression. Each journey retains one isolated CliHarness across its requests. The actual
///   audit writer must omit E736 records. Only NotFound admits absence and other read failures
///   propagate. Present bytes undergo strict JSONL admission.
/// State: [chatter-phon-tier-validation-tests-state]
/// Concurrency: [chatter-phon-tier-validation-tests-isolation]
#[test]
fn a_suppressed_code_is_also_absent_from_the_audit_stream() -> Result<(), TestError> {
    let harness = crate::common::CliHarness::new()?;
    let fixture = write_fixture("illegal.cha", PHON_ILLEGAL_CODE)?;
    let path = fixture.path();
    let audit_path = fixture.root().join("audit.jsonl");

    harness
        .chatter_cmd()
        .arg("validate")
        .arg("--suppress")
        .arg(ONLY_FINDING_OF_PHON_ILLEGAL_CODE)
        .arg("--audit")
        .arg(&audit_path)
        .arg(path)
        .assert()
        // Suppression hides the record; the file is still invalid.
        .failure();

    // Absence of the file is an acceptable way to emit nothing.
    let audit = match fs::read_to_string(&audit_path) {
        Ok(audit) => Some(audit),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };
    let leaked = match audit {
        Some(audit) => crate::common::parse_json_lines(audit.as_bytes())?,
        None => Vec::new(),
    };

    assert!(
        leaked.is_empty(),
        "--suppress left {} suppressed diagnostic(s) in the audit stream: {:#?}",
        leaked.len(),
        leaked
    );
    Ok(())
}

/// `--suppress` once took `Vec<String>` matched against code strings, so a
/// value naming no real code silently suppressed nothing and the run still
/// exited 0.
///
/// That is the worst possible outcome for this flag: the user believes they
/// suppressed something, the tool agrees by saying nothing, and a typo in a
/// CI invocation quietly becomes a no-op that nobody notices until the
/// suppressed diagnostics reappear in someone else's run. A suppression that
/// silently does nothing is indistinguishable from one that worked.
///
/// Verified by hand before writing this test: `chatter validate <clean file>
/// --suppress E9999` exits 0 with no diagnostic about `E9999`.
/// Guards: Unknown suppression codes fail with an attributable argument error.
/// Kind: journey
/// Not a type: PhonFixture privately owns the written file and directory and lends its path for the
///   child lifetime. Structured tier variants carry their admitted identities while RuleSelection
///   owns suppression. Each journey retains one isolated CliHarness across its requests. The E9999
///   and notagroup raw CLI values must be refused and named by the actual parser.
/// State: [chatter-phon-tier-validation-tests-state]
/// Concurrency: [chatter-phon-tier-validation-tests-isolation]
#[test]
fn an_unknown_suppress_value_is_rejected_rather_than_silently_ignored() -> Result<(), TestError> {
    let harness = crate::common::CliHarness::new()?;
    let corpus = tempdir()?;

    crate::common::write_fixture(corpus.path(), "all_suppressed.cha", PHON_ILLEGAL_CODE)?;

    // Neither `E9999` nor `notagroup` is a real error code. Each must be refused at argument-parse time, naming the offending value.
    for bogus in ["E9999", "notagroup"] {
        let output = harness.run_validate(corpus.path(), &["--suppress", bogus])?;
        let combined = format!(
            "{}{}",
            crate::common::stdout_string(&output),
            String::from_utf8_lossy(&output.stderr)
        );

        assert!(
            !output.status.success(),
            "--suppress {bogus} names nothing that exists, so the run must fail \
             rather than silently suppress nothing.\noutput was:\n{combined}"
        );
        assert!(
            combined.contains(bogus),
            "the rejection must name the offending value {bogus} so the user can \
             see which one was wrong.\noutput was:\n{combined}"
        );
    }

    Ok(())
}

/// Guards: Both CLI backends warn on custom former Phon tier spellings.
/// Kind: journey
/// Not a type: PhonFixture privately owns the written file and directory and lends its path for the
///   child lifetime. Structured tier variants carry their admitted identities while RuleSelection
///   owns suppression. Each journey retains one isolated CliHarness across its requests. The
///   compiled E771 specimen must succeed with W111 naming all four custom x-prefixed labels.
/// State: [chatter-phon-tier-validation-tests-state]
/// Concurrency: [chatter-phon-tier-validation-tests-isolation]
#[test]
fn former_phon_tiers_are_custom_text_in_each_cli_backend() -> Result<(), TestError> {
    let harness = crate::common::CliHarness::new()?;
    const SOURCE: &str = include_str!(
        "../../../../spec/rules/E771/former-x-prefixed-forms-remain-uninterpreted-custom-tiers.cha"
    );
    let fixture = write_fixture("custom-phon-names.cha", SOURCE)?;
    let path = fixture.path();
    for args in [&[][..], &["--parser", "re2c"][..]] {
        let output = harness
            .chatter_cmd()
            .arg("validate")
            .args(args)
            .arg(path)
            .output()?;
        let rendered = crate::common::combined_output(&output);
        assert!(output.status.success(), "{rendered}");
        assert!(rendered.contains("W111"), "{rendered}");
        for label in ["xmodsyl", "xphosyl", "xphoaln", "xphoint"] {
            assert!(rendered.contains(label), "{rendered}");
        }
    }
    Ok(())
}

/// Real conversion preserves one identity and refuses every embedded identity
/// claim before replacing an existing CHAT destination.
/// Guards: Phon conversion preserves tier identity and refuses forged embedded identities before
///   output replacement.
/// Kind: journey
/// Not a type: PhonFixture privately owns the written file and directory and lends its path for the
///   child lifetime. Structured tier variants carry their admitted identities while RuleSelection
///   owns suppression. Each journey retains one isolated CliHarness across its requests. Actual
///   to-JSON and from-JSON commands must preserve canonical files and existing destination bytes
///   across all four tier identity forgeries.
/// State: [chatter-phon-tier-validation-tests-state]
/// Concurrency: [chatter-phon-tier-validation-tests-isolation]
#[test]
fn phon_json_conversion_owns_one_identity_and_rejects_embedded_labels() -> Result<(), TestError> {
    let harness = crate::common::CliHarness::new()?;
    let dir = tempdir()?;
    let source = dir.path().join("phon.cha");
    let json_path = dir.path().join("phon.json");
    let restored = dir.path().join("restored.cha");
    fs::write(&source, PHON_CLEAN)?;
    harness
        .chatter_cmd()
        .args(["convert", "to-json"])
        .arg(&source)
        .arg("--output")
        .arg(&json_path)
        .assert()
        .success();
    let canonical: serde_json::Value = serde_json::from_slice(&fs::read(&json_path)?)?;
    harness
        .chatter_cmd()
        .args(["convert", "from-json"])
        .arg(&json_path)
        .arg("--output")
        .arg(&restored)
        .assert()
        .success();
    let output = fs::read_to_string(&restored)?;
    let rows = [
        ("Mod", "Pho", "%mod:"),
        ("Pho", "Mod", "%pho:"),
        ("Modsyl", "Phosyl", "%modsyl:"),
        ("Phosyl", "Modsyl", "%phosyl:"),
    ];
    for (kind, sibling, prefix) in rows {
        let expected = PHON_CLEAN
            .lines()
            .find(|line| line.starts_with(prefix))
            .unwrap();
        assert!(
            output.lines().any(|line| line == expected),
            "{kind}: {output}"
        );
        for embedded in [kind, sibling] {
            let mut forged = canonical.clone();
            let tier = forged["lines"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .filter_map(|line| line.get_mut("dependent_tiers"))
                .flat_map(|tiers| tiers.as_array_mut().unwrap())
                .find(|tier| tier["type"] == kind)
                .expect("all four Phon identities");
            assert!(tier["data"].get("tier_type").is_none());
            tier["data"]["tier_type"] = serde_json::json!(embedded);
            let forged_path = dir.path().join("embedded.json");
            fs::write(&forged_path, serde_json::to_vec(&forged)?)?;
            let destination = dir.path().join("protected.cha");
            const EXISTING: &str = "leave existing output intact\n";
            fs::write(&destination, EXISTING)?;
            harness
                .chatter_cmd()
                .args(["convert", "from-json"])
                .arg(&forged_path)
                .arg("--output")
                .arg(&destination)
                .assert()
                .code(1)
                .stderr(predicate::str::contains("tier_type"));
            assert_eq!(fs::read_to_string(&destination)?, EXISTING);
        }
    }
    assert_eq!(fs::read_to_string(&source)?, PHON_CLEAN);
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&fs::read(&json_path)?)?,
        canonical
    );
    Ok(())
}
