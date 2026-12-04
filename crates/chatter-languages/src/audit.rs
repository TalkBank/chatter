//! `chatter-languages`: compare each transcript's language labels with what
//! a language detector says its words are.
//!
//! The audit itself is `talkbank_language_audit`; this binary
//! only expands the path arguments, parses each file, and renders the typed
//! findings once, as text or as JSON lines. It reads; it writes nothing.
//!
//! # Exit status
//!
//! Findings are the audit's result, not a failure: a run that audits every
//! file exits 0 whatever it found. A file that could not be audited (it
//! cannot be read, has parse errors, or has no usable `@Languages`) is
//! reported and the run goes on to the next file; the run then exits 1,
//! because its result does not cover every input. A tool fault (the parser
//! failing, a worker unable to start or dying) exits 3.
//!
//! # Parallelism
//!
//! Files go through the shared worker pool
//! (`talkbank_transform::worker_pool::fan_out`). The grammar is admitted
//! once (`ParserSeed`) and each worker makes its parser from it; all share
//! the one set of detectors, whose models lingua loads once per process.
//! Workers send `(InputIndex, outcome)` to one printer thread, which holds
//! early arrivals until their turn and writes every record in input order,
//! so the report is the same for any `--jobs`. It holds the outcomes that
//! overtook a slower file (one very slow file can make that most of the
//! run). If a worker dies, the file it had has no outcome; the printer still
//! writes everything after that gap, in order, once the workers are done,
//! and the pool's shortfall says how many files have none. A printer that
//! cannot write (a closed pipe) returns, which closes the channel, and each
//! worker stops at its next send.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use serde::Serialize;
use talkbank_language_audit::{
    DeclarationProblem, DefaultLanguageFinding, Detected, FileAbstention, LanguageAudit,
    LinguaDetectors, OrderVetting, PrecodeVetting, RunExample, RunsRefusal, ShortcutVetting,
    TagFinding, UndeclaredFinding, UnmarkedVetting, Verdict, assess_orders, audit_transcript,
    read_shortcuts, vet_precodes, vet_unmarked,
};
use talkbank_transform::ErrorFreeSourceChat;
use talkbank_transform::json_lines::{wire_path, write_json_line};
use talkbank_transform::language_vetting::EvidenceRecord;
use talkbank_transform::worker_pool::PoolShortfall;

use crate::{Format, Stop, outln, parser_init_failed};

/// Tag mismatches shown per file in the text report (the JSON has all).
const TEXT_EXAMPLES: usize = 3;

/// What happened to one file: what its mode read from it, or why nothing
/// was read.
enum FileOutcome<R> {
    /// The file was read in the run's mode.
    Read(R),
    /// The file could not be read.
    NotRead(NotRead),
}

/// Why a file was not read. Serialized as the `status` of its `file`
/// record, in every JSON mode.
#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum NotRead {
    /// The file could not be read.
    Unreadable {
        /// The read error, for a person.
        error: String,
    },
    /// The file has parse errors; a recovered model is not the file.
    ParseErrors {
        /// How many parse diagnostics it has.
        diagnostics: usize,
    },
    /// The parser failed on the file, or left an utterance it cannot place:
    /// a tool fault, not a verdict on it.
    ParserFault {
        /// The failure, for a person.
        detail: String,
    },
    /// The file has no usable `@Languages` declaration.
    NoDeclaration {
        /// Why.
        problem: DeclarationProblem,
    },
}

impl From<RunsRefusal> for NotRead {
    fn from(refusal: RunsRefusal) -> Self {
        match refusal {
            RunsRefusal::Declaration(problem) => Self::NoDeclaration { problem },
            RunsRefusal::Unlocated(unlocated) => Self::ParserFault {
                detail: unlocated.to_string(),
            },
        }
    }
}

/// A whole-file audit (`--format text` and `--format json`).
#[derive(Serialize)]
#[serde(tag = "status", rename = "audited")]
struct Audited {
    /// The verdicts that flag it, in check order; empty when none did.
    verdicts: Vec<Verdict>,
    /// The full audit.
    audit: Box<LanguageAudit>,
}

/// The payload of a `file` record: the file's path and its status, either
/// an [`Audited`] or a [`NotRead`].
#[derive(Serialize)]
struct FileRecord<'a, Status> {
    file: Cow<'a, str>,
    #[serde(flatten)]
    status: &'a Status,
}

