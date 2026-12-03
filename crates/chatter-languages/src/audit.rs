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

use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use serde::Serialize;
use talkbank_language_audit::{
    DeclarationProblem, DefaultLanguageFinding, Detected, FileAbstention, LanguageAudit,
    LinguaDetectors, PrecodeVetting, RunExample, TagFinding, UndeclaredFinding, UnmarkedVetting,
    Verdict, audit_transcript, vet_precodes, vet_unmarked,
};

use talkbank_transform::worker_pool::PoolShortfall;

use talkbank_transform::json_lines::{wire_path, write_json_line};

use crate::{Format, Stop, outln, parser_init_failed};

/// Tag mismatches shown per file in the text report (the JSON has all).
const TEXT_EXAMPLES: usize = 3;

/// What happened to one file.
#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum FileOutcome {
    /// The file was audited.
    Audited {
        /// The verdicts that flag it, in check order; empty when none did.
        verdicts: Vec<Verdict>,
        /// The full audit.
        audit: Box<LanguageAudit>,
    },
    /// Its precodes were read (`--format precodes`).
    Vetted(Box<PrecodeVetting>),
    /// Its unmarked utterances were read (`--format unmarked`).
    VettedUnmarked(Box<UnmarkedVetting>),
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
    /// The parser failed on the file: a tool fault, not a verdict on it.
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

