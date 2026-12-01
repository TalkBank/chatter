//! Real command admission, byte preservation and redaction publication contracts.
//!
//! The historical non-CHAT packet is retained verbatim. CHAT inputs use authored
//! error fixtures and curated references, with explicit source-bound mutations.

use crate::common::{CliHarness, combined_output};
use std::{
    borrow::Cow,
    path::{Path, PathBuf},
    process::{Command, Output},
};
use talkbank_parser_tests::test_error::TestError;

const BASIC: &str = include_str!("../../../../corpus/reference/core/basic-conversation.cha");
const MALFORMED_SCOPE: &str =
    include_str!("../../../../spec/rules/E375/stray-brackets-around-a-word.cha");

enum Target<'a> {
    Stdout,
    File(&'a Path),
}

#[derive(Clone, Copy)]
enum Backend {
    TreeSitter,
    Re2c,
}

enum Operation<'a> {
    Format(Target<'a>),
    RetagLanguage,
    LanguageRuns,
    Redact(Target<'a>),
    Validate(Backend),
}

/// Written/read source bytes, their actual path and the isolated child adapter
/// remain associated. Fixed operations cannot receive another source argument.
struct SourceFixture<'harness, 'source> {
    harness: &'harness CliHarness,
    path: PathBuf,
    source: Cow<'source, str>,
}

/// Completed native output stays borrowed to the exact source and harness.
struct SourceObservation<'fixture> {
    fixture: &'fixture SourceFixture<'fixture, 'fixture>,
    process: Output,
}

impl SourceObservation<'_> {
    fn assert_source_unchanged(&self) -> std::io::Result<()> {
        assert_eq!(
            std::fs::read(&self.fixture.path)?,
            self.fixture.source.as_bytes()
        );
        Ok(())
    }
}

impl<'harness, 'source> SourceFixture<'harness, 'source> {
    fn write(
        harness: &'harness CliHarness,
        filename: &str,
        source: impl Into<Cow<'source, str>>,
    ) -> std::io::Result<Self> {
        let source = source.into();
        let path = harness.home_dir().join(filename);
        std::fs::write(&path, source.as_bytes())?;
        Ok(Self {
            harness,
            path,
            source,
        })
    }

    fn read(harness: &'harness CliHarness, path: PathBuf) -> std::io::Result<Self> {
        let source = std::fs::read_to_string(&path)?;
        Ok(Self {
            harness,
            path,
            source: Cow::Owned(source),
        })
    }

