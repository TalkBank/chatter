//! Experimental transforms and read-only transcript inspection.

mod drop_redundant_precodes;
mod fix_s;
mod join_retrace;
mod linker;
mod overlap;
mod primary_language;
mod reorder_languages;
mod report;
mod retag_language;
mod sanitize;
mod tag_languages;
mod tag_word_languages;
mod vetted_repair;
mod whole_file;

pub(super) use drop_redundant_precodes::run_drop_redundant_precodes;
pub(super) use fix_s::run_fix_s;
pub(super) use join_retrace::run_join_retrace;
pub(super) use linker::run_linker_audit;
pub(super) use overlap::run_overlap_audit;
pub(super) use primary_language::run_primary_language;
pub(super) use reorder_languages::run_reorder_languages;
pub use report::AuditError;
pub(super) use retag_language::run_retag_language;
pub(super) use sanitize::run_sanitize;
pub(super) use tag_languages::run_tag_languages;
pub(super) use tag_word_languages::run_tag_word_languages;

use super::publication::{PublicationError, RepairOrigin, SourceSnapshot};
use std::path::{Path, PathBuf};

pub(super) fn pct(n: usize, total: usize) -> String {
    if total == 0 {
        "0%".to_owned()
    } else {
        format!("{:.1}%", n as f64 / total as f64 * 100.0)
    }
}

/// Print a user-facing error and return its failure classification.
pub(super) fn die(msg: &str) -> crate::exit_codes::CommandStop {
    eprintln!("ERROR: {msg}");
    crate::exit_codes::ReportedFailure::Input.into()
}

/// The parser every debug tool uses; one that cannot be created ends the
/// command.
pub(super) fn parser() -> crate::exit_codes::CommandResult<talkbank_parser::TreeSitterParser> {
    talkbank_parser::TreeSitterParser::new()
        .map_err(|e| die(&format!("parser initialization failed: {e:?}")))
}

/// What every debug tool over transcripts starts from: the transcripts the
/// arguments name, refused before anything is processed if any cannot be
/// read or none is named, and the parser.
pub(super) fn transcripts_and_parser(
    paths: &[std::path::PathBuf],
) -> crate::exit_codes::CommandResult<(Vec<std::path::PathBuf>, talkbank_parser::TreeSitterParser)>
{
    let files = talkbank_transform::paths::inputs::readable_transcripts(paths)
        .map_err(|refusal| die(&refusal.to_string()))?
        .into_paths();
    Ok((files, parser()?))
}

/// A transcript open for editing IN PLACE, whose model provably reproduces it.
///
/// # The operation, not just its precondition
///
/// Three commands edit a transcript in place, and all three were the same six
/// steps written out longhand: read, parse, edit, serialize, compare, write.
/// Naming only the precondition left the tail copied three times, and nothing
/// bound the check to the `fs::write` twenty lines below it. A fourth editor
/// could call the unchecked parse and write, and compile clean, which is how
/// the class reached three commands in the first place.
///
/// So this owns the verb. `fs::write` and `to_chat_string` do not appear in any
/// command in this module any more; [`Self::open`] is the only way to get one
/// of these, and [`Self::commit`] is the only way to write one out.
///
/// # Why the check is BEFORE the edit
///
/// After the edit the model no longer matches its source by design: `language-runs`
/// removes `@s:` markers, `retag-language` changes a language code, and
/// `join-retrace` merges two utterances. A did-anything-vanish test on the
/// RESULT cannot tell an intended change from a dropped region, and a first cut
/// that tried refused every legitimate rewrite all three commands make. The
/// unedited model is the only point where faithfulness is a clean question with
/// a byte-exact answer.
pub(super) struct InPlace {
    file: talkbank_transform::source_edit::SourceBoundEdit<'static, RepairOrigin>,
}

/// Whether [`InPlace::commit`] should actually touch the file.
///
/// An enum rather than a `bool` parameter because the callers
/// read as `commit(Commit::DryRun)` and `commit(Commit::Write)`, where
/// `commit(true)` says nothing at the call site. It also puts the dry run
/// through the SAME change detection as the real write, rather than leaving
/// preview mode to re-derive "would this change anything" and drift.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Commit {
    /// Write the file.
    Write,
    /// Report what a write would do, and touch nothing.
    DryRun,
}

