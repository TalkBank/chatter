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

//! Compare the model the two parser backends build for one file.
//!
//! Parses the file with `TreeSitterParser` and with `Re2cParser`, prints the
//! parse-stage diagnostics each one reported, and compares the JSON wire form
//! of the two models. Exit 0 when both built a model and the JSON is
//! identical, 1 otherwise. On a difference the two JSON documents are written
//! next to each other in the directory named by `--out` (default: the system
//! temporary directory) so they can be diffed.
//!
//! ```bash
//! cargo run -p talkbank-parser-tests --example compare_file -- path/to/file.cha [--out DIR]
//! ```

use std::fs;
use std::path::PathBuf;

use talkbank_model::{ChatParser, ErrorCollector, ParseOutcome};

/// One backend's result: the model JSON when it built one, and its diagnostics.
struct BackendResult {
    json: Option<String>,
    codes: Vec<String>,
}

/// Parse `content` with `parser` and serialize the model it built, if any.
fn run(parser: &impl ChatParser, content: &str) -> Result<BackendResult, serde_json::Error> {
    let errors = ErrorCollector::new();
    let json = match parser.parse_chat_file(content, 0, &errors) {
        ParseOutcome::Parsed(file) => Some(serde_json::to_string_pretty(&file)?),
        ParseOutcome::Rejected => None,
    };
    let codes = errors
        .into_vec()
        .into_iter()
        .map(|error| error.code.to_string())
        .collect();
    Ok(BackendResult { json, codes })
}

/// Entry point for this example.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let Some(file) = args.next() else {
        eprintln!("Usage: compare_file <path.cha> [--out DIR]");
        std::process::exit(2);
    };
    let out_dir = match (args.next().as_deref(), args.next()) {
        (Some("--out"), Some(dir)) => PathBuf::from(dir),
        (None, None) => std::env::temp_dir(),
        _ => {
            eprintln!("Usage: compare_file <path.cha> [--out DIR]");
            std::process::exit(2);
        }
    };
    let content = fs::read_to_string(&file)?;

    let tree_sitter = run(&talkbank_parser::TreeSitterParser::new()?, &content)?;
    let re2c = run(&talkbank_parser_re2c::Re2cParser::new(), &content)?;
    println!("tree-sitter parse diagnostics: {:?}", tree_sitter.codes);
    println!("re2c parse diagnostics:        {:?}", re2c.codes);

    match (tree_sitter.json, re2c.json) {
        (Some(left), Some(right)) if left == right => {
            println!("identical model");
            Ok(())
        }
        (Some(left), Some(right)) => {
            let left_path = out_dir.join("compare_file.tree-sitter.json");
            let right_path = out_dir.join("compare_file.re2c.json");
            fs::write(&left_path, left)?;
            fs::write(&right_path, right)?;
            println!(
                "models differ: diff {} {}",
                left_path.display(),
                right_path.display()
            );
            std::process::exit(1);
        }
        (left, right) => {
            println!(
                "a backend built no model: tree-sitter {}, re2c {}",
                if left.is_some() { "built" } else { "rejected" },
                if right.is_some() { "built" } else { "rejected" },
            );
            std::process::exit(1);
        }
    }
}