/// One JSON line.
#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Record<'a> {
    /// One file's outcome.
    File {
        file: std::borrow::Cow<'a, str>,
        #[serde(flatten)]
        outcome: &'a FileOutcome,
    },
    /// One file's precode readings: the record
    /// `talkbank_transform::language_vetting::VettingRecord::Precodes`
    /// reads back.
    Precodes {
        file: std::borrow::Cow<'a, str>,
        #[serde(flatten)]
        vetting: &'a PrecodeVetting,
    },
    /// One file's unmarked-utterance readings: the record
    /// `talkbank_transform::language_vetting::VettingRecord::Unmarked`
    /// reads back.
    Unmarked {
        file: std::borrow::Cow<'a, str>,
        #[serde(flatten)]
        vetting: &'a UnmarkedVetting,
    },
    /// The run's totals, last.
    Summary(&'a Totals),
}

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

    fn count(&mut self, outcome: &FileOutcome) {
        self.total_files += 1;
        let verdicts = match outcome {
            FileOutcome::Audited { verdicts, .. } => verdicts,
            // Per-utterance readings raise no file verdict.
            FileOutcome::Vetted(_) | FileOutcome::VettedUnmarked(_) => {
                self.audited += 1;
                return;
            }
            FileOutcome::ParserFault { .. } => {
                self.not_audited += 1;
                self.parser_faults += 1;
                return;
            }
            FileOutcome::Unreadable { .. }
            | FileOutcome::ParseErrors { .. }
            | FileOutcome::NoDeclaration { .. } => {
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
    let (sender, receiver) = crossbeam_channel::unbounded::<(InputIndex, FileOutcome)>();
    let (printed, pool) = std::thread::scope(|scope| {
        let printer = scope.spawn(|| print_in_order(&files, &receiver, format));
        let numbered = files
            .iter()
            .enumerate()
            .map(|(index, path)| (InputIndex(index), path));
        let pool = talkbank_transform::worker_pool::fan_out(numbered, jobs, |work| {
            let sender = sender.clone();
            let parser = seed.parser().map_err(|error| parser_init_failed(&error))?;
            for (index, path) in work {
                if sender
                    .send((index, audit_file(&parser, &detectors, path, format)))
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

    match format {
        Format::Json | Format::Precodes | Format::Unmarked => {
            write_record(&Record::Summary(&totals))?;
        }
        Format::Text => render_totals(&totals)?,
    }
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
fn print_in_order(
    files: &[PathBuf],
    outcomes: &crossbeam_channel::Receiver<(InputIndex, FileOutcome)>,
    format: Format,
) -> crate::Outcome<Totals> {
    let mut totals = Totals::default();
    let mut waiting: BTreeMap<InputIndex, FileOutcome> = BTreeMap::new();
    let mut next = InputIndex(0);
    for (index, outcome) in outcomes {
        waiting.insert(index, outcome);
        while let Some(outcome) = waiting.remove(&next) {
            write_outcome(&files[next.0], &outcome, format, &mut totals)?;
            next = InputIndex(next.0 + 1);
        }
    }
    for (index, outcome) in waiting {
        write_outcome(&files[index.0], &outcome, format, &mut totals)?;
    }
    Ok(totals)
}

/// Count and write one file's outcome.
fn write_outcome(
    path: &Path,
    outcome: &FileOutcome,
    format: Format,
    totals: &mut Totals,
) -> crate::Outcome {
    totals.count(outcome);
    match (format, outcome) {
        (Format::Precodes, FileOutcome::Vetted(vetting)) => write_record(&Record::Precodes {
            file: wire_path(path),
            vetting,
        }),
        (Format::Unmarked, FileOutcome::VettedUnmarked(vetting)) => {
            write_record(&Record::Unmarked {
                file: wire_path(path),
                vetting,
            })
        }
        (Format::Json | Format::Precodes | Format::Unmarked, _) => write_record(&Record::File {
            file: wire_path(path),
            outcome,
        }),
        (Format::Text, _) => render_file(path, outcome),
    }
}

/// Audit one file (or, for `--format precodes` and `--format unmarked`,
/// read its utterances), or say why it could not be audited.
fn audit_file(
    parser: &talkbank_parser::TreeSitterParser,
    detectors: &LinguaDetectors,
    path: &Path,
    format: Format,
) -> FileOutcome {
    let source = match std::fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) => {
            return FileOutcome::Unreadable {
                error: error.to_string(),
            };
        }
    };
    let file = match talkbank_transform::parse_source_with_parser(parser, &source)
        .admit_error_free(&talkbank_model::NullErrorSink)
    {
        Ok(file) => file,
        Err(refusal) => {
            return match &refusal {
                talkbank_model::ParseRefusal::ParseErrors(_) => FileOutcome::ParseErrors {
                    diagnostics: refusal.diagnostics().len(),
                },
                talkbank_model::ParseRefusal::Internal(_)
                | talkbank_model::ParseRefusal::UnreportedRecovery(_) => FileOutcome::ParserFault {
                    detail: refusal.to_string(),
                },
            };
        }
    };
    let audited = match format {
        Format::Text | Format::Json => {
            audit_transcript(&file, detectors).map(|audit| FileOutcome::Audited {
                verdicts: audit.verdicts(),
                audit: Box::new(audit),
            })
        }
        Format::Precodes => {
            vet_precodes(&file, detectors).map(|vetting| FileOutcome::Vetted(Box::new(vetting)))
        }
        Format::Unmarked => vet_unmarked(&file, detectors)
            .map(|vetting| FileOutcome::VettedUnmarked(Box::new(vetting))),
    };
    audited.unwrap_or_else(|problem| FileOutcome::NoDeclaration { problem })
}

/// Write one JSON line to stdout; a failed write ends the run.
fn write_record(record: &Record<'_>) -> crate::Outcome {
    use std::io::Write;
    let mut stdout = std::io::stdout().lock();
    write_json_line(&mut stdout, record)
        .and_then(|()| stdout.flush())
        .map_err(Stop::Output)
}

/// Render one file's outcome for a person.
fn render_file(path: &Path, outcome: &FileOutcome) -> crate::Outcome {
    let audit = match outcome {
        FileOutcome::Audited { verdicts, audit } => {
            let names: Vec<&str> = verdicts.iter().map(|verdict| verdict.name()).collect();
            match names.is_empty() {
                true => outln!("{}: no verdict", path.display()),
                false => outln!("{}: {}", path.display(), names.join(", ")),
            }
            audit
        }
        // `--format precodes` and `--format unmarked` write JSON only.
        FileOutcome::Vetted(_) | FileOutcome::VettedUnmarked(_) => return Ok(()),
        FileOutcome::Unreadable { error } => {
            outln!("{}: not audited: cannot read: {error}", path.display());
            return Ok(());
        }
        FileOutcome::ParseErrors { diagnostics } => {
            outln!(
                "{}: not audited: {diagnostics} parse diagnostic(s); run `chatter validate` on it",
                path.display()
            );
            return Ok(());
        }
        FileOutcome::ParserFault { detail } => {
            outln!("{}: not audited: parser fault: {detail}", path.display());
            return Ok(());
        }
        FileOutcome::NoDeclaration { problem } => {
            outln!(
                "{}: not audited: {}",
                path.display(),
                declaration_problem(*problem)
            );
            return Ok(());
        }
    };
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
        runs.too_short,
        runs.not_confident,
        runs.undecidable,
        runs.unsupported,
        runs.romanized,
        runs.not_declared,
        runs.no_detection,
        runs.detector_faults,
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
    match example.line {
        Some(line) => format!("line {line}"),
        None => "unplaced".to_owned(),
    }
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