    fn observe(&self, operation: Operation<'_>) -> std::io::Result<SourceObservation<'_>> {
        let mut command = self.harness.streaming_command();
        match operation {
            Operation::Format(target) => {
                command.arg("format");
                output_target(&mut command, target);
            }
            Operation::RetagLanguage => {
                command.args([
                    "experimental",
                    "transform",
                    "retag-language",
                    "--apply",
                    "--from",
                    "eng",
                    "--to",
                    "spa",
                ]);
            }
            Operation::LanguageRuns => {
                command.args(["experimental", "transform", "language-runs", "--apply"]);
            }
            Operation::Redact(target) => {
                command.args(["experimental", "transform", "redact"]);
                output_target(&mut command, target);
            }
            Operation::Validate(backend) => {
                let parser = match backend {
                    Backend::TreeSitter => "tree-sitter",
                    Backend::Re2c => "re2c",
                };
                command.args(["validate", "--parser", parser, "--quiet"]);
            }
        }
        let process = command.arg(&self.path).output()?;
        Ok(SourceObservation {
            fixture: self,
            process,
        })
    }
}

fn output_target(command: &mut Command, target: Target<'_>) {
    match target {
        Target::Stdout => {}
        Target::File(path) => {
            command.arg("--output").arg(path);
        }
    }
}

// Test concurrency chatter-rewrite-never-loses-content-tests-isolation: the fixture retains its
// harness and source bytes through synchronous child completion. Each test owns its harness tree.
// Deliberately shared case paths are overwritten only after prior completion and preservation
// assertions. Child environment isolation leaves parent configuration unchanged.

/// Guards: In place formatting refuses non CHAT and malformed GRA without modifying source
/// Kind: contract
/// Not a type: SourceFixture privately retains its actual written/read bytes path and isolated
///   child adapter. Fixed closed operations receive no second source path. RedactionSource consumes
///   its completed readable input into PreparedRedaction with the exact held source identity and
///   SanitizedDocument. DistinctOutput admission consumes that owner and its write method accepts
///   no independent bytes.  The original twenty-five-byte non-CHAT failure packet and authored E708
///   grammar bytes must return status one with empty stdout and exact original file bytes when
///   output targets that same input.
/// State: One isolated child harness and two owned source files exercise real format admission and
///   replacement intent. The historical raw packet is retained verbatim and the CHAT case is the
///   authored generated error fixture.
/// Concurrency: [chatter-rewrite-never-loses-content-tests-isolation]
#[test]
fn normalize_refuses_a_file_it_would_empty() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    // Preserve the original 25-byte failure packet at the real file boundary.
    for (filename, source) in [
        ("prose.cha", "notes about this session\n"),
        (
            "gra.cha",
            include_str!("../../../../spec/rules/E708/gra-item-without-index.cha"),
        ),
    ] {
        let input = SourceFixture::write(&harness, filename, source)?;
        let output = input.observe(Operation::Format(Target::File(&input.path)))?;
        assert_eq!(
            output.process.status.code(),
            Some(1),
            "{}",
            combined_output(&output.process)
        );
        assert!(output.process.stdout.is_empty());
        output.assert_source_unchanged()?;
    }
    Ok(())
}

/// Guards: A transcript truncated before its End header is refused by the formatter, which
///   writes only a valid transcript, so no truncated output reaches stdout.
/// Kind: journey
/// Not a type: the formatter's input is a real file whose final-newline transport and missing End
///   header are bytes, not types; the type fixes only that the writer needs a valid transcript.
/// State: One isolated child harness writes both transports of the source-truncated four-turn basic
///   reference. Real stdout, stderr and file readback show the refusal without modifying the input.
/// Concurrency: [chatter-rewrite-never-loses-content-tests-isolation]
#[test]
fn normalize_refuses_a_truncated_file() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let expected = BASIC.strip_suffix("@End\n").expect("authored end header");
    for source in [expected, expected.trim_end_matches('\n')] {
        let input = SourceFixture::write(&harness, "truncated.cha", source)?;
        let output = input.observe(Operation::Format(Target::Stdout))?;
        assert_eq!(
            output.process.status.code(),
            Some(1),
            "{}",
            combined_output(&output.process)
        );
        assert!(output.process.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.process.stderr).contains("E502"));
        output.assert_source_unchanged()?;
    }
    Ok(())
}

/// Guards: Both in place language editors refuse recovery and preserve every source byte
/// Kind: contract
/// Not a type: SourceFixture privately retains its actual written/read bytes path and isolated
///   child adapter. Fixed closed operations receive no second source path. RedactionSource consumes
///   its completed readable input into PreparedRedaction with the exact held source identity and
///   SanitizedDocument. DistinctOutput admission consumes that owner and its write method accepts
///   no independent bytes.  The actual E375 malformed scope plus one explicitly inserted
///   English-tagged control utterance must refuse both current transform routes with status one and
///   retain its entire source.
/// State: One isolated child harness and one source fixture carry the explicit authored mutation
///   across two real transform commands. Full byte readback follows each child completion.
/// Concurrency: [chatter-rewrite-never-loses-content-tests-isolation]
#[test]
fn retag_language_refuses_a_file_it_cannot_reproduce() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let (before, after) = MALFORMED_SCOPE
        .split_once("*CHI:")
        .expect("authored main tier");
    let source = format!("{before}*CHI:\thello@s:eng .\n*CHI:{after}");
    let input = SourceFixture::write(&harness, "malformed.cha", source)?;
    for operation in [Operation::RetagLanguage, Operation::LanguageRuns] {
        let output = input.observe(operation)?;
        assert_eq!(
            output.process.status.code(),
            Some(1),
            "{}",
            combined_output(&output.process)
        );
        output.assert_source_unchanged()?;
    }
    Ok(())
}

