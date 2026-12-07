//! Streaming audit reporting for bulk validation runs.
//!
//! Audit mode needs to write JSONL diagnostics for large corpora without holding
//! all errors in memory. This module keeps that streaming behavior, but it no
//! longer shares a `BufWriter<File>` and stats accumulator behind mutexes.
//! Instead, [`AuditReporter`] owns a dedicated writer thread and exposes a
//! cloneable [`AuditReporterHandle`] for worker threads to send file results to.
//!
//! That split makes the concurrency boundary explicit:
//! - validation workers only send immutable audit events
//! - the writer thread owns file IO and summary accounting
//! - shutdown is a single `finish()` call that joins the writer thread and
//!   returns the final [`AuditStats`]

use std::io::Write;
use std::path::PathBuf;
use std::thread::JoinHandle;

use crossbeam_channel::{Receiver, Sender};
use talkbank_model::PositionedDiagnostics;

use talkbank_transform::diagnostics_wire::WireDiagnostic;
use talkbank_transform::validation_runner::{
    FileCompleteEvent, RunEnding, ValidationStatsSnapshot,
};

mod destination;
mod tally;
pub(crate) use destination::AuditDestination;
pub use destination::AuditDestinationError;
use tally::{AuditStats, AuditTally};

/// Number of in-flight audit messages allowed before worker threads block.
const AUDIT_CHANNEL_CAPACITY: usize = 256;

/// Cloneable worker-side handle used to report completed file results.
#[derive(Clone)]
pub struct AuditReporterHandle {
    sender: Sender<AuditCommand>,
}

impl AuditReporterHandle {
    /// Create a new reporting handle for the given audit command sender.
    fn new(sender: Sender<AuditCommand>) -> Self {
        Self { sender }
    }

    /// Send the completed file's visible diagnostics as one batch.
    pub fn report_file(&self, file: FileCompleteEvent) {
        if let Some(shown) = file.status.into_shown() {
            self.report_file_results(file.path, shown.into_positioned());
        }
    }

    fn report_file_results(&self, path: PathBuf, diagnostics: PositionedDiagnostics) {
        if !diagnostics.is_empty() {
            self.send(AuditCommand::File(AuditFile { path, diagnostics }));
        }
    }

    /// Send one audit command to the writer thread.
    fn send(&self, command: AuditCommand) {
        if let Err(error) = self.sender.send(command) {
            eprintln!(
                "Warning: Failed to send audit event to writer thread: {}",
                error
            );
        }
    }
}

/// Lifecycle owner for the dedicated audit writer thread: made together with
/// the handle workers send through, and the one way to stop and join it.
pub struct AuditReporter {
    /// Owned until explicit completion or drop-time cleanup consumes it.
    running: Option<RunningAudit>,
}

/// A live worker can be joined once; only its result supplies audit statistics.
struct RunningAudit {
    /// The writer thread's sender for the shutdown command.
    shutdown: Sender<AuditCommand>,
    /// The writer thread owned by this completion operation.
    worker: JoinHandle<std::io::Result<FinishedAudit>>,
}

impl AuditReporter {
    /// Start the writer from the destination admitted against this run's inputs.
    pub(crate) fn new(
        destination: AuditDestination,
    ) -> std::io::Result<(Self, AuditReporterHandle)> {
        let mut writer = destination.into_writer()?;
        let (sender, receiver) = crossbeam_channel::bounded(AUDIT_CHANNEL_CAPACITY);
        let worker = std::thread::spawn(move || {
            let stats = run_audit_writer(&mut writer, receiver)?;
            let publication = writer.finish()?;
            Ok(FinishedAudit { stats, publication })
        });
        let handle = AuditReporterHandle::new(sender.clone());
        Ok((
            Self {
                running: Some(RunningAudit {
                    shutdown: sender,
                    worker,
                }),
            },
            handle,
        ))
    }

    /// Join and flush the writer, returning output that still requires run admission.
    pub fn finish(mut self) -> std::io::Result<FinishedAudit> {
        self.running
            .take()
            .ok_or_else(|| std::io::Error::other("audit writer was already consumed"))?
            .finish()
    }
}

impl RunningAudit {
    /// Consume the worker and return its actual completion, including failures.
    fn finish(self) -> std::io::Result<FinishedAudit> {
        // A closed channel means the writer is already gone; joining says why.
        let _ = self.shutdown.send(AuditCommand::Shutdown);
        self.worker
            .join()
            .map_err(|_| std::io::Error::other("audit writer thread panicked"))?
    }
}

/// Successfully flushed output, still unpublished until a complete run admits it.
pub struct FinishedAudit {
    stats: AuditStats,
    publication: destination::PendingPublication,
}

/// Publication outcome keeps a complete writer distinct from a complete run.
pub enum AuditCompletion<'run> {
    /// A complete run published its regular report or finished its stream.
    Published(AuditSummary<'run>),
    /// The writer finished and staged output was discarded. A stopped or
    /// incomplete run retains its partial summary.
    Withheld(Option<AuditSummary<'run>>),
}

/// The writer's tally joined to the run that authorized its disposition.
pub struct AuditSummary<'run> {
    audit: AuditStats,
    run: &'run ValidationStatsSnapshot,
}

