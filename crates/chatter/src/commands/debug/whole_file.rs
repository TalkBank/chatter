//! The loop every whole-file repair shares (`primary-language`,
//! `reorder-languages`): open each transcript for in-place editing, let the
//! repair edit its model, commit, and sort the file into changed, needing
//! nothing, or refused by name.
//!
//! A repair supplies only its edit ([`WholeFileRun::of`]'s closure) and its
//! report lines; opening, committing, the refusals every repair shares and
//! the exit code are decided here once, so the commands cannot drift apart.

use std::fmt;
use std::path::PathBuf;

use super::*;

/// What a whole-file repair did to one file's model.
pub(super) enum Repaired<S> {
    /// The model was edited, as the stats say.
    Edited { edit: InPlace<Editing>, stats: S },
    /// The file already says what the repair would make it say.
    Unneeded,
}

/// Why one file was left unchanged and reported as refused.
pub(super) enum Refused<R> {
    /// It could not be opened for in-place editing; [`InPlace::open`] has
    /// already said why on stderr.
    NotEditable,
    /// The repair refused it.
    Repair(R),
    /// The edited file could not be published; already reported on stderr.
    Publication,
}

impl<R: fmt::Display> fmt::Display for Refused<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotEditable => f.write_str("cannot be rewritten in place (see the error above)"),
            Self::Repair(refusal) => refusal.fmt(f),
            Self::Publication => f.write_str("cannot be published (see the error above)"),
        }
    }
}

/// Every file of one run of a whole-file repair, by what happened to it.
pub(super) struct WholeFileRun<S, R> {
    /// Files changed (or, in a dry run, that would be), with the repair's
    /// stats.
    pub(super) changed: Vec<(PathBuf, S)>,
    /// Files that needed nothing.
    pub(super) unneeded: usize,
    /// Files left unchanged, with why.
    pub(super) refused: Vec<(PathBuf, Refused<R>)>,
}

impl<S, R: fmt::Display> WholeFileRun<S, R> {
    /// Run `repair` over every transcript named by `paths`.
    ///
    /// `what` names the edit for the one internal defect this can find: a
    /// repair that says it edited a file whose rendering is its source bytes.
    /// Every such repair rewrites a header line, so that is a defect, never a
    /// file to skip quietly, and it stops the command.
    pub(super) fn of(
        paths: &[PathBuf],
        commit: Commit,
        what: &str,
        mut repair: impl FnMut(InPlace) -> Result<Repaired<S>, R>,
    ) -> crate::exit_codes::CommandResult<Self> {
        let (files, parser) = super::transcripts_and_parser(paths)?;
        let mut run = Self {
            changed: Vec::new(),
            unneeded: 0,
            refused: Vec::new(),
        };
        for path in files {
            let Some(open) = InPlace::open(&parser, path.clone()) else {
                run.refused.push((path, Refused::NotEditable));
                continue;
            };
            let (edit, stats) = match repair(open) {
                Ok(Repaired::Edited { edit, stats }) => (edit, stats),
                Ok(Repaired::Unneeded) => {
                    run.unneeded += 1;
                    continue;
                }
                Err(refusal) => {
                    run.refused.push((path, Refused::Repair(refusal)));
                    continue;
                }
            };
            match edit.commit(commit)? {
                Ok(Committed::Wrote | Committed::WouldWrite) => run.changed.push((path, stats)),
                Ok(Committed::Unchanged) => {
                    eprintln!(
                        "ERROR: internal: {what} in {} changed no bytes",
                        path.display()
                    );
                    return Err(crate::exit_codes::ReportedFailure::Internal.into());
                }
                Err(error) => {
                    eprintln!("ERROR: cannot publish {}: {error}", path.display());
                    run.refused.push((path, Refused::Publication));
                }
            }
        }
        Ok(run)
    }

    /// Print the refused files, after the repair's own report, and end the
    /// command: success, or an input failure when any file was refused.
    pub(super) fn finish(&self) -> crate::exit_codes::CommandResult {
        // REPORTED, not silently skipped: the operator has to know which
        // files still carry the old declaration.
        if !self.refused.is_empty() {
            outln!(
                "\nREFUSED {} file(s). They are UNCHANGED:",
                self.refused.len()
            );
            for (path, why) in &self.refused {
                outln!("  {}: {why}", path.display());
            }
        }
        match self.refused.is_empty() {
            true => Ok(()),
            false => Err(crate::exit_codes::ReportedFailure::Input.into()),
        }
    }
}