/// One JSON line, in the shared evidence format; a mode fills the record
/// types it writes and leaves the others as `()`, never constructed.
type Line<'a, Precode, Unmarked, Orders, Shortcuts, File> =
    EvidenceRecord<Precode, Unmarked, Orders, Shortcuts, File, &'a Totals>;

/// The run's totals.
#[derive(Default, Serialize)]
struct Totals {
    /// Files named by the arguments.
    total_files: usize,
    /// Files audited.
    audited: usize,
    /// Files that could not be audited (unreadable, parse errors, no
    /// `@Languages`), including parser faults.
    not_audited: usize,
    /// Files the parser failed on (a tool fault).
    parser_faults: usize,
    /// Audited files with at least one verdict.
    flagged: usize,
    /// Files with each verdict.
    default_language_mismatch: usize,
    /// Files whose default text no declared language clearly holds.
    mixed_default_language: usize,
    /// Files whose default text is in an undeclared language.
    undeclared_language: usize,
    /// Files with at least one mistagged run.
    tag_mismatch: usize,
}

impl Totals {
    /// Files that produced no outcome at all (a worker died with them):
    /// counted, as not audited.
    fn no_outcome(&mut self, missing: NonZeroUsize) {
        self.total_files += missing.get();
        self.not_audited += missing.get();
    }

    /// Count one file: read, with its verdicts (none for a per-utterance
    /// reading), or not.
    fn count(&mut self, outcome: Result<&[Verdict], &NotRead>) {
        self.total_files += 1;
        let verdicts = match outcome {
            Ok(verdicts) => verdicts,
            Err(NotRead::ParserFault { .. }) => {
                self.not_audited += 1;
                self.parser_faults += 1;
                return;
            }
            Err(
                NotRead::Unreadable { .. }
                | NotRead::ParseErrors { .. }
                | NotRead::NoDeclaration { .. },
            ) => {
                self.not_audited += 1;
                return;
            }
        };
        self.audited += 1;
        if !verdicts.is_empty() {
            self.flagged += 1;
        }
        for verdict in verdicts {
            let counter = match verdict {
                Verdict::DefaultLanguageMismatch => &mut self.default_language_mismatch,
                Verdict::MixedDefaultLanguage => &mut self.mixed_default_language,
                Verdict::UndeclaredLanguage => &mut self.undeclared_language,
                Verdict::TagMismatch => &mut self.tag_mismatch,
            };
            *counter += 1;
        }
    }
}

/// One `--format`: what is read from each file and how it is written.
///
/// Each format is its own type, so a file read in one mode can only be
/// written by that mode: no format meets another format's reading, and no
/// match needs an arm for the pairings that cannot happen.
trait Mode: Sync {
    /// What one file yields in this mode.
    type Read: Send;

    /// Read one parsed file.
    fn read(
        &self,
        file: &ErrorFreeSourceChat<'_>,
        detectors: &LinguaDetectors,
    ) -> Result<Self::Read, RunsRefusal>;

    /// The file verdicts a reading raises, for the totals.
    fn verdicts(read: &Self::Read) -> &[Verdict];

    /// Write one file's outcome.
    fn write(&self, path: &Path, outcome: FileOutcome<Self::Read>) -> crate::Outcome;

    /// Write the run's totals, last.
    fn finish(&self, totals: &Totals) -> crate::Outcome;
}

/// `--format text`: a per-file report for a person.
struct TextReport;
/// `--format json`: one `file` record per file.
struct JsonReport;
/// `--format precodes`: one `precodes` record per file.
struct PrecodeReadings;
/// `--format unmarked`: one `unmarked` record per file.
struct UnmarkedReadings;
/// `--format orders`: one `orders` record per file.
struct OrderReadings;
/// `--format shortcuts`: one `shortcuts` record per file.
struct ShortcutReadings;

/// The whole-file audit both report modes read.
fn audit(
    file: &ErrorFreeSourceChat<'_>,
    detectors: &LinguaDetectors,
) -> Result<Audited, RunsRefusal> {
    audit_transcript(file, detectors).map(|audit| Audited {
        verdicts: audit.verdicts(),
        audit: Box::new(audit),
    })
}

/// Write a JSON file's not-read outcome as its `file` record.
fn write_not_read(path: &Path, not_read: &NotRead) -> crate::Outcome {
    write_record(&Line::<(), (), (), (), _>::File(FileRecord {
        file: wire_path(path),
        status: not_read,
    }))
}