/// What [`InPlace::commit`] did, so a caller counts what HAPPENED rather than
/// what it asked for.
pub(super) enum Committed {
    /// The file on disk was replaced.
    Wrote,
    /// The edit would have replaced it; [`Commit::DryRun`] stopped it.
    WouldWrite,
    /// The edit produced the bytes already there, so nothing was written and
    /// nothing would have been.
    Unchanged,
}

impl InPlace {
    /// Read and parse `path` for editing, or report why it cannot be edited.
    ///
    /// Returns `None` after reporting, so a caller `continue`s to the next file
    /// exactly as it does for an unparsable one, leaving this one untouched.
    /// One bad file must not kill a multi-file run.
    pub(super) fn open(parser: &talkbank_parser::TreeSitterParser, path: PathBuf) -> Option<Self> {
        let source = match SourceSnapshot::read(&path) {
            Ok(source) => source,
            Err(e) => {
                eprintln!("ERROR: cannot read {}: {e}", path.display());
                return None;
            }
        };
        let file = parse_error_free_or_report(parser, &path, source.text())?;
        let Ok(file) = source.start_repair(file) else {
            eprintln!(
                "ERROR: refusing to rewrite {}: parsing it does not reproduce it byte for byte,\n\
                 \x20      so an in-place edit would also write whatever the parse dropped.\n\
                 \x20      Run `chatter validate` on it, and `chatter format` if the \
                 difference is formatting.",
                path.display()
            );
            return None;
        };
        Some(Self { file })
    }

    /// The model, for the caller's edit.
    ///
    /// The pending edit owns mutable access. Completion consumes it through
    /// recovery admission and rendering before creating publication authority.
    pub(super) fn model_mut(&mut self) -> &mut talkbank_model::ChatFileEdit {
        self.file.model_mut()
    }

    /// The model bound to the evidence judged on its exact bytes, for a
    /// vetted repair ([`vetted_repair`]).
    pub(super) fn bind<'e, T: talkbank_transform::language_vetting::VettedItem>(
        &'e mut self,
        vettings: &'e talkbank_transform::language_vetting::Vettings<T>,
    ) -> Result<
        talkbank_transform::language_vetting::VettedEdit<'e, T>,
        talkbank_transform::language_vetting::Unbound,
    > {
        self.file.bind(vettings)
    }

    /// Write the source bytes plus the edit over the source file.
    ///
    /// A repair claims no validity: every untouched line is copied from the
    /// source byte for byte, only the edited lines are rendered, and the
    /// diagnostics the edited file still has are reported (to stderr), not
    /// made a reason to refuse the repair. An unchanged file never reaches
    /// staging. Changed files retain their source identity through the
    /// shared staged publication boundary.
    ///
    /// Edit admission and publication have distinct failure policies, and
    /// this owns the first: a completed edit that fails its own admission is
    /// an internal defect, reported here and returned as the command's stop.
    /// The inner result leaves the caller only publication, a per-file
    /// failure it reports and moves past.
    pub(super) fn commit(
        self,
        mode: Commit,
    ) -> crate::exit_codes::CommandResult<Result<Committed, PublicationError>> {
        let finished = self.file.finish().map_err(|error| {
            eprintln!("ERROR: internal transform admission failed: {error}");
            crate::exit_codes::CommandStop::from(crate::exit_codes::ReportedFailure::Internal)
        })?;
        let (source, text, model) = SourceSnapshot::finish_repair(finished);
        report_remaining(source.path(), model);
        if text == source.text() {
            return Ok(Ok(Committed::Unchanged));
        }
        Ok(match mode {
            Commit::DryRun => Ok(Committed::WouldWrite),
            Commit::Write => {
                super::publication::publish_transform(PreparedTransform { source, text })
                    .map(|_published| Committed::Wrote)
            }
        })
    }

    /// The model paired with the `@Languages` order decided on its exact
    /// bytes, for `reorder-languages`.
    pub(super) fn bind_order<'e>(
        &'e mut self,
        decisions: &'e talkbank_transform::language_order::OrderDecisions,
    ) -> Result<
        talkbank_transform::language_order::DecidedEdit<'e>,
        talkbank_transform::language_order::Undecided,
    > {
        self.file.bind_order(decisions)
    }

    /// The path being edited, for a caller's own reporting.
    pub(super) fn path(&self) -> &Path {
        self.file.origin().path()
    }
}

