//! `chatter experimental transform drop-redundant-precodes`: remove the
//! redundant `[- code]` precodes (E780) a language detector has vetted.
//!
//! The detector is not in this binary (see
//! [`talkbank_transform::redundant_precode`]); its verdicts arrive as the
//! `--vetting` file `chatter-languages --format precodes` writes, matched to
//! each transcript by the digest of its bytes.

use std::fmt;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use talkbank_transform::language_vetting::Vettings;
use talkbank_transform::redundant_precode::{
    DropOutcome, DropRefusal, KeptPrecode, KeptReason, RemovedPrecode, VettedPrecode,
    drop_vetted_precodes,
};

use super::*;

/// Why one file was left unchanged and reported as refused.
enum Refused {
    /// It could not be opened for in-place editing; [`InPlace::open`] has
    /// already said why on stderr.
    NotEditable,
    /// The vetting has no record for these exact bytes: never vetted, or
    /// changed since.
    NotVetted,
    /// Its declaration does not admit the edit.
    Drop(DropRefusal),
    /// The edited file could not be published; already reported on stderr.
    Publication,
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotEditable => f.write_str("cannot be rewritten in place (see the error above)"),
            Self::NotVetted => f.write_str(
                "not in the vetting as it is now (never vetted, or changed since); \
                 run chatter-languages --format precodes on it again",
            ),
            Self::Drop(refusal) => refusal.fmt(f),
            Self::Publication => f.write_str("cannot be published (see the error above)"),
        }
    }
}

/// One file the command looked at and did not refuse.
struct Done {
    path: PathBuf,
    outcome: DropOutcome,
}

/// Remove the vetted redundant precodes of every named transcript.
///
/// Implements `chatter experimental transform drop-redundant-precodes
/// --vetting FILE`. Preview by default; [`Commit::Write`] publishes. A file
/// whose bytes the vetting does not cover, that has no usable declaration, or
/// that cannot be opened for in-place editing is refused by name, left
/// unchanged, and makes the command exit with an input failure after every
/// other file is processed. Redundant precodes the vetting does not confirm
/// are kept, listed by line, and are not a failure.
pub fn run_drop_redundant_precodes(
    paths: &[PathBuf],
    vetting: &Path,
    commit: Commit,
) -> crate::exit_codes::CommandResult {
    let text = std::fs::read_to_string(vetting)
        .map_err(|error| die(&format!("cannot read {}: {error}", vetting.display())))?;
    let vettings = Vettings::<VettedPrecode>::read(&text)
        .map_err(|error| die(&format!("{}: {error}", vetting.display())))?;
    let (files, parser) = super::transcripts_and_parser(paths)?;

    let mut done: Vec<Done> = Vec::new();
    let mut refused: Vec<(PathBuf, Refused)> = Vec::new();

    for path in files {
        let Some(mut open) = InPlace::open(&parser, path.clone()) else {
            refused.push((path, Refused::NotEditable));
            continue;
        };
        let (source, model) = open.source_and_model_mut();
        let Some(vetted) = vettings.of(source) else {
            refused.push((path, Refused::NotVetted));
            continue;
        };
        let outcome = match drop_vetted_precodes(model, source, vetted) {
            Ok(outcome) => outcome,
            Err(refusal @ DropRefusal::WriterDisagreed(_)) => {
                eprintln!("ERROR: {}: {refusal}", path.display());
                return Err(crate::exit_codes::ReportedFailure::Internal.into());
            }
            Err(refusal) => {
                refused.push((path, Refused::Drop(refusal)));
                continue;
            }
        };
        match (outcome.removed.is_empty(), open.commit(commit)?) {
            (_, Err(error)) => {
                eprintln!("ERROR: cannot publish {}: {error}", path.display());
                refused.push((path, Refused::Publication));
                continue;
            }
            (true, Ok(Committed::Unchanged))
            | (false, Ok(Committed::Wrote | Committed::WouldWrite)) => {}
            // A removal always changes its line, and nothing removed changes
            // nothing: any other pairing is a defect, not a file to skip.
            (true, Ok(Committed::Wrote | Committed::WouldWrite))
            | (false, Ok(Committed::Unchanged)) => {
                eprintln!(
                    "ERROR: internal: removing {} precode(s) from {} changed the bytes inconsistently",
                    outcome.removed.len(),
                    path.display()
                );
                return Err(crate::exit_codes::ReportedFailure::Internal.into());
            }
        }
        done.push(Done { path, outcome });
    }

    report(commit, &done, &refused)?;
    match refused.is_empty() {
        true => Ok(()),
        false => Err(crate::exit_codes::ReportedFailure::Input.into()),
    }
}

/// One reported redundant precode.
enum Spot<'a> {
    Removed(&'a RemovedPrecode),
    Kept(&'a KeptPrecode),
}

impl Spot<'_> {
    const fn line(&self) -> NonZeroUsize {
        match self {
            Self::Removed(removed) => removed.line,
            Self::Kept(kept) => kept.line,
        }
    }
}

/// What a kept precode's reason says to a person.
const fn kept_text(reason: KeptReason) -> &'static str {
    match reason {
        KeptReason::Contradicted => "the detector read the utterance as another language",
        KeptReason::Unjudged => {
            "the detector could not confirm the language (too short or not confident)"
        }
        KeptReason::NotVetted => "the vetting has no record for this precode",
    }
}

/// Print every removal and every kept precode, one per line, then the
/// refused files: the preview is the audit trail of the edit.
fn report(
    commit: Commit,
    done: &[Done],
    refused: &[(PathBuf, Refused)],
) -> crate::exit_codes::CommandResult {
    let action = match commit {
        Commit::Write => "Removed",
        Commit::DryRun => "Would remove",
    };
    let removed: usize = done.iter().map(|file| file.outcome.removed.len()).sum();
    let kept: usize = done.iter().map(|file| file.outcome.kept.len()).sum();
    let edited = done
        .iter()
        .filter(|file| !file.outcome.removed.is_empty())
        .count();
    outln!(
        "{action} {removed} redundant precode(s) in {edited} file(s); kept {kept} the detector \
         did not confirm, in {} file(s) looked at.",
        done.len()
    );
    for file in done {
        // Removals and kept precodes in line order, one line each.
        let mut spots: Vec<Spot<'_>> = file
            .outcome
            .removed
            .iter()
            .map(Spot::Removed)
            .chain(file.outcome.kept.iter().map(Spot::Kept))
            .collect();
        spots.sort_by_key(Spot::line);
        for spot in spots {
            match spot {
                Spot::Removed(removed) => outln!(
                    "  {}:{}: removed [- {}]",
                    file.path.display(),
                    removed.line,
                    removed.code
                ),
                Spot::Kept(kept) => outln!(
                    "  {}:{}: kept [- {}]: {}",
                    file.path.display(),
                    kept.line,
                    kept.code,
                    kept_text(kept.reason)
                ),
            }
        }
    }
    // REPORTED, not silently skipped: the operator has to know which files
    // were not looked at.
    if !refused.is_empty() {
        outln!("\nREFUSED {} file(s). They are UNCHANGED:", refused.len());
        for (path, why) in refused {
            outln!("  {}: {why}", path.display());
        }
    }
    Ok(())
}