/// Guards: Redaction refuses direct hardlink and symlink source aliases without changing bytes
/// Kind: contract
/// Not a type: SourceFixture privately retains its actual written/read bytes path and isolated
///   child adapter. Fixed closed operations receive no second source path. RedactionSource consumes
///   its completed readable input into PreparedRedaction with the exact held source identity and
///   SanitizedDocument. DistinctOutput admission consumes that owner and its write method accepts
///   no independent bytes.  Native file identity must distinguish each direct hardlink and Unix
///   symlink spelling of the source and report own-input refusal while every alias retains the
///   authored bytes.
/// State: One isolated child harness owns the basic reference copy and its actual hardlink plus
///   Unix symlink. Real file identity and readback require these native resources after model
///   admission.
/// Concurrency: [chatter-rewrite-never-loses-content-tests-isolation]
#[test]
fn sanitize_refuses_to_overwrite_its_own_input() -> Result<(), TestError> {
    enum Alias {
        Direct,
        HardLink,
        #[cfg(unix)]
        Symlink,
    }
    let harness = CliHarness::new()?;
    let input = SourceFixture::write(&harness, "source.cha", BASIC)?;
    for alias in [
        Alias::Direct,
        Alias::HardLink,
        #[cfg(unix)]
        Alias::Symlink,
    ] {
        let path = match alias {
            Alias::Direct => Cow::Borrowed(input.path.as_path()),
            Alias::HardLink => {
                let path = harness.home_dir().join("hardlink.cha");
                std::fs::hard_link(&input.path, &path)?;
                Cow::Owned(path)
            }
            #[cfg(unix)]
            Alias::Symlink => {
                let path = harness.home_dir().join("symlink.cha");
                std::os::unix::fs::symlink(&input.path, &path)?;
                Cow::Owned(path)
            }
        };
        let output = input.observe(Operation::Redact(Target::File(path.as_ref())))?;
        assert_eq!(
            output.process.status.code(),
            Some(1),
            "{}",
            combined_output(&output.process)
        );
        assert!(combined_output(&output.process).contains("own input"));
        output.assert_source_unchanged()?;
        assert_eq!(std::fs::read(path.as_ref())?, BASIC.as_bytes());
    }
    Ok(())
}

/// Guards: Fresh and existing destinations preserve the exact redaction stdout bytes
/// Kind: journey
/// Not a type: SourceFixture privately retains its actual written/read bytes path and isolated
///   child adapter. Fixed closed operations receive no second source path. RedactionSource consumes
///   its completed readable input into PreparedRedaction with the exact held source identity and
///   SanitizedDocument. DistinctOutput admission consumes that owner and its write method accepts
///   no independent bytes.  Actual redaction output to stdout and fresh or longer existing files
///   must agree byte-for-byte while the input remains untouched. Existing output must have no
///   retained tail.
/// State: One owned reference input and isolated child harness qualify three real output routes.
///   The existing destination is deliberately longer than the completed stdout observation.
/// Concurrency: [chatter-rewrite-never-loses-content-tests-isolation]
#[test]
fn sanitize_writes_distinct_destinations_and_stdout() -> Result<(), TestError> {
    enum Destination {
        Fresh,
        Existing,
    }
    let harness = CliHarness::new()?;
    let input = SourceFixture::write(&harness, "source.cha", BASIC)?;
    let stdout = input.observe(Operation::Redact(Target::Stdout))?;
    assert!(
        stdout.process.status.success(),
        "{}",
        combined_output(&stdout.process)
    );
    assert!(!stdout.process.stdout.is_empty());
    assert_ne!(stdout.process.stdout, BASIC.as_bytes());
    for destination in [Destination::Fresh, Destination::Existing] {
        let path = match destination {
            Destination::Fresh => harness.home_dir().join("fresh.cha"),
            Destination::Existing => {
                let path = harness.home_dir().join("existing.cha");
                std::fs::write(&path, vec![b'x'; stdout.process.stdout.len() + 100])?;
                path
            }
        };
        let output = input.observe(Operation::Redact(Target::File(&path)))?;
        assert!(
            output.process.status.success(),
            "{}",
            combined_output(&output.process)
        );
        assert_eq!(std::fs::read(path)?, stdout.process.stdout);
        output.assert_source_unchanged()?;
    }
    Ok(())
}