/// Write the totals as the last JSON line.
fn write_summary(totals: &Totals) -> crate::Outcome {
    write_record(&Line::<(), (), (), (), ()>::Summary(totals))
}

impl Mode for TextReport {
    type Read = Audited;

    fn read(
        &self,
        file: &ErrorFreeSourceChat<'_>,
        detectors: &LinguaDetectors,
    ) -> Result<Audited, RunsRefusal> {
        audit(file, detectors)
    }

    fn verdicts(read: &Audited) -> &[Verdict] {
        &read.verdicts
    }

    fn write(&self, path: &Path, outcome: FileOutcome<Audited>) -> crate::Outcome {
        match outcome {
            FileOutcome::Read(audited) => render_audit(path, &audited),
            FileOutcome::NotRead(not_read) => render_not_read(path, &not_read),
        }
    }

    fn finish(&self, totals: &Totals) -> crate::Outcome {
        render_totals(totals)
    }
}

impl Mode for JsonReport {
    type Read = Audited;

    fn read(
        &self,
        file: &ErrorFreeSourceChat<'_>,
        detectors: &LinguaDetectors,
    ) -> Result<Audited, RunsRefusal> {
        audit(file, detectors)
    }

    fn verdicts(read: &Audited) -> &[Verdict] {
        &read.verdicts
    }

    fn write(&self, path: &Path, outcome: FileOutcome<Audited>) -> crate::Outcome {
        match outcome {
            FileOutcome::Read(audited) => {
                write_record(&Line::<(), (), (), (), _>::File(FileRecord {
                    file: wire_path(path),
                    status: &audited,
                }))
            }
            FileOutcome::NotRead(not_read) => write_not_read(path, &not_read),
        }
    }

    fn finish(&self, totals: &Totals) -> crate::Outcome {
        write_summary(totals)
    }
}

impl Mode for PrecodeReadings {
    type Read = PrecodeVetting;

    fn read(
        &self,
        file: &ErrorFreeSourceChat<'_>,
        detectors: &LinguaDetectors,
    ) -> Result<PrecodeVetting, RunsRefusal> {
        vet_precodes(file, detectors)
    }

    fn verdicts(_: &PrecodeVetting) -> &[Verdict] {
        // Per-utterance readings raise no file verdict.
        &[]
    }

    fn write(&self, path: &Path, outcome: FileOutcome<PrecodeVetting>) -> crate::Outcome {
        match outcome {
            FileOutcome::Read(mut vetting) => {
                vetting.file = Some(wire_path(path).into_owned());
                write_record(&Line::<_, (), (), (), ()>::Precodes(vetting))
            }
            FileOutcome::NotRead(not_read) => write_not_read(path, &not_read),
        }
    }

    fn finish(&self, totals: &Totals) -> crate::Outcome {
        write_summary(totals)
    }
}

impl Mode for UnmarkedReadings {
    type Read = UnmarkedVetting;

    fn read(
        &self,
        file: &ErrorFreeSourceChat<'_>,
        detectors: &LinguaDetectors,
    ) -> Result<UnmarkedVetting, RunsRefusal> {
        vet_unmarked(file, detectors)
    }

    fn verdicts(_: &UnmarkedVetting) -> &[Verdict] {
        // Per-utterance readings raise no file verdict.
        &[]
    }

    fn write(&self, path: &Path, outcome: FileOutcome<UnmarkedVetting>) -> crate::Outcome {
        match outcome {
            FileOutcome::Read(mut unmarked) => {
                unmarked.vetting.file = Some(wire_path(path).into_owned());
                write_record(&Line::<(), _, (), (), ()>::Unmarked(unmarked))
            }
            FileOutcome::NotRead(not_read) => write_not_read(path, &not_read),
        }
    }

    fn finish(&self, totals: &Totals) -> crate::Outcome {
        write_summary(totals)
    }
}

impl Mode for OrderReadings {
    type Read = OrderVetting;

    fn read(
        &self,
        file: &ErrorFreeSourceChat<'_>,
        detectors: &LinguaDetectors,
    ) -> Result<OrderVetting, RunsRefusal> {
        assess_orders(file, detectors)
    }

    fn verdicts(_: &OrderVetting) -> &[Verdict] {
        // A proposal is for a person to decide; it raises no file verdict.
        &[]
    }

