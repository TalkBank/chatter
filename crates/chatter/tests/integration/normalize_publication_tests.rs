//! Real CLI publication controls; all destinations are isolated disposable copies.

use crate::common::chatter_cmd;
use std::fs;
use std::path::Path;

const REFERENCE: &str = include_str!("../../../../corpus/reference/annotation/retrace.cha");

fn normalize(input: &Path, output: &Path) -> std::process::Output {
    chatter_cmd()
        .arg("format")
        .arg(input)
        .arg("-o")
        .arg(output)
        .output()
        .unwrap()
}

fn refused(output: &std::process::Output) {
    assert!(!output.status.success(), "unexpected success: {output:?}");
    assert!(!String::from_utf8_lossy(&output.stderr).contains("✓ Normalized"));
}

fn media_filename_source() -> String {
    let root = talkbank_repo::root().expect("runtime chatter checkout");
    fs::read_to_string(root.as_path().join("spec/rules/E531/media_sample.cha"))
        .expect("authored media filename example")
}

// Test concurrency chatter-normalize-publication-tests-isolation: unique temporary trees and child
// environments; nothing outside the test's own directory is changed.

// Test state chatter-normalize-publication-tests-state: per-test isolated real source/destination
// objects establish publication.

/// Guards: writing to stdout, filename validation uses the input name and succeeds or refuses
///   before anything reaches stdout
/// Kind: journey
/// Not a type: Checked Rewrite binds admitted source and output, SourceSnapshot retains input
///   identity, and staged publication re-observes actual destination/metadata before replacement.
///   Actual command input identity and stdout gating must match source E531 policy.
/// State: [chatter-normalize-publication-tests-state]
/// Concurrency: [chatter-normalize-publication-tests-isolation]
#[test]
fn validation_checks_the_source_filename_before_stdout() {
    enum Filename {
        Matching,
        Mismatched,
    }

    let directory = tempfile::tempdir().unwrap();
    let source = media_filename_source();
    for filename in [Filename::Matching, Filename::Mismatched] {
        let input = directory.path().join(match filename {
            Filename::Matching => "media_sample.cha",
            Filename::Mismatched => "other_sample.cha",
        });
        fs::write(&input, &source).unwrap();
        let result = chatter_cmd().arg("format").arg(&input).output().unwrap();
        let stderr = String::from_utf8_lossy(&result.stderr);
        match filename {
            Filename::Matching => {
                assert!(result.status.success(), "{result:?}");
                assert!(!result.stdout.is_empty());
                assert!(stderr.contains("✓ Validation passed"), "{stderr}");
                assert!(!stderr.contains("E531"), "{stderr}");
            }
            Filename::Mismatched => {
                assert_eq!(result.status.code(), Some(1), "{result:?}");
                assert!(result.stdout.is_empty(), "{result:?}");
                assert!(stderr.contains("E531"), "{stderr}");
                assert!(!stderr.contains("✓ Validation passed"), "{stderr}");
            }
        }
        assert_eq!(fs::read_to_string(&input).unwrap(), source);
    }
}

/// Guards: validation uses the name of the file written, not the input's, when `-o` names
///   another file
/// Kind: journey
/// Not a type: Checked Rewrite binds admitted source and output and SourceSnapshot retains input
///   identity, but which of two real path identities names the written transcript is a policy on
///   argv, decided at the command (the same rule as `convert from-json`).
/// State: [chatter-normalize-publication-tests-state]
/// Concurrency: [chatter-normalize-publication-tests-isolation]
#[test]
fn validation_uses_the_name_of_the_written_file() {
    let directory = tempfile::tempdir().unwrap();
    let source = media_filename_source();
    // A mismatched input name written to a matching output name validates.
    let input = directory.path().join("other_sample.cha");
    let output = directory.path().join("media_sample.cha");
    fs::write(&input, &source).unwrap();
    let result = chatter_cmd()
        .arg("format")
        .arg(&input)
        .arg("--output")
        .arg(&output)
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(!stderr.contains("E531"), "{stderr}");
    assert_eq!(fs::read_to_string(&output).unwrap(), source);
    // A matching input name written to a mismatched output name is refused.
    let input = directory
        .path()
        .join("media_sample_copy")
        .join("media_sample.cha");
    fs::create_dir(input.parent().unwrap()).unwrap();
    let refused_output = directory.path().join("normalized.cha");
    fs::write(&input, &source).unwrap();
    let result = chatter_cmd()
        .arg("format")
        .arg(&input)
        .arg("--output")
        .arg(&refused_output)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1), "{result:?}");
    refused(&result);
    assert!(String::from_utf8_lossy(&result.stderr).contains("E531"));
    assert!(!refused_output.exists());
    assert_eq!(fs::read_to_string(input).unwrap(), source);
}