/// Guards: Published redacted references validate through both peers and remain idempotent
/// Kind: journey
/// Not a type: SourceFixture privately retains its actual written/read bytes path and isolated
///   child adapter. Fixed closed operations receive no second source path. RedactionSource consumes
///   its completed readable input into PreparedRedaction with the exact held source identity and
///   SanitizedDocument. DistinctOutput admission consumes that owner and its write method accepts
///   no independent bytes.  Actual lexical MOR/GRA and WOR reference outputs must pass both native
///   validation entry points and agree with repeated redaction of input and output.
///   SanitizedDocument alone admits no full CHAT validity claim.
/// State: Three authored reference copies and a separate output directory belong to one isolated
///   harness. Actual output is read once into its source fixture. Native validation and repeated
///   redaction children qualify the two grammars plus file/stdout serialization routes.
/// Concurrency: [chatter-rewrite-never-loses-content-tests-isolation]
#[test]
fn sanitized_references_validate_and_remain_idempotent() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let directory = harness.home_dir().join("sanitized");
    std::fs::create_dir(&directory)?;
    for (filename, source) in [
        ("basic-conversation.cha", BASIC),
        (
            "mor-gra.cha",
            include_str!("../../../../corpus/reference/tiers/mor-gra.cha"),
        ),
        (
            "wor.cha",
            include_str!("../../../../corpus/reference/tiers/wor.cha"),
        ),
    ] {
        let input = SourceFixture::write(&harness, filename, source)?;
        let path = directory.join(filename);
        let first = input.observe(Operation::Redact(Target::File(&path)))?;
        assert!(
            first.process.status.success(),
            "{filename}: {}",
            combined_output(&first.process)
        );
        let sanitized = SourceFixture::read(&harness, path)?;
        for backend in [Backend::TreeSitter, Backend::Re2c] {
            for fixture in [&input, &sanitized] {
                let validated = fixture.observe(Operation::Validate(backend))?;
                assert!(
                    validated.process.status.success(),
                    "{filename}: {}",
                    combined_output(&validated.process)
                );
            }
        }
        for fixture in [&input, &sanitized] {
            let repeated = fixture.observe(Operation::Redact(Target::Stdout))?;
            assert!(
                repeated.process.status.success(),
                "{filename}: {}",
                combined_output(&repeated.process)
            );
            assert_eq!(repeated.process.stdout, sanitized.source.as_bytes());
        }
        first.assert_source_unchanged()?;
    }
    Ok(())
}

