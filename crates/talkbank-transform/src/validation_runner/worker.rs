//! Worker-thread execution logic for validation and optional roundtrip.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#Headers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>

use super::cancel::{CancelSignal, ErrorBudget};
use super::config::{ParserKind, RoundtripCheck, RunCache, ValidationConfig};
use super::roundtrip::{self, RoundtripResult};
use super::types::{
    CacheUse, FailedAttempt, FileCompleteEvent, FileDiagnostics, FileStatus, RoundtripVerdict,
    ValidationEvent, ValidationTally,
};
use crate::paths::StoredTranscript;
mod cache;
use cache::{CacheBinding, RoundtripLookup, RoundtripResolution, Served, cached_roundtrip_status};
use crossbeam_channel::Sender;
use std::fs;
use talkbank_cache::{CacheOutcome, RoundtripOutcome};
use talkbank_model::validation::{
    AlignmentValidation, FailureOutcome, ReportCoverage, ValidChatFile,
};
use talkbank_model::{
    BuiltParseRefusal, ChatParser, DocumentParser, ErrorSink, LenientChatFile,
    ParseDiagnosticRefusal, ParseError, ParseOutcome, SourceChatFile, SourceParseAttempt,
    SourceParseRefusal,
};
use talkbank_parser::{ParserSeed, TreeSitterParser};
use talkbank_parser_re2c::Re2cParser;

/// Dispatch enum wrapping both parser backends.
///
/// Avoids trait objects (which would require `ErrorSink` monomorphization)
/// while keeping the worker code parser-agnostic.
pub(super) enum ParserDispatch {
    /// Tree-sitter parser (default, supports incremental reparsing).
    TreeSitter(TreeSitterParser),
    /// Re2c DFA parser (faster batch validation).
    Re2c(Re2cParser),
    /// Inject a producer failure without inventing a malformed-CHAT fixture.
    #[cfg(test)]
    InternalFailure,
    /// Inject rejection, including producers that report no error.
    #[cfg(test)]
    Rejected(Vec<talkbank_model::ParseError>),
    /// Consume one real parse, then inject a fault at the roundtrip boundary.
    #[cfg(test)]
    FailAfterInitial(std::cell::Cell<Option<TreeSitterParser>>),
}

/// What a run's workers make their parsers from: made once, before the pool
/// starts, and shared by every worker.
pub(super) enum ParserSource {
    /// One admission of the Tree-sitter grammar, or why it was refused. Each
    /// worker takes its own parser of that admission; a refusal is reported
    /// by every worker that asks, as a worker that could not start.
    TreeSitter(Result<ParserSeed, String>),
    /// The re2c parser holds no shared state.
    Re2c,
}

impl ParserSource {
    /// The source of parsers of the given kind.
    pub(super) fn new(kind: ParserKind) -> Self {
        match kind {
            ParserKind::TreeSitter => {
                Self::TreeSitter(ParserSeed::new().map_err(|error| error.to_string()))
            }
            ParserKind::Re2c => Self::Re2c,
        }
    }

    /// One worker's own parser.
    fn parser(&self) -> Result<ParserDispatch, WorkerSetupFailure> {
        let refused = |reason: String| WorkerSetupFailure {
            parser: ParserKind::TreeSitter,
            reason,
        };
        match self {
            Self::TreeSitter(Ok(seed)) => seed
                .parser()
                .map(ParserDispatch::TreeSitter)
                .map_err(|error| refused(error.to_string())),
            Self::TreeSitter(Err(reason)) => Err(refused(reason.clone())),
            Self::Re2c => Ok(ParserDispatch::Re2c(Re2cParser::new())),
        }
    }
}

impl DocumentParser for ParserDispatch {
    /// Both backends preserve explicit rejection; no replacement model is made.
    fn parse_document(
        &self,
        input: &str,
        errors: &impl ErrorSink,
    ) -> ParseOutcome<LenientChatFile> {
        match self {
            #[cfg(test)]
            Self::Rejected(diagnostics) => {
                errors.report_all(diagnostics.clone());
                ParseOutcome::Rejected
            }
            #[cfg(test)]
            Self::FailAfterInitial(first) => match first.take() {
                Some(parser) => ChatParser::parse_chat_file(&parser, input, 0, errors),
                None => Self::InternalFailure.parse_document(input, errors),
            },
            #[cfg(test)]
            Self::InternalFailure => {
                errors.report(talkbank_model::ParseError::at_span(
                    talkbank_model::ErrorCode::InternalError,
                    talkbank_model::Span::new(0, 1),
                    "injected producer fault",
                ));
                ParseOutcome::Rejected
            }
            Self::TreeSitter(p) => ChatParser::parse_chat_file(p, input, 0, errors),
            Self::Re2c(p) => p.parse_chat_file(input, 0, errors),
        }
    }
}

