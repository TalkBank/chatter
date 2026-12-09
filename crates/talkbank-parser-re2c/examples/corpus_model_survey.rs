//! Compare both parser models over an explicitly selected source population.
//! Usage: `corpus_model_survey` <`FILE_OR_DIRECTORY`> <REPORT.json>

use std::path::PathBuf;

#[path = "../support/survey/mod.rs"]
mod survey;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let (Some(source), Some(report), None) = (args.next(), args.next(), args.next()) else {
        return Err("usage: corpus_model_survey <FILE_OR_DIRECTORY> <REPORT.json>".into());
    };
    let source = PathBuf::from(source);
    let report = PathBuf::from(report);
    if report.extension().is_none_or(|ext| ext != "json") {
        return Err("report destination must have a .json extension".into());
    }
    survey::run(&source, &report)
}
