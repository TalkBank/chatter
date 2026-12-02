//! Audit-mode renderer: JSONL bulk output driven by the unified event stream.
//!
//! Audit mode is a *sink*, not a separate pipeline: one more
//! [`ValidationRenderer`] over events from the SAME worker pool every other
//! presentation uses. Suppression joins the rule set upstream of validation
//! (a suppressed code is never emitted at all), so every option
//! (`--suppress`, `--parser`, `--strict-linkers`, `--roundtrip`, `--jobs`,
//! `--max-errors`) applies to the JSONL without being threaded through a
//! second implementation.

use std::path::{Path, PathBuf};

use super::renderer::{RenderedOutput, SummaryContext, ValidationRenderer};
use super::shared::{incomplete_sentence, nothing_found_sentence, stop_sentence};
use crate::commands::validate::audit_reporter::{
    AuditCompletion, AuditDestination, AuditReporter, AuditReporterHandle, AuditStats,
};
use talkbank_transform::paths::ExpandedArguments;
use talkbank_transform::validation_runner::{
    FileCompleteEvent, FileStatus, RunEnding, ValidationStatsSnapshot,
};

/// Renderer that writes streamed diagnostics to a JSONL audit file.
pub struct AuditRenderer {
    /// Writer-thread owner, taken at `finish` to flush and join.
    reporter: Option<AuditReporter>,
    /// Cloneable handle used to send records to the writer thread.
    handle: AuditReporterHandle,
    /// Where the JSONL went, named in the summary so a corpus-scale run
    /// tells the operator where its artifact is.
    output_path: PathBuf,
}

/// Files between progress lines during long audit runs.
///
/// Audit output is normally redirected to a file rather than a terminal, so
/// the streaming progress bar is not usable here; periodic lines are what a
/// corpus-scale run has to show for itself.
const AUDIT_PROGRESS_INTERVAL: usize = 500;

impl AuditRenderer {
    /// Create an audit renderer writing JSONL records to `output_path`.
    pub fn new(
        output_path: &Path,
        inputs: &ExpandedArguments,
    ) -> crate::exit_codes::CommandResult<Self> {
        let fail = |error: super::super::validate::audit_reporter::AuditDestinationError| {
            eprintln!(
                "Error: cannot create the audit file {}: {error}",
                output_path.display()
            );
            crate::exit_codes::CommandStop::Reported(crate::exit_codes::ReportedFailure::Input)
        };
        let destination = AuditDestination::admit(output_path, inputs).map_err(fail)?;
        let (reporter, handle) =
            AuditReporter::new(destination).map_err(|error| fail(error.into()))?;
        // Name the requested destination; regular output is still staged.
        outln!("Running validation in audit mode...");
        outln!("Output file: {}", output_path.display());
        outln!();
        Ok(Self {
            reporter: Some(reporter),
            handle,
            output_path: output_path.to_path_buf(),
        })
    }
}

impl AuditRenderer {
    /// Flush and join the writer thread and return what it returned: its
    /// per-code totals, or why the audit file is incomplete, said here
    /// whatever the run's ending. A second call has no writer left to
    /// join, and says so as a failure rather than as an empty audit.
    fn finish_writer(&mut self, end: &RunEnding) -> std::io::Result<AuditCompletion> {
        let written = match self.reporter.take() {
            Some(reporter) => reporter
                .finish()
                .and_then(|finished| finished.conclude(end)),
            None => Err(std::io::Error::other(
                "the audit writer was already finished",
            )),
        };
        if let Err(error) = &written {
            eprintln!(
                "Error: the audit file {} could not be written: {error}",
                self.output_path.display()
            );
        }
        written
    }

    /// The audit summary, the run's cache accounting and where the JSONL is.
    fn print_summary(
        &self,
        stats: &ValidationStatsSnapshot,
        written: &std::io::Result<AuditCompletion>,
    ) -> crate::exit_codes::CommandResult {
        if let Some(sentence) = super::renderer::cache_errors_sentence(stats) {
            eprintln!("{sentence}");
        }
        // A write failure was said when the writer finished; only a success
        // has a summary to print.
        match written {
            Ok(AuditCompletion::Published(stats)) => self.print_written_report(stats)?,
            Ok(AuditCompletion::Withheld(stats)) => stats.print_summary()?,
            Err(_) => {}
        }

        // Cache accounting comes from the RUN, not from the audit sink: the
        // sink sees only files that produced records. The lines are the ones
        // the text renderer prints, from the snapshot's own accessors.
        for line in super::renderer::cache_summary_lines(stats) {
            outln!("{line}");
        }
        outln!();
        Ok(())
    }