    fn write(&self, path: &Path, outcome: FileOutcome<OrderVetting>) -> crate::Outcome {
        match outcome {
            FileOutcome::Read(mut orders) => {
                orders.file = Some(wire_path(path).into_owned());
                write_record(&Line::<(), (), _, (), ()>::Orders(orders))
            }
            FileOutcome::NotRead(not_read) => write_not_read(path, &not_read),
        }
    }

    fn finish(&self, totals: &Totals) -> crate::Outcome {
        write_summary(totals)
    }
}

impl Mode for ShortcutReadings {
    type Read = ShortcutVetting;

    fn read(
        &self,
        file: &ErrorFreeSourceChat<'_>,
        detectors: &LinguaDetectors,
    ) -> Result<ShortcutVetting, RunsRefusal> {
        read_shortcuts(file, detectors)
    }

    fn verdicts(_: &ShortcutVetting) -> &[Verdict] {
        // Per-word readings raise no file verdict.
        &[]
    }

    fn write(&self, path: &Path, outcome: FileOutcome<ShortcutVetting>) -> crate::Outcome {
        match outcome {
            FileOutcome::Read(mut shortcuts) => {
                shortcuts.file = Some(wire_path(path).into_owned());
                write_record(&Line::<(), (), (), _, ()>::Shortcuts(shortcuts))
            }
            FileOutcome::NotRead(not_read) => write_not_read(path, &not_read),
        }
    }

    fn finish(&self, totals: &Totals) -> crate::Outcome {
        write_summary(totals)
    }
}

/// A file's position in the input: what the report is ordered by. Made only
/// by numbering the input files, and used only to find a file and order its
/// outcome.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct InputIndex(usize);

/// How a run ends, from best to worst: a run takes the worst it meets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum RunEnd {
    /// Every file was audited.
    Clean,
    /// Some file could not be audited (unreadable, parse errors, no
    /// declaration): exit 1.
    InputRefused,
    /// The tool failed (a parser fault, a worker that could not start or
    /// died, a file with no outcome): exit 3.
    ToolFault,
}

/// Run the language audit over `paths` on `jobs` workers.
pub(crate) fn run_language_audit(
    paths: &[PathBuf],
    format: Format,
    jobs: Option<NonZeroUsize>,
) -> crate::Outcome {
    match format {
        Format::Text => run(paths, jobs, &TextReport),
        Format::Json => run(paths, jobs, &JsonReport),
        Format::Precodes => run(paths, jobs, &PrecodeReadings),
        Format::Unmarked => run(paths, jobs, &UnmarkedReadings),
        Format::Orders => run(paths, jobs, &OrderReadings),
        Format::Shortcuts => run(paths, jobs, &ShortcutReadings),
    }
}

/// Run `mode` over `paths` on `jobs` workers.
fn run<M: Mode>(paths: &[PathBuf], jobs: Option<NonZeroUsize>, mode: &M) -> crate::Outcome {
    let files = talkbank_transform::paths::inputs::readable_transcripts(paths)
        .map_err(|refusal| {
            eprintln!("ERROR: {refusal}");
            Stop::Refused
        })?
        .into_paths();
    let seed = talkbank_parser::ParserSeed::new().map_err(|error| {
        eprintln!("ERROR: {}", parser_init_failed(&error));
        Stop::Internal
    })?;
    let detectors = LinguaDetectors::new();
    let (sender, receiver) = crossbeam_channel::unbounded::<(InputIndex, FileOutcome<M::Read>)>();
    let (printed, pool) = std::thread::scope(|scope| {
        let printer = scope.spawn(|| print_in_order(&files, &receiver, mode));
        let numbered = files
            .iter()
            .enumerate()
            .map(|(index, path)| (InputIndex(index), path));
        let pool = talkbank_transform::worker_pool::fan_out(numbered, jobs, |work| {
            let sender = sender.clone();
            let parser = seed.parser().map_err(|error| parser_init_failed(&error))?;
            for (index, path) in work {
                if sender
                    .send((index, read_file(&parser, &detectors, path, mode)))
                    .is_err()
                {
                    // The printer has stopped; nothing more can be reported.
                    break;
                }
            }
            Ok::<(), String>(())
        });
        // The workers' clones are gone; dropping the original ends the
        // printer's stream once it has drained.
        drop(sender);
        let printed = match printer.join() {
            Ok(printed) => printed,
            Err(panic) => std::panic::resume_unwind(panic),
        };
        (printed, pool)
    });
    let mut totals = printed?;

    let mut end = match (totals.parser_faults, totals.not_audited) {
        (0, 0) => RunEnd::Clean,
        (0, _) => RunEnd::InputRefused,
        (_, _) => RunEnd::ToolFault,
    };
    // A worker that could not make its parser audited nothing.
    for refusal in pool
        .results
        .iter()
        .filter_map(|result| result.as_ref().err())
    {
        end = end.max(RunEnd::ToolFault);
        eprintln!("ERROR: {refusal}");
    }
    // Worker faults and files with no outcome, measured by the pool's one
    // reading; files with none are counted as not audited in the summary.
    for shortfall in pool.outcome.shortfalls(files.len(), totals.total_files) {
        end = end.max(RunEnd::ToolFault);
        eprintln!("ERROR: language audit: {shortfall}");
        match shortfall {
            PoolShortfall::Missing(missing) => totals.no_outcome(missing),
            PoolShortfall::Fault(_) | PoolShortfall::Surplus { .. } => {}
        }
    }

    mode.finish(&totals)?;
    match end {
        RunEnd::Clean => Ok(()),
        RunEnd::InputRefused => Err(Stop::Refused),
        RunEnd::ToolFault => Err(Stop::Internal),
    }
}