/// Guards: Formatting performs exact authored whitespace and continuation rewrites
/// Kind: wire
/// Not a type: SourceFixture privately retains its actual written/read bytes path and isolated
///   child adapter. Fixed closed operations receive no second source path. RedactionSource consumes
///   its completed readable input into PreparedRedaction with the exact held source identity and
///   SanitizedDocument. DistinctOutput admission consumes that owner and its write method accepts
///   no independent bytes.  A controlled doubled-space mutation and complete OSE Spanish-ID and
///   wrapped-header references must produce independently specified canonical fragments, beyond
///   merely returning success.
/// State: One isolated harness writes four source fixtures from committed references or a
///   source-anchored whitespace mutation. Real formatter stdout and source readback qualify their
///   canonical spelling and input preservation.
/// Concurrency: [chatter-rewrite-never-loses-content-tests-isolation]
#[test]
fn normalize_still_accepts_the_whitespace_rewrites_it_exists_for() -> Result<(), TestError> {
    let harness = CliHarness::new()?;
    let (before, after) = BASIC
        .split_once("I want some cookies")
        .expect("authored speech");
    let doubled = format!("{before}I want  some cookies{after}");
    for (filename, source, expected) in [
        (
            "doubled.cha",
            doubled.as_str(),
            "*CHI:\tI want some cookies .\n",
        ),
        (
            "ose.cha",
            include_str!(
                "../../../../corpus/reference/edge-cases/other-spoken-event-no-terminator-space.cha"
            ),
            "*PAR:\tyeah sure &*INV:ah .\n",
        ),
        (
            "spaced-id.cha",
            include_str!("../../../../corpus/reference/languages/spa-conversation.cha"),
            "@ID:\tspa, eng|corpus|CHI|",
        ),
        (
            "wrapped.cha",
            include_str!("../../../../corpus/reference/core/multiline-continuation.cha"),
            "@Participants:\tCHI Child, MOT Mother, FAT Father\n",
        ),
    ] {
        let input = SourceFixture::write(&harness, filename, source)?;
        let output = input.observe(Operation::Format(Target::Stdout))?;
        assert!(
            output.process.status.success(),
            "{filename}: {}",
            combined_output(&output.process)
        );
        let formatted = std::str::from_utf8(&output.process.stdout).expect("UTF-8 CHAT");
        assert!(formatted.contains(expected), "{filename}: {formatted}");
        output.assert_source_unchanged()?;
    }
    Ok(())
}

/// Guards: Recovery refuses publication before any destination can be created or changed
/// Kind: contract
/// Not a type: SourceFixture retains actual source bytes path and isolated child adapter. Generic
///   redaction admission carries its exact origin and actually computes SanitizedDocument. Only
///   PreparedRedaction<FileOrigin> enters the native destination adapter. The seven-source matrix
///   uses an in-memory SpecOrigin. This focused adapter contract pins real file decoding process
///   status logging and both existing/absent destination effects after the type graph is
///   established.
/// State: One isolated child harness owns the authored E601 source and one output path. Three
///   native commands qualify stdout refusal existing destination preservation and absent
///   destination behavior. The separate seven-source contract uses typed in-memory origins with
///   real grammar operations and no filesystem or child processes.
/// Concurrency: [chatter-rewrite-never-loses-content-tests-isolation]
#[test]
fn sanitize_recovery_refusal_preserves_input_and_destination() -> Result<(), TestError> {
    enum Destination {
        Existing,
        Absent,
    }
    let authored = include_str!("../../../../spec/rules/E601/malformed-mor.cha");
    let harness = CliHarness::new()?;
    let input = SourceFixture::write(&harness, "input.cha", authored)?;
    let stdout = input.observe(Operation::Redact(Target::Stdout))?;
    assert_eq!(
        stdout.process.status.code(),
        Some(1),
        "{}",
        combined_output(&stdout.process)
    );
    assert!(stdout.process.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&stdout.process.stderr)
            .contains("parse errors and must be fixed first")
    );
    stdout.assert_source_unchanged()?;
    for destination in [Destination::Existing, Destination::Absent] {
        let path = harness.home_dir().join("output.cha");
        let previous = b"previous reviewed output\n";
        match destination {
            Destination::Existing => std::fs::write(&path, previous)?,
            Destination::Absent => std::fs::remove_file(&path)?,
        }
        let output = input.observe(Operation::Redact(Target::File(&path)))?;
        assert_eq!(
            output.process.status.code(),
            Some(1),
            "{}",
            combined_output(&output.process)
        );
        assert!(output.process.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.process.stderr).contains("sanitize failed"));
        output.assert_source_unchanged()?;
        match destination {
            Destination::Existing => assert_eq!(std::fs::read(&path)?, previous),
            Destination::Absent => assert!(!path.exists()),
        }
    }
    Ok(())
}