impl AuditSummary<'_> {
    pub fn print(&self) -> crate::exit_codes::CommandResult {
        self.audit.print_summary(self.run)
    }
}

impl FinishedAudit {
    /// Run completion, not validation success, authorizes regular report publication.
    pub fn conclude<'run>(self, end: &'run RunEnding) -> std::io::Result<AuditCompletion<'run>> {
        match end {
            RunEnding::Complete(stats) => Ok(AuditCompletion::Published(AuditSummary {
                audit: self.publish()?,
                run: stats.snapshot(),
            })),
            RunEnding::Stopped { stats, .. } | RunEnding::Incomplete { stats, .. } => {
                Ok(AuditCompletion::Withheld(Some(AuditSummary {
                    audit: self.stats,
                    run: stats.snapshot(),
                })))
            }
            RunEnding::NothingFound | RunEnding::Aborted(_) => Ok(AuditCompletion::Withheld(None)),
        }
    }

    /// Publish a completed run's report. Dropping this value discards staged output.
    fn publish(self) -> std::io::Result<AuditStats> {
        self.publication.publish()?;
        Ok(self.stats)
    }
}

impl Drop for AuditReporter {
    /// Join on drop; discard staged regular output without publishing it.
    fn drop(&mut self) {
        if let Some(running) = self.running.take()
            && let Err(error) = running.finish()
        {
            eprintln!("Warning: Failed to finalize audit output: {}", error);
        }
    }
}

/// Commands sent from validation workers to the audit writer thread.
enum AuditCommand {
    File(AuditFile),
    /// Stop the writer thread after all earlier commands have been processed.
    Shutdown,
}

/// A single file's positioned findings in the run's emission order.
struct AuditFile {
    path: PathBuf,
    diagnostics: PositionedDiagnostics,
}

/// Where the writer thread's output stands: writing, or failed at its first
/// write error, after which it writes nothing more (an audit file with a hole
/// in it would read as a complete one).
enum AuditOutput<W: Write> {
    /// Every record so far reached the buffer.
    Writing(W),
    /// A write failed; the file is incomplete.
    Failed(std::io::Error),
}

/// Run the dedicated audit writer loop until it receives a shutdown command.
///
/// Every command is consumed even after a write failure, so the workers
/// sending to the bounded channel never block; the failure is returned at
/// the end, so the run that wrote an incomplete audit file fails.
fn run_audit_writer<W: Write>(
    writer: W,
    receiver: Receiver<AuditCommand>,
) -> std::io::Result<AuditStats> {
    let mut tally = AuditTally::default();
    let mut output = AuditOutput::Writing(writer);

    for command in receiver {
        match command {
            AuditCommand::File(file) => {
                if let AuditOutput::Writing(writer) = &mut output
                    && let Err(error) = write_file(writer, &mut tally, file)
                {
                    output = AuditOutput::Failed(error);
                }
            }
            AuditCommand::Shutdown => break,
        }
    }

    match output {
        AuditOutput::Writing(mut writer) => {
            writer.flush()?;
            Ok(AuditStats(tally))
        }
        AuditOutput::Failed(failure) => Err(failure),
    }
}

// The lossy path is the existing display string on the JSONL wire.
// Distinct-file accounting uses the runner's admitted batches.
#[allow(clippy::disallowed_methods)]
fn write_file(
    writer: &mut impl Write,
    tally: &mut AuditTally,
    file: AuditFile,
) -> std::io::Result<()> {
    let display = file.path.to_string_lossy();
    let mut batch = tally.file();
    for diagnostic in WireDiagnostic::iter(&file.diagnostics) {
        batch.record(diagnostic.code());
        write_error_record(writer, &display, diagnostic)?;
    }
    Ok(())
}

/// One audit JSONL record: a single diagnostic of one file, an error or a
/// warning: the file name, then exactly the diagnostic `--format json`
/// writes (code, severity, message, line, column), so the two wires cannot
/// drift apart. The book's diagnostic contract documents this shape.
#[derive(serde::Serialize)]
struct AuditRecord<'a> {
    /// The file, as the run names it.
    file: &'a str,
    /// The diagnostic, as every diagnostics record carries it.
    #[serde(flatten)]
    diagnostic: WireDiagnostic<'a>,
}

/// Write one JSONL audit record for a single parse or validation error.
fn write_error_record(
    writer: &mut impl Write,
    file_path: &str,
    diagnostic: WireDiagnostic<'_>,
) -> std::io::Result<()> {
    let record = AuditRecord {
        file: file_path,
        diagnostic,
    };
    serde_json::to_writer(&mut *writer, &record).map_err(std::io::Error::from)?;
    writeln!(writer)
}

#[cfg(test)]
mod tests;
