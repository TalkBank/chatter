//! `chatter experimental transform primary-language`, repair of a declaration
//! listing its languages in the wrong order.

use std::path::PathBuf;

use talkbank_model::model::LanguageCode;
use talkbank_transform::primary_language::{
    PrimaryLanguageOutcome, PrimaryLanguageRefusal, PromotionStats, promote_primary_language,
};

use super::whole_file::{Repaired, WholeFileRun};
use super::*;

/// Make `--to` the primary language of every named transcript that declares it.
///
/// Implements `chatter experimental transform primary-language --to X`. See
/// [`talkbank_transform::primary_language`] for what moves and why a bare
/// `@s` changes meaning. Preview by default; [`Commit::Write`] publishes.
/// Files where `X` is already primary are an unchanged success. A file that
/// does not declare `X`, has no usable declaration or cannot be opened for
/// in-place editing is refused by name, left unchanged, and makes the command
/// exit with an input failure after every other file is processed.
pub fn run_primary_language(
    paths: &[PathBuf],
    to: &LanguageCode,
    commit: Commit,
) -> crate::exit_codes::CommandResult {
    let run = WholeFileRun::of(paths, commit, &format!("promoting {to}"), |open| {
        let mut edit = open.begin_edit();
        Ok(match promote_primary_language(edit.model_mut(), to)? {
            PrimaryLanguageOutcome::Promoted(stats) => Repaired::Edited { edit, stats },
            PrimaryLanguageOutcome::AlreadyPrimary => Repaired::Unneeded,
        })
    })?;
    report(to, commit, &run)?;
    run.finish()
}

/// Print what was (or would be) changed, what needed nothing, and what was refused.
fn report(
    to: &LanguageCode,
    commit: Commit,
    run: &WholeFileRun<PromotionStats, PrimaryLanguageRefusal>,
) -> crate::exit_codes::CommandResult {
    let WholeFileRun {
        changed,
        unneeded: already_primary,
        ..
    } = run;
    let action = match commit {
        Commit::Write => "Made",
        Commit::DryRun => "Would make",
    };
    let removed: usize = changed.iter().map(|(_, s)| s.precodes_removed()).sum();
    let words: usize = changed
        .iter()
        .map(|(_, s)| s.shortcut_words_reinterpreted())
        .sum();
    outln!(
        "{action} {to} the primary language in {} file(s): {removed} [- {to}] precode(s) removed; \
         {words} word(s) marked by a bare @s now resolve to a different language.",
        changed.len()
    );
    for (path, stats) in changed {
        outln!(
            "  {}: {} now second; {} precode(s) removed, {} shortcut word(s) reinterpreted",
            path.display(),
            stats.former_primary(),
            stats.precodes_removed(),
            stats.shortcut_words_reinterpreted()
        );
    }
    if *already_primary > 0 {
        outln!(
            "{to} is already the primary language in {already_primary} file(s), left unchanged."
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
