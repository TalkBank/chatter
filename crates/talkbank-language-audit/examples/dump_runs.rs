//! Print every detection run of the named files as JSON lines
//! (file, line, label provenance, label code, declared codes, cleaned text),
//! for comparing another detector with the audit on the same runs (the Jev,
//! Clef Flash and GlotLID pilots of 2026-12-03 used it). Not part of the audit.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    missing_docs
)]

fn main() {
    let parser = talkbank_parser::TreeSitterParser::new().expect("parser");
    for path in std::env::args().skip(1) {
        let Ok(source) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(file) = talkbank_transform::parse_source_with_parser(&parser, &source)
            .admit_error_free(&talkbank_model::NullErrorSink)
        else {
            continue;
        };
        let Ok(runs) = talkbank_language_audit::TranscriptRuns::of(&file) else {
            continue;
        };
        let declared: Vec<&str> = runs.declared().iter().map(|c| c.as_str()).collect();
        for run in runs.runs() {
            let record = serde_json::json!({
                "file": path,
                "line": run.line().map(std::num::NonZeroUsize::get),
                "provenance": run.label().provenance,
                "code": run.label().code.as_str(),
                "declared": declared,
                "text": run.text().as_str(),
            });
            println!("{record}");
        }
    }
}
