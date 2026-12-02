//! Validate and optionally clean the golden-word corpus.
//!
//! # A second spelling of "which lines are entries" lives here
//!
//! `EMPTY_RE`, `COMMENT_RE` and `WORD_RE` below classify a golden-list line
//! independently of `golden::entries_in`, which is the owner of that question
//! for every READER of these files. They agree today, and this is the WRITER,
//! so a divergence here produces a list the gate then mis-reads rather than a
//! disagreement anyone would see. It is recorded rather than fixed because
//! `WORD_RE` also carries the single-token check, which `entries_in` does not
//! and should not; splitting the two is the change, and it belongs with the
//! conversion of this binary that `gate.rs` already lists as owed.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

// Dev tool: panic-on-bad-input via expect() is the convention.
#![allow(clippy::expect_used)]

use clap::Parser as ClapParser;
use regex::Regex;
use std::sync::LazyLock;
use std::{
    fs::{self, File},
    io::Write,
    path::PathBuf,
};
use talkbank_model::ChatParser;
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::test_error::TestError;

static EMPTY_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*$").expect("valid regex"));

static COMMENT_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*#").expect("valid regex"));

static WORD_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*(\S+)\s*$").expect("valid regex"));

/// Validate golden words against current parser and regenerate if needed.
#[derive(ClapParser, Debug)]
#[command(
    name = "validate-golden-words",
    about = "Validate that golden words are still parseable as standalone words"
)]
/// Command-line arguments for this tool.
struct Args {
    /// Path to golden words file (default: the list in this crate's
    /// directory that the tests compile in, wherever this runs from).
    #[arg(long)]
    input: Option<PathBuf>,

    /// Write cleaned golden words to this file (default: overwrite input).
    #[arg(long)]
    output: Option<PathBuf>,

    /// Only report invalid words, don't write output.
    #[arg(long)]
    check_only: bool,
}

/// Entry point for this binary target.
fn main() -> Result<(), TestError> {
    let args = Args::parse();
    let input = args
        .input
        .clone()
        .unwrap_or_else(|| talkbank_parser_tests::golden::GOLDEN_WORD_FILE.path());

    let parser = TreeSitterParser::new().map_err(|err| TestError::ParserInit(err.to_string()))?;

    let line_parser = LineParser;
    let content = fs::read_to_string(&input)?;
    let mut valid_words = Vec::new();
    let mut invalid_words = Vec::new();

    for line in content.lines() {
        let parsed = line_parser.parse_line(line)?;
        let word = match parsed {
            LineKind::EmptyOrComment => {
                valid_words.push(line.to_string());
                continue;
            }
            LineKind::Word(word) => word,
        };

        // Try to parse as a word
        let found = talkbank_model::ErrorCollector::new();
        let result = parser.parse_word(&word, 0, &found).into_option();

        match result {
            Some(_word) => {
                // Valid word
                valid_words.push(line.to_string());
            }
            None => {
                // Invalid word - report it
                let parse_errors = found.into_vec();
                invalid_words.push((word.clone(), parse_errors.clone()));
                eprintln!("INVALID: {:?}", word);
                for err in &parse_errors {
                    eprintln!("  Error: {}", err.message);
                }
            }
        }
    }

    println!("\n=== Validation Summary ===");
    println!("Total lines: {}", content.lines().count());
    println!("Valid words: {}", valid_words.len());
    println!("Invalid words: {}", invalid_words.len());
    println!("==========================\n");

    if invalid_words.is_empty() {
        println!("✓ All golden words are valid!");
        return Ok(());
    }

    if args.check_only {
        // An ERROR, not a printed warning. This returned `Ok(())`, so the one
        // mode whose entire purpose is detection exited 0 on the state it
        // detected, and any script or human trusting the exit code saw a pass.
        return Err(TestError::Failure(format!(
            "{} invalid word(s) in {}; run without --check-only to clean",
            invalid_words.len(),
            input.display()
        )));
    }

    // Write cleaned file
    let output_path = match args.output.as_ref() {
        Some(path) => path,
        None => &input,
    };
    let mut file = File::create(output_path)?;

    for line in &valid_words {
        writeln!(file, "{}", line)?;
    }

    println!(
        "✓ Wrote {} valid words to {}",
        valid_words.len(),
        output_path.display()
    );
    println!("  Removed {} invalid words", invalid_words.len());

    Ok(())
}

/// Classification of one line in a golden-words corpus file.
enum LineKind {
    EmptyOrComment,
    Word(String),
}

/// Classifier for golden-words corpus lines using module-level regex statics.
struct LineParser;

impl LineParser {
    /// Parses line.
    fn parse_line(&self, line: &str) -> Result<LineKind, TestError> {
        if EMPTY_RE.is_match(line) || COMMENT_RE.is_match(line) {
            return Ok(LineKind::EmptyOrComment);
        }

        let caps = WORD_RE
            .captures(line)
            .ok_or_else(|| TestError::Failure(format!("Invalid golden word line: {line}")))?;
        let word = caps
            .get(1)
            .ok_or_else(|| TestError::Failure(format!("Failed to capture word in line: {line}")))?
            .as_str()
            .to_string();

        Ok(LineKind::Word(word))
    }
}
