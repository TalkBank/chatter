//! The writer counts displayed findings. File verdict totals belong to the run.

use std::collections::HashMap;

use talkbank_model::{ErrorCode, Severity};
use talkbank_transform::validation_runner::ValidationStatsSnapshot;

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct SeverityCounts {
    pub(super) errors: usize,
    pub(super) warnings: usize,
}

impl SeverityCounts {
    fn add(&mut self, severity: Severity) {
        match severity {
            Severity::Error => self.errors += 1,
            Severity::Warning => self.warnings += 1,
        }
    }
}

/// One code's diagnostic counts and the number of distinct input files with it.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct CodeTally {
    pub(super) diagnostics: SeverityCounts,
    pub(super) files: usize,
    last_file: usize,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct AuditTally {
    pub(super) diagnostics: SeverityCounts,
    pub(super) by_code: HashMap<ErrorCode, CodeTally>,
    batches: usize,
}

impl AuditTally {
    /// Start counting one completed file. The runner submits each distinct
    /// transcript once, and its diagnostics stay together in this batch.
    pub(super) fn file(&mut self) -> FileTally<'_> {
        self.batches += 1;
        FileTally { tally: self }
    }
}

/// A file borrows the tally until all its findings have been counted. A code
/// only needs the most recent batch it appeared in to count distinct files.
pub(super) struct FileTally<'audit> {
    tally: &'audit mut AuditTally,
}

impl FileTally<'_> {
    pub(super) fn record(&mut self, code: ErrorCode) {
        let file = self.tally.batches;
        let severity = code.severity();
        self.tally.diagnostics.add(severity);
        let entry = self.tally.by_code.entry(code).or_insert_with(|| CodeTally {
            diagnostics: SeverityCounts::default(),
            files: 1,
            last_file: file,
        });
        if entry.last_file != file {
            entry.last_file = file;
            entry.files += 1;
        }
        entry.diagnostics.add(severity);
    }
}

/// Displayed diagnostics from a successfully flushed audit writer.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct AuditStats(pub(super) AuditTally);

impl AuditStats {
    /// Print the writer's diagnostic counts alongside the run's file totals.
    pub(super) fn print_summary(
        &self,
        run: &ValidationStatsSnapshot,
    ) -> crate::exit_codes::CommandResult {
        let total_files = run.files_accounted_for();
        let files_failed = run.failed_files();
        outln!("\n{}", "=".repeat(80));
        outln!("VALIDATION AUDIT SUMMARY");
        outln!("{}", "=".repeat(80));
        outln!();
        outln!("Total files processed: {total_files}");
        outln!(
            "Files that failed: {} ({:.1}%)",
            files_failed,
            if total_files > 0 {
                100.0 * files_failed as f64 / total_files as f64
            } else {
                0.0
            }
        );
        outln!("Total errors: {}", self.0.diagnostics.errors);
        outln!("Total warnings: {}", self.0.diagnostics.warnings);
        outln!();

        if !self.0.by_code.is_empty() {
            outln!("Diagnostics by code:");
            let mut codes: Vec<_> = self.0.by_code.iter().collect();
            codes.sort_by_key(|(code, _)| code.as_str());
            for (code, tally) in codes {
                outln!(
                    "  {}: {} error(s), {} warning(s) in {} file(s)",
                    code.as_str(),
                    tally.diagnostics.errors,
                    tally.diagnostics.warnings,
                    tally.files
                );
            }
        }
        outln!();
        Ok(())
    }
}