/// What a worker borrows from the run for its whole life. The pool's
/// threads are scoped, so these are plain references: no `Arc` clones and no
/// per-worker copy of the configuration.
pub(super) struct WorkerContext<'a> {
    /// Where per-file events go.
    pub(super) event_tx: &'a Sender<ValidationEvent>,
    /// The run's stop latch.
    pub(super) cancel: &'a CancelSignal,
    /// The run's error count against its limit.
    pub(super) budget: &'a ErrorBudget,
    /// The run's cache, and what the run may do with it.
    pub(super) cache: &'a RunCache,
    /// The run's settings.
    pub(super) config: &'a ValidationConfig,
}

/// A worker that could not start: it took no file from the queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct WorkerSetupFailure {
    /// The parser it tried to create.
    pub(super) parser: ParserKind,
    /// Why it could not.
    pub(super) reason: String,
}

/// Main loop executed by each validation worker thread. Returns the worker's
/// own tally, which the runner sums after the join, or why the worker could
/// not start, which the runner reports if files go missing.
pub(super) fn worker_loop(
    work: impl Iterator<Item = StoredTranscript>,
    context: &WorkerContext<'_>,
    parsers: &ParserSource,
) -> Result<ValidationTally, WorkerSetupFailure> {
    let parser = parsers.parser().inspect_err(|failure| {
        tracing::error!(
            parser = ?failure.parser,
            reason = %failure.reason,
            "A validation worker could not create its parser"
        );
    })?;
    Ok(worker_loop_with_parser(work, context, parser))
}

/// The worker owns one initialized parser for its entire queue. The separate
/// boundary also lets tests inject a tool fault into the real cache/event path.
pub(super) fn worker_loop_with_parser(
    mut work: impl Iterator<Item = StoredTranscript>,
    context: &WorkerContext<'_>,
    parser: ParserDispatch,
) -> ValidationTally {
    let mut tally = ValidationTally::default();
    loop {
        // Check for cancellation. Reads a LATCH, not the raw channel: polling
        // the channel here consumed the single cancel token, so only one of the
        // N workers ever saw it and the rest ran the queue to the end. See
        // `CancelSignal`.
        if context.cancel.reason().is_some() {
            break;
        }
        // The queue closed and drained: no more files.
        let Some(stored) = work.next() else {
            break;
        };
        let complete = process_file(stored, context, &parser, &mut tally);
        tally.record(&complete.status, complete.cache);
        // Spent from the status itself, before the next file is taken, so a
        // limit reached here stops this worker at once and the others at
        // their next file.
        context
            .budget
            .spend(complete.status.errors_found(), context.cancel);
        // A closed result stream ends the worker: the completed file is
        // accounted for, but no later file may begin after delivery fails.
        if context
            .event_tx
            .send(ValidationEvent::FileComplete(complete))
            .is_err()
        {
            break;
        }
    }
    tally
}

/// The exact UTF-8 text read from a resolved file, before parsing and cache
/// admission. Those phases take this owner rather than independent bytes
/// and a path.
struct ReadTranscript<'a> {
    stored: &'a StoredTranscript,
    /// The text, named by its path here, where it is read: every snippet
    /// shown from it carries this name.
    source: talkbank_model::NamedSource,
}

impl<'a> ReadTranscript<'a> {
    fn read(stored: &'a StoredTranscript) -> std::io::Result<Self> {
        let text = fs::read_to_string(stored.path())?;
        let name = talkbank_model::SourceName::of_path(stored.path());
        Ok(Self {
            stored,
            source: talkbank_model::NamedSource::new(name, text),
        })
    }

    fn text(&self) -> &str {
        self.source.text()
    }
}

