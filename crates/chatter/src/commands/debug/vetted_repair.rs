//! The one command driver for every repair made from per-utterance evidence
//! (`drop-redundant-precodes --vetting`, `tag-languages --decisions`,
//! `tag-word-languages --decisions`).
//!
//! The walk over a file is the transform's
//! ([`talkbank_transform::vetted_repair::run_vetted_repair`]); this is the
//! walk over the files: read the evidence once, open each transcript for an
//! in-place edit, bind it to the evidence judged on its exact bytes, run the
//! repair, publish, check that what was published agrees with what the
//! repair did, and report every change, every utterance left, every item not
//! applied and every refused file. A command supplies only what its report
//! says ([`ReportedRepair`]).
//!
//! ```mermaid
//! flowchart TD
//!     E["evidence file"] -->|"Vettings::read: keyed, conflicts refused"| V["Vettings"]
//!     F["transcript"] -->|"InPlace::open"| O["in-place edit"]
//!     O -->|"bind(V): digest of the bytes"| B["Vetted draft"]
//!     O -.->|"cannot open"| R["REFUSED, unchanged"]
//!     B -.->|"not covered"| R
//!     B -->|"run_vetted_repair"| C{"commit"}
//!     B -.->|"no usable @Languages"| R
//!     C -->|"changes and bytes agree"| D["reported by line"]
//!     C -.->|"cannot publish"| R
//! ```

use std::fmt;
use std::path::{Path, PathBuf};

use talkbank_model::model::LanguageDeclarationError;
use talkbank_transform::language_vetting::{MainTierLine, NotVetted, Vettings};
use talkbank_transform::vetted_repair::{
    RepairOutcome, VettedRepair, VettedRepairRefusal, run_vetted_repair,
};

use super::*;

/// What one command's report says about its repair.
pub(super) trait ReportedRepair: VettedRepair {
    /// Why a file the evidence does not cover is refused, and what to do.
    const NOT_COVERED: &'static str;
    /// What an evidence item no utterance in scope took means.
    const UNMATCHED: &'static str;

    /// The first line of the report.
    fn summary(commit: Commit, tally: &Tally<'_, Self::Changed, Self::Left>) -> String;

    /// One change, after its `path:line: `.
    fn changed_text(changed: &Self::Changed) -> String;

    /// One utterance left, after its `path:line: `.
    fn left_text(left: &Self::Left) -> String;
}

/// Why one file was left unchanged and reported as refused.
enum Refused {
    /// It could not be opened for in-place editing; [`InPlace::open`] has
    /// already said why on stderr.
    NotEditable,
    /// The evidence has no record for these exact bytes; the message is the
    /// command's.
    NotCovered(&'static str),
    /// It has no single usable `@Languages` declaration.
    Declaration(LanguageDeclarationError),
    /// The edited file could not be published; already reported on stderr.
    Publication,
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotEditable => f.write_str("cannot be rewritten in place (see the error above)"),
            Self::NotCovered(message) => f.write_str(message),
            Self::Declaration(error) => error.fmt(f),
            Self::Publication => f.write_str("cannot be published (see the error above)"),
        }
    }
}

/// One file the command looked at and did not refuse.
pub(super) struct Done<Changed, Left> {
    path: PathBuf,
    outcome: RepairOutcome<Changed, Left>,
}

/// The files looked at, for a command's summary line.
pub(super) struct Tally<'a, Changed, Left> {
    done: &'a [Done<Changed, Left>],
}

impl<Changed, Left> Tally<'_, Changed, Left> {
    /// Files looked at and not refused.
    pub(super) const fn looked_at(&self) -> usize {
        self.done.len()
    }

    /// Files with at least one change.
    pub(super) fn edited(&self) -> usize {
        self.done
            .iter()
            .filter(|file| !file.outcome.changed.is_empty())
            .count()
    }

    /// Every change, in file then line order.
    pub(super) fn changed(&self) -> impl Iterator<Item = &Changed> {
        self.done
            .iter()
            .flat_map(|file| &file.outcome.changed)
            .map(|spot| &spot.what)
    }

    /// Utterances left, over every file.
    pub(super) fn left(&self) -> usize {
        self.done.iter().map(|file| file.outcome.left.len()).sum()
    }
}