/// Guards: filename refusal preserves existing destination and leaves new destination absent
/// Kind: journey
/// Not a type: Checked Rewrite binds admitted source and output, SourceSnapshot retains input
///   identity, and staged publication re-observes actual destination/metadata before replacement.
///   Native pre-publication ordering must prevent every destination effect after semantic refusal.
/// State: [chatter-normalize-publication-tests-state]
/// Concurrency: [chatter-normalize-publication-tests-isolation]
#[test]
fn filename_validation_refusal_preserves_output_destinations() {
    enum Destination {
        Existing,
        New,
    }

    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("other_sample.cha");
    let source = media_filename_source();
    fs::write(&input, &source).unwrap();
    for destination in [Destination::Existing, Destination::New] {
        let output = directory.path().join(match destination {
            Destination::Existing => "existing.cha",
            Destination::New => "new.cha",
        });
        if let Destination::Existing = destination {
            fs::write(&output, b"retained output").unwrap();
        }
        let result = chatter_cmd()
            .arg("format")
            .arg(&input)
            .arg("--output")
            .arg(&output)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(1), "{result:?}");
        refused(&result);
        assert!(result.stdout.is_empty(), "{result:?}");
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(stderr.contains("E531"), "{stderr}");
        assert!(!stderr.contains("✓ Validation passed"), "{stderr}");
        match destination {
            Destination::Existing => {
                assert_eq!(fs::read(&output).unwrap(), b"retained output");
            }
            Destination::New => assert!(!output.exists()),
        }
        assert_eq!(fs::read_to_string(&input).unwrap(), source);
    }
}

/// Guards: new normalized output equals the reference and leaves input unchanged
/// Kind: journey
/// Not a type: Checked Rewrite binds admitted source and output, SourceSnapshot retains input
///   identity, and staged publication re-observes actual destination/metadata before replacement.
///   Native complete-write publication and exact source bytes remain filesystem effects.
/// State: [chatter-normalize-publication-tests-state]
/// Concurrency: [chatter-normalize-publication-tests-isolation]
#[test]
fn new_output_publishes_the_reference() {
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("input.cha");
    let output = directory.path().join("new.cha");
    fs::write(&input, REFERENCE).unwrap();
    let result = normalize(&input, &output);
    assert!(result.status.success(), "{result:?}");
    assert_eq!(fs::read_to_string(&output).unwrap(), REFERENCE);
    assert_eq!(fs::read_to_string(&input).unwrap(), REFERENCE);
    assert!(String::from_utf8_lossy(&result.stderr).contains("✓ Normalized"));
}

/// Guards: directory destination refuses without changing its kind
/// Kind: contract
/// Not a type: Checked Rewrite binds admitted source and output, SourceSnapshot retains input
///   identity, and staged publication re-observes actual destination/metadata before replacement.
///   Real filesystem object kind cannot be guaranteed by a path value.
/// State: [chatter-normalize-publication-tests-state]
/// Concurrency: [chatter-normalize-publication-tests-isolation]
#[test]
fn nonregular_output_is_refused() {
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("input.cha");
    let target = directory.path().join("directory.cha");
    fs::write(&input, REFERENCE).unwrap();
    fs::create_dir(&target).unwrap();
    refused(&normalize(&input, &target));
    assert!(target.is_dir());
}