/// One stored transcript from the queue to its result: its status, how it
/// used the cache, and the diagnostics it showed. The caller counts it and
/// sends it as the file's one event.
fn process_file(
    stored: StoredTranscript,
    context: &WorkerContext<'_>,
    parser: &ParserDispatch,
    tally: &mut ValidationTally,
) -> FileCompleteEvent {
    let config = context.config;
    let complete = |status, cache| FileCompleteEvent {
        path: stored.path().to_path_buf(),
        status,
        cache,
    };

    // Read once. The cache is keyed by the hash of these bytes, so a verdict
    // is looked up and stored for exactly the content that is validated.
    let source = match ReadTranscript::read(&stored) {
        Ok(source) => source,
        Err(e) => {
            let message = e.to_string();
            return complete(FileStatus::ReadError { message }, CacheUse::NotConsulted);
        }
    };
    let binding = CacheBinding::for_source(context.cache, &source, config.alignment);
    let roundtrip_lookup = match binding
        .as_ref()
        .map(|binding| binding.serve(config.roundtrip, tally))
    {
        Some(Served::Hit(status)) => return complete(status, CacheUse::Hit),
        Some(Served::Validate(lookup)) => lookup,
        None => RoundtripLookup::Uncached,
    };

    tracing::debug!(file = ?stored.path(), "Validating stored transcript");
    let cache_use = roundtrip_lookup.fresh_use();
    let checked = match check_file(&source, config, parser) {
        Ok(checked) => checked,
        Err(failure) => {
            // The attempt's own diagnostics stay on the failure, shown
            // against the file's text; no cache admission, presentation
            // suppression, or roundtrip.
            return complete(
                FileStatus::InternalFailure {
                    failure,
                    attempt: FailedAttempt::Validation {
                        source: source.source,
                    },
                },
                cache_use,
            );
        }
    };

    // THE CACHED FACT, derived from the COMPLETE diagnostic set and the
    // verdict, and therefore true under every presentation policy: did this
    // file pass with no diagnostic at all? Only such a file is cached Valid
    // (for its coverage). Warnings must be shown on every run until the user
    // fixes them, so a warnings-only file is not cached Valid, and neither is
    // a file whose only diagnostics are currently suppressed: the row is a
    // fact, never a rendering for one `--suppress` list.
    let publication = binding
        .as_ref()
        .and_then(CacheBinding::writer)
        .map(|writer| writer.validated(checked.cache_outcome()));
    let content = source.source;

    // The verdict is made; presentation is applied HERE, to what is shown,
    // at the boundary where the run hands results to a consumer. It changes
    // what a reader sees, never the status.
    let suppressed = &config.suppressed;
    let (status, cache_use) = match checked {
        Checked::Rejected(completed) => {
            // Rejection is structural, not a suppressible presentation
            // finding. No model validation, roundtrip or cache admission was
            // completed.
            return complete(
                FileStatus::Invalid {
                    diagnostics: super::types::InvalidDiagnostics::parser_rejected(
                        completed, content,
                    ),
                },
                cache_use,
            );
        }
        Checked::Invalid(invalid) => (
            FileStatus::Invalid {
                diagnostics: super::types::InvalidDiagnostics::presented(
                    invalid, suppressed, content,
                ),
            },
            cache_use,
        ),
        Checked::Unverified(diagnostics) => (
            FileStatus::Unverified {
                warnings: FileDiagnostics::presented(diagnostics, suppressed, content),
            },
            cache_use,
        ),
        Checked::Valid { file, diagnostics } => {
            let warnings = FileDiagnostics::presented(diagnostics, suppressed, content);
            match config.roundtrip {
                // The file's cache use is that of the verdict that decided its
                // status: a cached roundtrip verdict on a freshly validated
                // file is a hit.
                RoundtripCheck::Run => {
                    run_roundtrip(&file, parser, roundtrip_lookup, cache_use, warnings, tally)
                }
                RoundtripCheck::Skip => (
                    FileStatus::Valid {
                        roundtrip: RoundtripVerdict::NotRequested,
                        warnings,
                    },
                    cache_use,
                ),
            }
        }
    };

    // A producer fault during the optional reparse publishes no cache
    // entry, and its status carries none of the input's findings:
    // consumers would read the findings as an invalid file, contradicting
    // the failure.
    match &status {
        FileStatus::InternalFailure { .. } => {}
        FileStatus::Valid { .. }
        | FileStatus::Unverified { .. }
        | FileStatus::Invalid { .. }
        | FileStatus::RoundtripFailed { .. }
        | FileStatus::ReadError { .. } => {
            if let Some(publication) = publication {
                publication.publish(tally);
            }
        }
    }

    complete(status, cache_use)
}