    /// Only the joined writer's successful statistics authorize a completion claim.
    fn print_written_report(&self, written: &AuditStats) -> crate::exit_codes::CommandResult {
        written.print_summary()?;
        outln!("Detailed errors written to: {}", self.output_path.display());
        Ok(())
    }
}

impl ValidationRenderer for AuditRenderer {
    fn handle_discovering(&mut self) -> crate::exit_codes::CommandResult {
        Ok(())
    }

    fn handle_started(&mut self, total_files: usize) -> crate::exit_codes::CommandResult {
        outln!("Found {} files to validate", total_files);
        outln!();
        Ok(())
    }

    /// One file, accounted for once: its diagnostics, sent to the writer
    /// (the worker's own `ValidationConfig` already excluded suppressed
    /// codes), and whether it failed, read off its status, so the audit's
    /// count of files with errors is the run's (a valid file with warnings
    /// has records but did not fail; an unread file, a failed roundtrip and
    /// a tool failure may have none but did).
    // Reason: the progress display shows the host path to a person.
    #[allow(clippy::disallowed_methods)]
    fn handle_file_complete(
        &mut self,
        file: FileCompleteEvent,
        files_completed: usize,
    ) -> crate::exit_codes::CommandResult {
        if files_completed.is_multiple_of(AUDIT_PROGRESS_INTERVAL) {
            eprintln!("Progress: {} files...", files_completed);
        }
        // These failures need not carry a diagnostic about original CHAT.
        // Keep their cause on stderr instead of losing it in an empty report.
        match &file.status {
            FileStatus::ReadError { message } => {
                eprintln!("Error: {} (read error: {message})", file.path.display());
            }
            FileStatus::InternalFailure { failure, .. } => {
                eprintln!("Error: {} ({failure})", file.path.display());
            }
            FileStatus::RoundtripFailed { reason, .. } => {
                eprintln!(
                    "Error: {} (roundtrip failed: {reason})",
                    file.path.display()
                );
            }
            FileStatus::Valid { .. }
            | FileStatus::Unverified { .. }
            | FileStatus::Invalid { .. } => {}
        }
        let failed = file.status.failed();
        match file.status.into_shown() {
            Some(shown) => self
                .handle
                .report_file(&file.path.to_string_lossy(), shown, failed),
            None => self.handle.mark_file_done(failed),
        }
        Ok(())
    }

    /// Every ending joins the writer; only a complete run publishes staged output.
    /// Partial totals remain visible without claiming that a report was published.
    fn finish(
        &mut self,
        end: &RunEnding,
        summary: SummaryContext<'_>,
    ) -> crate::exit_codes::CommandResult<RenderedOutput> {
        let written = self.finish_writer(end);
        if matches!(written, Ok(AuditCompletion::Withheld(_))) {
            eprintln!(
                "Audit run did not complete; staged report was not published. Streaming output may be partial."
            );
        }
        match end {
            RunEnding::Complete(stats) => self.print_summary(stats.snapshot(), &written)?,
            RunEnding::NothingFound => eprintln!("{}", nothing_found_sentence(summary.label)),
            RunEnding::Stopped { stats, reason } => {
                eprintln!("{}", stop_sentence(*reason, stats.missing_files()));
                self.print_summary(stats.snapshot(), &written)?;
            }
            RunEnding::Incomplete { stats, cause } => {
                eprintln!(
                    "{}",
                    incomplete_sentence(stats.snapshot(), stats.missing_files(), cause)
                );
                self.print_summary(stats.snapshot(), &written)?;
            }
            RunEnding::Aborted(reason) => eprintln!("Error: {reason}"),
        }
        Ok(match written {
            Ok(_) => RenderedOutput::Complete,
            Err(_) => RenderedOutput::AuditFileIncomplete,
        })
    }

    /// An audit records findings ABOUT TRANSCRIPTS, so a cache event does not
    /// belong in the file, and it is not silently dropped either: the operator
    /// running the audit is at a terminal and gets the sentence there.
    ///
    /// This is the question the old stderr write let everyone avoid. Putting
    /// the event on the trait made someone answer it, which is the point.
    fn handle_cache_event(
        &mut self,
        event: &crate::commands::validate::cache::CacheEvent,
    ) -> crate::exit_codes::CommandResult {
        eprintln!("{}", event.sentence());
        Ok(())
    }

    /// The operator is at a terminal; a note about the run is not a finding
    /// about a transcript, so it does not go in the file.
    fn handle_notice(
        &mut self,
        notice: &super::shared::RunNotice,
    ) -> crate::exit_codes::CommandResult {
        eprintln!("{}", notice.sentence());
        Ok(())
    }

    fn interrupt_report(&self) -> super::shared::InterruptReport {
        super::shared::InterruptReport::OnStderr
    }
}