/// Write every outcome that arrives on `outcomes` in input order, and count
/// them. An outcome that arrives before an earlier file's is held until that
/// one is written; when the stream ends, outcomes still held (behind a file
/// whose worker died) are written in order too, so no audited file goes
/// unreported.
fn print_in_order<M: Mode>(
    files: &[PathBuf],
    outcomes: &crossbeam_channel::Receiver<(InputIndex, FileOutcome<M::Read>)>,
    mode: &M,
) -> crate::Outcome<Totals> {
    let mut totals = Totals::default();
    let mut waiting: BTreeMap<InputIndex, FileOutcome<M::Read>> = BTreeMap::new();
    let mut next = InputIndex(0);
    let mut write = |index: InputIndex, outcome: FileOutcome<M::Read>| {
        totals.count(match &outcome {
            FileOutcome::Read(read) => Ok(M::verdicts(read)),
            FileOutcome::NotRead(not_read) => Err(not_read),
        });
        mode.write(&files[index.0], outcome)
    };
    for (index, outcome) in outcomes {
        waiting.insert(index, outcome);
        while let Some(outcome) = waiting.remove(&next) {
            write(next, outcome)?;
            next = InputIndex(next.0 + 1);
        }
    }
    for (index, outcome) in waiting {
        write(index, outcome)?;
    }
    Ok(totals)
}

/// Read one file in `mode`, or say why it could not be read.
fn read_file<M: Mode>(
    parser: &talkbank_parser::TreeSitterParser,
    detectors: &LinguaDetectors,
    path: &Path,
    mode: &M,
) -> FileOutcome<M::Read> {
    let source = match std::fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) => {
            return FileOutcome::NotRead(NotRead::Unreadable {
                error: error.to_string(),
            });
        }
    };
    let file = match talkbank_transform::parse_source_with_parser(parser, &source)
        .admit_error_free(&talkbank_model::NullErrorSink)
    {
        Ok(file) => file,
        Err(refusal) => {
            return FileOutcome::NotRead(match &refusal {
                talkbank_model::ParseRefusal::ParseErrors(_) => NotRead::ParseErrors {
                    diagnostics: refusal.diagnostics().len(),
                },
                talkbank_model::ParseRefusal::Internal(_)
                | talkbank_model::ParseRefusal::UnreportedRecovery(_) => NotRead::ParserFault {
                    detail: refusal.to_string(),
                },
            });
        }
    };
    match mode.read(&file, detectors) {
        Ok(read) => FileOutcome::Read(read),
        Err(refusal) => FileOutcome::NotRead(refusal.into()),
    }
}

/// Write one JSON line to stdout; a failed write ends the run.
fn write_record<P: Serialize, U: Serialize, O: Serialize, S: Serialize, F: Serialize>(
    record: &Line<'_, P, U, O, S, F>,
) -> crate::Outcome {
    use std::io::Write;
    let mut stdout = std::io::stdout().lock();
    write_json_line(&mut stdout, record)
        .and_then(|()| stdout.flush())
        .map_err(Stop::Output)
}

