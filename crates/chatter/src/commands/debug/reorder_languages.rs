//! `chatter experimental transform reorder-languages`: set each file's
//! `@Languages` to the order a person decided, and change nothing else.
//!
//! The decisions arrive as the `--decisions` file of `order_decision`
//! records (see [`talkbank_transform::language_order`]), matched to each
//! transcript by the digest of its bytes. The edit is the header line only;
//! the report says what that does to what the file claims.

use std::fmt;
use std::path::{Path, PathBuf};

use talkbank_transform::language_order::{
    OrderDecisions, ReorderOutcome, ReorderRefusal, ReorderStats, listed, reorder_languages,
};

use super::*;

/// Why one file was left unchanged and reported as refused.
enum Refused {
    /// It could not be opened for in-place editing; [`InPlace::open`] has
    /// already said why on stderr.
    NotEditable,
    /// The decisions hold none for these exact bytes.
    Undecided,
    /// The decided order cannot be applied to this file.
    Reorder(ReorderRefusal),
    /// The edited file could not be published; already reported on stderr.
    Publication,
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotEditable => f.write_str("cannot be rewritten in place (see the error above)"),
            Self::Undecided => f.write_str(
                "not in the decisions file as it is now (never decided, or changed since)",
            ),
            Self::Reorder(refusal) => refusal.fmt(f),
            Self::Publication => f.write_str("cannot be published (see the error above)"),
        }
    }
}

/// Apply the recorded `@Languages` order decisions to every named transcript.
///
/// Implements `chatter experimental transform reorder-languages --decisions
/// FILE`. Preview by default; [`Commit::Write`] publishes. A file already in
/// its decided order is an unchanged success. A file the decisions do not
/// cover, whose decided order is not its declared codes reordered or would
/// leave a bare `@s` meaning nothing, or that cannot be opened for in-place
/// editing is refused by name, left unchanged, and makes the command exit
/// with an input failure after every other file is processed.
pub fn run_reorder_languages(
    paths: &[PathBuf],
    decisions: &Path,
    commit: Commit,
) -> crate::exit_codes::CommandResult {
    let text = std::fs::read_to_string(decisions)
        .map_err(|error| die(&format!("cannot read {}: {error}", decisions.display())))?;
    let decisions = OrderDecisions::read(&text)
        .map_err(|error| die(&format!("{}: {error}", decisions.display())))?;
    let (files, parser) = super::transcripts_and_parser(paths)?;

    let mut changed: Vec<(PathBuf, ReorderStats)> = Vec::new();
    let mut in_order = 0usize;
    let mut refused: Vec<(PathBuf, Refused)> = Vec::new();

    for path in files {
        let Some(mut open) = InPlace::open(&parser, path.clone()) else {
            refused.push((path, Refused::NotEditable));
            continue;
        };
        let Ok(edit) = open.bind_order(&decisions) else {
            refused.push((path, Refused::Undecided));
            continue;
        };
        let stats = match reorder_languages(edit) {
            Ok(ReorderOutcome::Reordered(stats)) => stats,
            Ok(ReorderOutcome::AlreadyInOrder) => {
                in_order += 1;
                continue;
            }
            Err(refusal) => {
                refused.push((path, Refused::Reorder(refusal)));
                continue;
            }
        };
        match open.commit(commit)? {
            Ok(Committed::Wrote | Committed::WouldWrite) => changed.push((path, stats)),
            // A reorder always rewrites the header line, so an edit that
            // renders the source bytes is a defect, not a file to skip quietly.
            Ok(Committed::Unchanged) => {
                eprintln!(
                    "ERROR: internal: reordering @Languages in {} changed no bytes",
                    path.display()
                );
                return Err(crate::exit_codes::ReportedFailure::Internal.into());
            }
            Err(error) => {
                eprintln!("ERROR: cannot publish {}: {error}", path.display());
                refused.push((path, Refused::Publication));
            }
        }
    }

    report(commit, &changed, in_order, &refused)?;
    match refused.is_empty() {
        true => Ok(()),
        false => Err(crate::exit_codes::ReportedFailure::Input.into()),
    }
}

/// Print what was (or would be) reordered with its effect, what needed
/// nothing, and what was refused.
fn report(
    commit: Commit,
    changed: &[(PathBuf, ReorderStats)],
    in_order: usize,
    refused: &[(PathBuf, Refused)],
) -> crate::exit_codes::CommandResult {
    let action = match commit {
        Commit::Write => "Reordered",
        Commit::DryRun => "Would reorder",
    };
    outln!(
        "{action} @Languages in {} file(s); no other line changes.",
        changed.len()
    );
    for (path, stats) in changed {
        let primary = stats.decided.order().first();
        outln!(
            "  {}: @Languages {} -> {} ({}): {} utterance(s) without a precode now claim {primary}; \
             {} [- {primary}] precode(s) now repeat the first language (E780, kept); \
             {} word(s) marked by a bare @s now resolve differently",
            path.display(),
            listed(stats.before.iter()),
            listed(stats.decided.order().iter()),
            stats.decided.reason(),
            stats.utterances_relabelled,
            stats.precodes_now_redundant,
            stats.shortcut_words_reinterpreted,
        );
    }
    if in_order > 0 {
        outln!("{in_order} file(s) already in their decided order, left unchanged.");
    }
    if changed
        .iter()
        .any(|(_, stats)| stats.precodes_now_redundant > 0)
    {
        outln!(
            "Precodes that now repeat the first language are kept: run `chatter-languages \
             --format precodes` on the reordered files and `drop-redundant-precodes --vetting` \
             to remove those a detector confirms."
        );
    }
    if !changed.is_empty() {
        outln!(
            "Dependent tiers generated from the old labels, such as %mor, are not changed \
             and should be regenerated."
        );
    }
    // REPORTED, not silently skipped: the operator has to know which files
    // still carry the old declaration.
    if !refused.is_empty() {
        outln!("\nREFUSED {} file(s). They are UNCHANGED:", refused.len());
        for (path, why) in refused {
            outln!("  {}: {why}", path.display());
        }
    }
    Ok(())
}