/// Run the roundtrip check on a valid file, or use its cached verdict.
fn run_roundtrip(
    chat_file: &ValidChatFile,
    parser: &ParserDispatch,
    lookup: RoundtripLookup<'_>,
    fresh: CacheUse,
    warnings: Option<FileDiagnostics>,
    tally: &mut ValidationTally,
) -> (FileStatus, CacheUse) {
    let pending = match lookup.resolve(tally) {
        RoundtripResolution::Cached(roundtrip) => {
            return (cached_roundtrip_status(roundtrip, warnings), CacheUse::Hit);
        }
        RoundtripResolution::Run(pending) => pending,
    };

    let result = match roundtrip::run_roundtrip(chat_file, parser) {
        Ok(result) => result,
        // These spans belong to serialized roundtrip text, not the original
        // source. Retain the fault in the status without attributing it to
        // the user's source as diagnostics.
        Err(failure) => {
            let attempt = FailedAttempt::RoundtripReparse;
            return (FileStatus::InternalFailure { failure, attempt }, fresh);
        }
    };

    // Cache the roundtrip result
    let roundtrip_outcome = match &result {
        RoundtripResult::Passed => RoundtripOutcome::Passed,
        RoundtripResult::Failed(_) => RoundtripOutcome::Failed,
    };
    pending.record(roundtrip_outcome, tally);

    let status = match result {
        RoundtripResult::Passed => FileStatus::Valid {
            roundtrip: RoundtripVerdict::Passed,
            warnings,
        },
        RoundtripResult::Failed(failure) => FileStatus::RoundtripFailed {
            reason: failure.reason(),
            diff: failure.diff().map(str::to_string),
            warnings,
        },
    };
    (status, fresh)
}

/// What checking one file established, before any presentation: the verdict
/// and the COMPLETE diagnostic set behind it, every diagnostic the selected
/// rules produced at the severity the validator assigned, parse findings
/// first. The caller derives the cached fact and the status from this, then
/// applies the presentation policy on the way to a reader.
enum Checked {
    /// Parse admitted, aligned and validated: the one route to `Valid`.
    Valid {
        /// The proof; the roundtrip check writes it.
        file: ValidChatFile,
        /// Parse warnings, then validation warnings.
        diagnostics: Vec<ParseError>,
    },
    /// The complete set holds an Error-severity finding.
    Invalid(InvalidSet),
    /// A partial check (alignment skipped) found no error: no verdict.
    Unverified(Vec<ParseError>),
    /// The parser built no model.
    Rejected(talkbank_model::CompletedDiagnostics),
}

impl Checked {
    /// The cached fact: only a file that passed with no diagnostic at all is
    /// cached Valid for its coverage.
    fn cache_outcome(&self) -> CacheOutcome {
        match self {
            Self::Valid { diagnostics, .. } | Self::Unverified(diagnostics)
                if diagnostics.is_empty() =>
            {
                CacheOutcome::Valid
            }
            Self::Valid { .. } | Self::Unverified(_) | Self::Invalid(_) | Self::Rejected(_) => {
                CacheOutcome::Invalid
            }
        }
    }
}