/// Render a file that could not be read, for a person.
fn render_not_read(path: &Path, not_read: &NotRead) -> crate::Outcome {
    match not_read {
        NotRead::Unreadable { error } => {
            outln!("{}: not audited: cannot read: {error}", path.display());
        }
        NotRead::ParseErrors { diagnostics } => {
            outln!(
                "{}: not audited: {diagnostics} parse diagnostic(s); run `chatter validate` on it",
                path.display()
            );
        }
        NotRead::ParserFault { detail } => {
            outln!("{}: not audited: parser fault: {detail}", path.display());
        }
        NotRead::NoDeclaration { problem } => {
            outln!(
                "{}: not audited: {}",
                path.display(),
                declaration_problem(*problem)
            );
        }
    }
    Ok(())
}

/// Render one audited file, for a person.
fn render_audit(path: &Path, Audited { verdicts, audit }: &Audited) -> crate::Outcome {
    let names: Vec<&str> = verdicts.iter().map(|verdict| verdict.name()).collect();
    match names.is_empty() {
        true => outln!("{}: no verdict", path.display()),
        false => outln!("{}: {}", path.display(), names.join(", ")),
    }
    outln!("  declared: {}", codes_text(audit.declared.iter(), ", "));
    if !audit.unsupported.is_empty() {
        outln!(
            "  not modelled by the detector: {}",
            codes_text(audit.unsupported.iter(), ", ")
        );
    }
    render_default(&audit.default_language)?;
    render_undeclared(&audit.undeclared_language)?;
    render_tags(&audit.tags)?;
    let runs = &audit.runs;
    outln!(
        "  runs: {} ({} default, {} marked), {} judged; not judged: {} too short, {} not confident, {} undecidable, {} unsupported, {} possibly romanized, {} undeclared label, {} no detection, {} detector fault; {} word(s) with no single language",
        runs.runs,
        runs.default_runs,
        runs.tagged_runs,
        runs.judged,
        runs.unjudged.too_short,
        runs.unjudged.not_confident,
        runs.unjudged.undecidable,
        runs.unjudged.unsupported,
        runs.unjudged.romanized,
        runs.unjudged.not_declared,
        runs.unjudged.no_detection,
        runs.unjudged.detector_faults,
        runs.unlabelled_words
    );
    Ok(())
}

fn render_default(finding: &DefaultLanguageFinding) -> crate::Outcome {
    match finding {
        DefaultLanguageFinding::Consistent { votes } => {
            outln!("  default language: consistent ({})", votes_text(votes));
        }
        DefaultLanguageFinding::Mismatch {
            primary,
            winner,
            votes,
            examples,
        } => {
            outln!(
                "  default language: MISMATCH: unmarked lines are {}, not the primary {} ({})",
                detected_text(winner),
                primary.as_str(),
                votes_text(votes)
            );
            render_examples(examples)?;
        }
        DefaultLanguageFinding::Mixed {
            primary,
            votes,
            examples,
        } => {
            outln!(
                "  default language: MIXED: no language clearly holds the unmarked lines, labelled {} ({})",
                primary.as_str(),
                votes_text(votes)
            );
            render_examples(examples)?;
        }
        DefaultLanguageFinding::Abstained(reason) => {
            outln!(
                "  default language: not judged: {}",
                abstention_text(reason)
            );
        }
    }
    Ok(())
}

fn render_undeclared(finding: &UndeclaredFinding) -> crate::Outcome {
    match finding {
        UndeclaredFinding::WithinDeclaration {
            detected,
            confidence,
        } => outln!(
            "  open detector: {} ({:.2}), declared",
            detected.code(),
            confidence.value()
        ),
        UndeclaredFinding::Unclear {
            detected,
            confidence,
        } => outln!(
            "  open detector: {} ({:.2}), not declared but not clear",
            detected.code(),
            confidence.value()
        ),
        UndeclaredFinding::Undeclared {
            detected,
            confidence,
        } => outln!(
            "  open detector: UNDECLARED: unmarked lines are {} ({:.2}), which @Languages does not declare",
            detected.code(),
            confidence.value()
        ),
        UndeclaredFinding::Abstained(reason) => {
            outln!("  open detector: not judged: {}", abstention_text(reason));
        }
    }
    Ok(())
}