/// Guards: both existing and dangling output links survive refusal with targets untouched
/// Kind: contract
/// Not a type: Checked Rewrite binds admitted source and output, SourceSnapshot retains input
///   identity, and staged publication re-observes actual destination/metadata before replacement.
///   Kernel link identity must be observed at publication rather than followed.
/// State: [chatter-normalize-publication-tests-state]
/// Concurrency: [chatter-normalize-publication-tests-isolation]
#[test]
fn symlink_and_dangling_symlink_outputs_are_refused() {
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("input.cha");
    fs::write(&input, REFERENCE).unwrap();
    for target_name in ["input.cha", "missing.cha"] {
        let link = directory.path().join(format!("link-{target_name}"));
        talkbank_repo::links::to_file(directory.path().join(target_name), &link).unwrap();
        refused(&normalize(&input, &link));
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
    }
    assert!(!directory.path().join("missing.cha").exists());
    assert_eq!(fs::read_to_string(&input).unwrap(), REFERENCE);
}

/// The sorted names in `directory`, to show that no stage remains.
fn names(directory: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// Guards: an output hard-linked to the input is replaced at its own name only; the input's
///   name keeps its bytes and its file
/// Kind: contract
/// Not a type: Checked Rewrite binds admitted source and output, SourceSnapshot retains input
///   identity, and staged publication re-observes the destination before replacement. Whether a
///   rename detaches one name of a hard-linked file is a filesystem effect.
/// State: [chatter-normalize-publication-tests-state]
/// Concurrency: [chatter-normalize-publication-tests-isolation]
#[test]
fn hard_linked_output_is_replaced_at_its_own_name() {
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("input.cha");
    let alias = directory.path().join("alias.cha");
    fs::write(&input, REFERENCE).unwrap();
    fs::hard_link(&input, &alias).unwrap();
    let input_identity = same_file::Handle::from_path(&input).unwrap();
    let result = normalize(&input, &alias);
    assert!(result.status.success(), "{result:?}");
    assert_eq!(fs::read_to_string(&input).unwrap(), REFERENCE);
    assert_eq!(fs::read_to_string(&alias).unwrap(), REFERENCE);
    assert_eq!(
        same_file::Handle::from_path(&input).unwrap(),
        input_identity
    );
    assert_ne!(
        same_file::Handle::from_path(&alias).unwrap(),
        input_identity
    );
    assert_eq!(names(directory.path()), ["alias.cha", "input.cha"]);
}

/// Guards: in-place formatting replaces the file it read, while the command still holds the
///   source open, and leaves no stage
/// Kind: journey
/// Not a type: Checked Rewrite binds admitted source and output, and SourceSnapshot retains the
///   input handle through publication. Replacing a name whose file is still open is an actual
///   filesystem effect (on Windows, std's POSIX-semantics rename).
/// State: [chatter-normalize-publication-tests-state]
/// Concurrency: [chatter-normalize-publication-tests-isolation]
#[test]
fn inplace_reference_is_preserved() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("input.cha");
    fs::write(&path, REFERENCE).unwrap();
    let result = normalize(&path, &path);
    assert!(result.status.success(), "{result:?}");
    assert_eq!(fs::read_to_string(&path).unwrap(), REFERENCE);
    assert_eq!(names(directory.path()), ["input.cha"]);
}

/// Guards: replacing an existing output keeps a reader of the old file reading the old bytes,
///   and leaves no stage
/// Kind: contract
/// Not a type: The reader is another handle the command cannot see; whether replacement
///   detaches it from the new bytes is a filesystem effect.
/// State: [chatter-normalize-publication-tests-state]
/// Concurrency: [chatter-normalize-publication-tests-isolation]
#[test]
fn replacement_keeps_an_open_reader_on_the_old_bytes() {
    use std::io::Read;
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("input.cha");
    let output = directory.path().join("output.cha");
    fs::write(&input, REFERENCE).unwrap();
    fs::write(&output, "old output").unwrap();
    let mut reader = fs::File::open(&output).unwrap();
    let result = normalize(&input, &output);
    assert!(result.status.success(), "{result:?}");
    assert_eq!(fs::read_to_string(&output).unwrap(), REFERENCE);
    let mut retained = String::new();
    reader.read_to_string(&mut retained).unwrap();
    assert_eq!(retained, "old output");
    assert_eq!(names(directory.path()), ["input.cha", "output.cha"]);
}