/// Report the errors an edited file still has. A repair fixes one defect and
/// writes even when others remain; the person running it is told which.
fn report_remaining(path: &Path, mut edited: talkbank_model::ChatFile) {
    let errors = talkbank_model::ErrorCollector::new();
    edited.report(
        talkbank_model::validation::ReportCoverage::complete(),
        &errors,
        talkbank_model::model::TranscriptName::for_path(path),
    );
    let remaining: Vec<_> = errors
        .into_vec()
        .into_iter()
        .filter(|error| error.is_error())
        .collect();
    if !remaining.is_empty() {
        eprintln!(
            "WARNING: {} still has {} error(s) after this repair: {}",
            path.display(),
            remaining.len(),
            talkbank_model::ParseErrors::from(remaining)
        );
    }
}

/// Completed edit bytes tied to the source snapshot selected before mutation.
/// Only edit admission and serialization in `InPlace::commit` construct this.
pub(super) struct PreparedTransform {
    source: SourceSnapshot,
    text: String,
}

impl PreparedTransform {
    pub(super) fn into_parts(self) -> (SourceSnapshot, String) {
        (self.source, self.text)
    }
}

/// Parse `source` (already read from `path`) for an in-place edit, and
/// report, rather than abort, on failure.
///
/// A multi-file command must not let one bad file kill the whole run: that
/// was the `fix-s`/`join-retrace` defect (`die()` on the first bad file
/// aborted every remaining path argument). So this returns `None` after
/// reporting, and the caller `continue`s to the next file.
///
/// An in-place edit writes its model over the source, so the model must be
/// error-free: a file whose parse reported an error is refused, with its
/// diagnostics, and left untouched (a recovered model is not the file: an
/// unreadable tier keeps no text). Warnings are reported and the edit goes on.
fn parse_error_free_or_report(
    parser: &talkbank_parser::TreeSitterParser,
    path: &Path,
    source: &str,
) -> Option<talkbank_model::ErrorFreeChatFile> {
    match talkbank_model::ErrorFreeChatFile::admit(parser.parse_chat_file(source)) {
        Ok(file) => {
            if !file.warnings().is_empty() {
                // Reports what was OBSERVED and stops there: what happens next
                // differs by caller, so each caller says its own outcome.
                eprintln!(
                    "WARNING: {} parse diagnostic(s) for {}: {}",
                    file.warnings().len(),
                    path.display(),
                    talkbank_model::ParseErrors::from(file.warnings().to_vec())
                );
            }
            Some(file)
        }
        Err(refusal) => {
            eprintln!(
                "ERROR: refusing to rewrite {}: it has parse errors and must be fixed first: {}",
                path.display(),
                talkbank_model::ParseErrors::from(refusal.diagnostics().to_vec())
            );
            None
        }
    }
}

/// Parse an audit input, which must be error-free: an audit counts what a
/// file contains, and a recovered model does not say that.
///
/// # Errors
/// [`AuditError::ParseErrors`] with the parse diagnostics.
pub(super) fn parse_audit_input(
    parser: &talkbank_parser::TreeSitterParser,
    path: &Path,
    source: &str,
) -> Result<talkbank_model::ErrorFreeChatFile, AuditError> {
    talkbank_model::ErrorFreeChatFile::admit(parser.parse_chat_file(source)).map_err(|refusal| {
        AuditError::ParseErrors {
            path: path.to_owned(),
            diagnostics: talkbank_model::ParseErrors::from(refusal.diagnostics().to_vec()),
        }
    })
}