fn render_tags(finding: &TagFinding) -> crate::Outcome {
    match finding {
        TagFinding::NoneFound { tagged_runs } => {
            outln!("  marked runs: no mismatch in {tagged_runs}");
        }
        TagFinding::Mismatches { mismatches } => {
            outln!("  marked runs: {} MISMATCH(ES)", mismatches.len());
            for mismatch in mismatches.iter().take(TEXT_EXAMPLES) {
                outln!(
                    "    {}: marked {} but reads as {} ({:.2}): {}",
                    line_text(&mismatch.example),
                    mismatch.label.code.as_str(),
                    detected_text(&mismatch.detected),
                    mismatch.confidence.value(),
                    mismatch.example.text
                );
            }
            if mismatches.len() > TEXT_EXAMPLES {
                outln!("    ... and {} more", mismatches.len() - TEXT_EXAMPLES);
            }
        }
        TagFinding::Abstained(reason) => {
            outln!("  marked runs: not judged: {}", abstention_text(reason));
        }
    }
    Ok(())
}

fn render_examples(examples: &[RunExample]) -> crate::Outcome {
    // The policy already keeps at most `MAX_EXAMPLES`.
    for example in examples {
        outln!("    {}: {}", line_text(example), example.text);
    }
    Ok(())
}

fn render_totals(totals: &Totals) -> crate::Outcome {
    outln!();
    outln!(
        "{} file(s): {} audited, {} not audited ({} parser fault(s)); {} flagged ({} default-language-mismatch, {} mixed-default-language, {} undeclared-language, {} tag-mismatch)",
        totals.total_files,
        totals.audited,
        totals.not_audited,
        totals.parser_faults,
        totals.flagged,
        totals.default_language_mismatch,
        totals.mixed_default_language,
        totals.undeclared_language,
        totals.tag_mismatch
    );
    Ok(())
}

/// Language codes joined by `separator`.
fn codes_text<'a>(
    codes: impl Iterator<Item = &'a talkbank_model::model::LanguageCode>,
    separator: &str,
) -> String {
    codes
        .map(talkbank_model::model::LanguageCode::as_str)
        .collect::<Vec<_>>()
        .join(separator)
}

fn line_text(example: &RunExample) -> String {
    format!("line {}", example.line)
}

fn detected_text(detected: &Detected) -> String {
    match detected {
        Detected::Language(code) => code.as_str().to_owned(),
        Detected::OneOf(languages) => format!("one of {}", codes_text(languages.iter(), "/")),
        Detected::Outside(language) => format!("{} (not declared)", language.code()),
    }
}

fn votes_text(votes: &[talkbank_language_audit::Votes]) -> String {
    match votes.is_empty() {
        true => "no runs judged".to_owned(),
        false => votes
            .iter()
            .map(|vote| format!("{} {}", detected_text(&vote.detected), vote.runs))
            .collect::<Vec<_>>()
            .join(", "),
    }
}

fn abstention_text(reason: &FileAbstention) -> String {
    match reason {
        FileAbstention::Unsupported { code } => {
            format!("the detector has no model for {}", code.as_str())
        }
        FileAbstention::Romanized { code } => format!(
            "the text is in Latin script, and the model for {} reads only its own script (the text may be romanized)",
            code.as_str()
        ),
        FileAbstention::Undecidable { languages } => format!(
            "the detector cannot tell {} apart",
            codes_text(languages.iter(), " and ")
        ),
        FileAbstention::OneDetectableLanguage => {
            "fewer than two declared languages the detector models".to_owned()
        }
        FileAbstention::NoDetectableLanguage => {
            "no declared language the detector models".to_owned()
        }
        FileAbstention::TooFewJudgedRuns { judged, required } => {
            format!("{judged} run(s) judged, {required} needed")
        }
        FileAbstention::TooShort(short) => format!(
            "too little unmarked text ({} letters, {} needed)",
            short.letters.weight(),
            short.required.count()
        ),
        FileAbstention::NoDetection => "the detector scored nothing".to_owned(),
        FileAbstention::DetectorFault(fault) => format!("detector fault: {fault}"),
    }
}

const fn declaration_problem(problem: DeclarationProblem) -> &'static str {
    match problem {
        DeclarationProblem::Absent => "no @Languages header",
        DeclarationProblem::Rejected => "the @Languages header cannot be read",
        DeclarationProblem::Empty => "the @Languages header names no language",
        DeclarationProblem::Repeated => "more than one @Languages header",
    }
}