/// Check one file once, under the run's rules and coverage, and return what
/// it established (see [`Checked`]).
///
/// A complete check takes the proof route: parse, admit, align, validate;
/// the verdict is `Ok(ValidChatFile)` or the failure's one classification
/// (`ValidationFailure::into_outcome`). A file whose parse is refused for its
/// errors is invalid; it is still reported in full (validation of the
/// recovered model, as a report), so its every diagnostic is shown. A
/// partial check (alignment skipped) is only ever a report.
///
/// It emits no events and takes no presentation sink, so there is no seam
/// through which a display preference could reach the verdict or the cache:
/// that seam is exactly what let a `--suppress` list decide a cache row's
/// value in v0.6.0, and a file's status in 0.35.
fn check_file(
    source: &ReadTranscript<'_>,
    config: &ValidationConfig,
    parser: &ParserDispatch,
) -> Result<Checked, talkbank_model::InternalFailure> {
    let attempt = SourceParseAttempt::parse(parser, source.text());
    // Disk validation requires a stored identity. Argument spellings and
    // anonymous contexts cannot enter this function; resolution failures were
    // reported as read errors before cache admission.
    let name = source.stored.name();
    match config.alignment {
        AlignmentValidation::Structure => {
            let (outcome, parsed) = attempt.into_report();
            let mut file = match outcome {
                ParseOutcome::Parsed(file) => file,
                ParseOutcome::Rejected => {
                    return Ok(Checked::Rejected(
                        talkbank_model::CompletedDiagnostics::admit(parsed)?,
                    ));
                }
            };
            let diagnostics = report_complete(
                &mut file,
                parsed,
                config.rules,
                AlignmentValidation::Structure,
                name,
            )?;
            Ok(match errors_in(&diagnostics) {
                Some(errors) => Checked::Invalid(InvalidSet {
                    diagnostics,
                    errors,
                }),
                None => Checked::Unverified(diagnostics),
            })
        }
        AlignmentValidation::IncludeTierAlignment => {
            match attempt.admit() {
                Ok(admitted) => {
                    let validated = admitted.align().observe_validation(
                        config.rules,
                        &talkbank_model::NullErrorSink,
                        name,
                    );
                    match validated.into_validation_result() {
                        Ok(accepted) => {
                            let (file, mut diagnostics) = accepted.into_validation_with_warnings();
                            diagnostics.extend_from_slice(file.diagnostics());
                            Ok(Checked::Valid { file, diagnostics })
                        }
                        Err(rejected) => {
                            let (failure, mut diagnostics) = rejected.into_validation_failure();
                            match failure.into_outcome() {
                                FailureOutcome::Invalid { failure, errors } => {
                                    diagnostics.extend(failure.into_diagnostics());
                                    Ok(Checked::Invalid(InvalidSet {
                                        diagnostics,
                                        errors,
                                    }))
                                }
                                FailureOutcome::Undetermined(failure) => Err(failure),
                            }
                        }
                    }
                }
                Err(SourceParseRefusal::Unbuildable(findings)) => Ok(Checked::Rejected(findings)),
                Err(SourceParseRefusal::Internal(failure))
                | Err(SourceParseRefusal::Built(BuiltParseRefusal::Findings {
                    findings: ParseDiagnosticRefusal::Internal(failure),
                    ..
                })) => Err(failure),
                Err(SourceParseRefusal::Built(BuiltParseRefusal::Findings {
                    mut document,
                    findings: ParseDiagnosticRefusal::Errors(errors),
                })) => {
                    // Invalid by its parse errors; the recovered model is
                    // reported in full so every finding is shown.
                    let parse_errors = errors.error_count();
                    let parsed_len = errors.diagnostics().len();
                    let diagnostics = report_complete(
                        &mut document,
                        errors.into_diagnostics(),
                        config.rules,
                        AlignmentValidation::IncludeTierAlignment,
                        name,
                    )?;
                    // The parse's errors, counted at admission, plus the
                    // report's own.
                    let reported = diagnostics.get(parsed_len..).map_or(0, |reported| {
                        errors_in(reported).map_or(0, std::num::NonZeroUsize::get)
                    });
                    Ok(Checked::Invalid(InvalidSet {
                        diagnostics,
                        errors: parse_errors.saturating_add(reported),
                    }))
                }
                // The parser kept a line it could not read without an error:
                // its defect, so validity is not determined.
                Err(SourceParseRefusal::Built(BuiltParseRefusal::Unreported(refused))) => {
                    Err(refused.into_internal_failure())
                }
            }
        }
    }
}

/// A report of a model with no verdict to give: its parse findings, then
/// every finding of the report under `rules` at `alignment`, admitted
/// together (a tool failure in either is the attempt's failure).
fn report_complete(
    file: &mut SourceChatFile,
    mut parsed: Vec<ParseError>,
    rules: talkbank_model::RuleSelection,
    alignment: AlignmentValidation,
    name: talkbank_model::model::TranscriptName<'_>,
) -> Result<Vec<ParseError>, talkbank_model::InternalFailure> {
    let collector = talkbank_model::ErrorCollector::new();
    file.report(ReportCoverage::new(rules, alignment), &collector, name);
    parsed.extend(collector.into_vec());
    Ok(talkbank_model::CompletedDiagnostics::admit(parsed)?.into_diagnostics())
}

/// How many Error-severity findings a set holds, if any.
fn errors_in(diagnostics: &[ParseError]) -> Option<std::num::NonZeroUsize> {
    std::num::NonZeroUsize::new(
        diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.is_error())
            .count(),
    )
}

/// An invalid file's complete diagnostic set with its Error count, made only
/// where the verdict found those errors, so the count is never recounted
/// into a contradiction.
pub(super) struct InvalidSet {
    diagnostics: Vec<ParseError>,
    errors: std::num::NonZeroUsize,
}

impl InvalidSet {
    /// The set and its error count.
    pub(super) fn into_parts(self) -> (Vec<ParseError>, std::num::NonZeroUsize) {
        (self.diagnostics, self.errors)
    }
}
