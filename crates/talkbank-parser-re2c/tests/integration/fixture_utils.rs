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

//! Utilities for loading test fixtures.

// Each test binary that says `mod fixture_utils;` compiles this module
// independently and warns on any helper it doesn't use, same convention
// as `tests/cli_common/mod.rs` elsewhere in the workspace.
#![allow(dead_code)]

use std::path::Path;

/// One definition of a line break, shared with the specification harness.
pub use talkbank_parser_tests::line_ending::LineEnding;

/// Admitted runtime checkout, shared with the other test and audit crates.
pub fn workspace_root() -> &'static Path {
    talkbank_repo::root()
        .expect("runtime chatter checkout")
        .as_path()
}

mod observation;
pub use observation::{CompletedNative, NativeSource};

// Shared with the crate's own native-AST tests, which read the same
// fixtures from inside the crate (the AST is crate-private).
mod entries;
pub use entries::{FixtureEntries, load_fixture};
use entries::{FixtureLoadError, fixture_directory};

/// Every checked-in fixture, by name, in name order. The directory is the
/// population: a fixture added there is covered without editing a list.
/// Anything in the directory that is not a `.txt` file fails the test rather
/// than being skipped, and so does an empty directory, so the population can
/// neither hide an entry nor vanish.
pub fn all_fixtures() -> Vec<(String, FixtureEntries)> {
    let directory = fixture_directory();
    let mut fixtures: Vec<(String, FixtureEntries)> = std::fs::read_dir(&directory)
        .unwrap_or_else(|error| panic!("{}: {error}", directory.display()))
        .map(|entry| entry.expect("readable fixture directory entry").path())
        .inspect(|path| {
            assert!(
                path.is_file() && path.extension().is_some_and(|extension| extension == "txt"),
                "{}: the fixture directory holds only .txt fixture files",
                path.display()
            );
        })
        .map(|path| {
            let name = path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .expect("UTF-8 fixture name")
                .to_string();
            let entries = FixtureEntries::read(&path).unwrap_or_else(|error| panic!("{error}"));
            (name, entries)
        })
        .collect();
    assert!(!fixtures.is_empty(), "{}: no fixtures", directory.display());
    fixtures.sort_by(|left, right| left.0.cmp(&right.0));
    fixtures
}

/// Guards: Empty and comment-only text cannot admit fixtures, while multiline entries terminate
///   exactly once.
/// Kind: boundary
/// Not a type: `FixtureEntries` performs pure text admission before filesystem consumers can iterate
///   a nonempty newline-terminated population. Three empty text controls and a two-entry
///   continuation specimen independently specify decoding and borrowed-line termination.
/// State: none
/// Concurrency: none
#[test]
fn empty_fixture_files_refuse_admission() {
    let path = Path::new("empty-fixture.txt");
    for content in ["", "# comment\n\n", "\n\n"] {
        assert!(matches!(FixtureEntries::from_text(path, content),
            Err(FixtureLoadError::Empty(ref rejected)) if rejected == path));
    }
    let admitted = FixtureEntries::from_text(path, "# heading\n\nfirst\n\tcontinued\n\nsecond")
        .expect("two logical entries");
    assert_eq!(
        admitted.iter().map(String::as_str).collect::<Vec<_>>(),
        ["first\n\tcontinued\n", "second\n"]
    );
}

/// Guards: A failed file read retains its original path and `NotFound` error.
/// Kind: contract
/// Not a type: The read adapter supplies its successful bytes to the same pure `FixtureEntries`
///   admission used by policy tests. A fresh owned directory supplies a guaranteed uncreated
///   filename for the actual OS read failure.
/// State: One isolated `TempDir` is required to observe the operating system read error with a
///   guaranteed absent child path. It creates no CHAT data.
/// Concurrency: The test owns its temporary directory and never changes environment variables or
///   shared paths.
#[test]
fn missing_fixture_retains_its_io_failure() {
    let directory = tempfile::tempdir().expect("isolated read adapter root");
    let path = directory.path().join("absent-fixture.txt");
    assert!(
        matches!(FixtureEntries::read(&path), Err(FixtureLoadError::Read { path: rejected, source }) if rejected == path && source.kind() == std::io::ErrorKind::NotFound)
    );
}

/// Every entry of `entries` lexes with no error token; returns how many did not.
fn lex_errors(name: &str, entries: &FixtureEntries) -> usize {
    let mut errors = 0;
    for entry in entries {
        let result = talkbank_parser_re2c::lex(entry.as_str());
        if !result.is_clean() {
            errors += 1;
            if errors <= 3 {
                let snippet = entry.chars().take(60).collect::<String>();
                eprintln!("  LEX ERROR in {name}: {}", snippet.escape_debug());
                eprint!("{}", result.error_report());
            }
        }
    }
    errors
}

/// Guards: Every entry of every checked-in fixture lexes without an error token.
/// Kind: boundary
/// Not a type: `FixtureEntries` admits a nonempty newline-terminated population per file, but
///   which lexer rule each entry's bytes select is decided by the DFA at run time. The fixture
///   directory itself is the population, so no hand-kept list of names can drift from it.
/// State: [re2c-fixture-files]
/// Concurrency: none
#[test]
fn every_fixture_lexes_clean() {
    let failures: Vec<String> = all_fixtures()
        .iter()
        .filter_map(|(name, entries)| match lex_errors(name, entries) {
            0 => None,
            errors => Some(format!("{name}: {errors}/{}", entries.entry_count())),
        })
        .collect();
    assert!(
        failures.is_empty(),
        "fixtures with lex errors: {failures:?}"
    );
}

/// One actual lexer result whose nonempty token extents partition its source.
/// Private construction preserves the relation between input and emitted tokens.
pub struct LexicalPartition<'source> {
    result: talkbank_parser_re2c::token::LexResult<'source>,
}

impl<'source> LexicalPartition<'source> {
    /// Observe complete UTF-8 geometry at the actual DFA boundary. Error tokens
    /// are allowed because raw source has no CHAT-validity admission.
    pub fn observe(source: &'source str) -> Self {
        let result = talkbank_parser_re2c::lex(source);
        let mut end = 0;
        for (_, span) in result.tokens() {
            assert_eq!(span.start, end, "omitted or overlapping source");
            assert!(span.end > span.start, "empty token extent");
            assert!(source.get(span.clone()).is_some(), "invalid UTF-8 extent");
            end = span.end;
        }
        assert_eq!(end, source.len(), "unobserved source tail");
        Self { result }
    }

    /// Number of actual emitted tokens, without lexing again.
    pub fn token_count(&self) -> usize {
        self.result.tokens().len()
    }

    /// Number of actual lexical error tokens, without a validity judgment.
    pub fn error_count(&self) -> usize {
        self.result.errors().len()
    }
}
