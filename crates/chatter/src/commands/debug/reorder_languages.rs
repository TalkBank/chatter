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

use super::whole_file::{Repaired, WholeFileRun};
use super::*;

/// Why a decided order was not applied to one file, beyond the refusals
/// every whole-file repair shares.
enum OrderRefused {
    /// The decisions hold none for these exact bytes.
    Undecided,
    /// The decided order cannot be applied to this file.
    Reorder(ReorderRefusal),
}

impl fmt::Display for OrderRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Undecided => f.write_str(
                "not in the decisions file as it is now (never decided, or changed since)",
            ),
            Self::Reorder(refusal) => refusal.fmt(f),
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
    let run = WholeFileRun::of(paths, commit, "reordering @Languages", |open| {
        let edit = open
            .file
            .bind_order(&decisions)
            .map_err(|_undecided| OrderRefused::Undecided)?;
        let (file, outcome) = reorder_languages(edit).map_err(OrderRefused::Reorder)?;
        Ok(match outcome {
            ReorderOutcome::Reordered(stats) => Repaired::Edited {
                edit: InPlace { file },
                stats,
            },
            ReorderOutcome::AlreadyInOrder => Repaired::Unneeded,
        })
    })?;
    report(commit, &run)?;
    run.finish()
}

/// Print what was (or would be) reordered with its effect, what needed
/// nothing, and what was refused.
fn report(
    commit: Commit,
    run: &WholeFileRun<ReorderStats, OrderRefused>,
) -> crate::exit_codes::CommandResult {
    let WholeFileRun {
        changed,
        unneeded: in_order,
        ..
    } = run;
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
             {} [- {primary}] precode(s) now repeat the first language (W780, kept); \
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
    if *in_order > 0 {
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
    Ok(())
}