/// Apply `repair` to every named transcript from the evidence at
/// `evidence`.
///
/// Preview by default; [`Commit::Write`] publishes. A file whose bytes the
/// evidence does not cover, that has no usable declaration, or that cannot
/// be opened for in-place editing is refused by name, left unchanged, and
/// makes the command exit with an input failure after every other file is
/// processed. Utterances the repair leaves are listed by line with the
/// reason and are not a failure.
pub(super) fn run<R: ReportedRepair>(
    repair: &R,
    paths: &[PathBuf],
    evidence: &Path,
    commit: Commit,
) -> crate::exit_codes::CommandResult {
    let text = std::fs::read_to_string(evidence)
        .map_err(|error| die(&format!("cannot read {}: {error}", evidence.display())))?;
    let vettings = Vettings::<R::Item>::read(&text)
        .map_err(|error| die(&format!("{}: {error}", evidence.display())))?;
    let (files, parser) = super::transcripts_and_parser(paths)?;

    let mut done: Vec<Done<R::Changed, R::Left>> = Vec::new();
    let mut refused: Vec<(PathBuf, Refused)> = Vec::new();

    for path in files {
        let Some(open) = InPlace::open(&parser, path.clone()) else {
            refused.push((path, Refused::NotEditable));
            continue;
        };
        let edit = match open.file.bind(&vettings) {
            Ok(edit) => edit,
            Err(NotVetted) => {
                refused.push((path, Refused::NotCovered(R::NOT_COVERED)));
                continue;
            }
        };
        let (file, outcome) = match run_vetted_repair(repair, edit) {
            Ok(repaired) => repaired.into_parts(),
            Err(VettedRepairRefusal::Unlocated(unlocated)) => {
                eprintln!("ERROR: internal: {}: {unlocated}", path.display());
                return Err(crate::exit_codes::ReportedFailure::Internal.into());
            }
            Err(VettedRepairRefusal::Declaration(error)) => {
                refused.push((path, Refused::Declaration(error)));
                continue;
            }
        };
        match (outcome.changed.is_empty(), InPlace { file }.commit(commit)?) {
            (_, Err(error)) => {
                eprintln!("ERROR: cannot publish {}: {error}", path.display());
                refused.push((path, Refused::Publication));
                continue;
            }
            (true, Ok(Committed::Unchanged))
            | (false, Ok(Committed::Wrote | Committed::WouldWrite)) => {}
            // A change always changes its line, and no change changes
            // nothing: any other pairing is a defect, not a file to skip.
            (true, Ok(Committed::Wrote | Committed::WouldWrite))
            | (false, Ok(Committed::Unchanged)) => {
                eprintln!(
                    "ERROR: internal: {} change(s) to {} changed the bytes inconsistently",
                    outcome.changed.len(),
                    path.display()
                );
                return Err(crate::exit_codes::ReportedFailure::Internal.into());
            }
        }
        done.push(Done { path, outcome });
    }

    report::<R>(commit, &done, &refused)?;
    match refused.is_empty() {
        true => Ok(()),
        false => Err(crate::exit_codes::ReportedFailure::Input.into()),
    }
}

/// Print the summary, every change and every utterance left in line order,
/// every item not applied, then the refused files: the preview is the audit
/// trail of the edit.
fn report<R: ReportedRepair>(
    commit: Commit,
    done: &[Done<R::Changed, R::Left>],
    refused: &[(PathBuf, Refused)],
) -> crate::exit_codes::CommandResult {
    outln!("{}", R::summary(commit, &Tally { done }));
    for file in done {
        let mut lines: Vec<(MainTierLine, String)> = file
            .outcome
            .changed
            .iter()
            .map(|spot| (spot.line, R::changed_text(&spot.what)))
            .chain(
                file.outcome
                    .left
                    .iter()
                    .map(|spot| (spot.line, R::left_text(&spot.what))),
            )
            .collect();
        lines.sort_by_key(|(line, _)| *line);
        for (line, text) in lines {
            outln!("  {}:{line}: {text}", file.path.display());
        }
    }
    // An item that met no utterance in scope was not applied: reported.
    for file in done {
        for line in &file.outcome.unmatched {
            outln!("  {}:{line}: {}", file.path.display(), R::UNMATCHED);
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
