//! `chatter experimental transform primary-language`, repair of a declaration
//! listing its languages in the wrong order.

use std::fmt;
use std::path::PathBuf;

use talkbank_model::model::LanguageCode;
use talkbank_transform::primary_language::{
    PrimaryLanguageOutcome, PrimaryLanguageRefusal, PromotionStats, promote_primary_language,
};

use super::*;

/// Why one file was left unchanged and reported as refused.
enum Refused {
    /// It could not be opened for in-place editing; [`InPlace::open`] has
    /// already said why on stderr.
    NotEditable,
    /// Its declaration does not admit the promotion.
    Promotion(PrimaryLanguageRefusal),
    /// The edited file could not be published; already reported on stderr.
    Publication,
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotEditable => f.write_str("cannot be rewritten in place (see the error above)"),
            Self::Promotion(refusal) => refusal.fmt(f),
            Self::Publication => f.write_str("cannot be published (see the error above)"),
        }
    }
}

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
    let (files, parser) = super::transcripts_and_parser(paths)?;

    let mut changed: Vec<(PathBuf, PromotionStats)> = Vec::new();
    let mut already_primary = 0usize;
    let mut refused: Vec<(PathBuf, Refused)> = Vec::new();

    for path in files {
        let Some(mut open) = InPlace::open(&parser, path.clone()) else {
            refused.push((path, Refused::NotEditable));
            continue;
        };
        let stats = match promote_primary_language(open.model_mut(), to) {
            Ok(PrimaryLanguageOutcome::Promoted(stats)) => stats,
            Ok(PrimaryLanguageOutcome::AlreadyPrimary) => {
                already_primary += 1;
                continue;
            }
            Err(refusal) => {
                refused.push((path, Refused::Promotion(refusal)));
                continue;
            }
        };
        match open.commit(commit)? {
            Ok(Committed::Wrote | Committed::WouldWrite) => changed.push((path, stats)),
            // A promotion always reorders the header line, so an edit that
            // renders the source bytes is a defect, not a file to skip quietly.
            Ok(Committed::Unchanged) => {
                eprintln!(
                    "ERROR: internal: promoting {to} in {} changed no bytes",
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

    report(to, commit, &changed, already_primary, &refused)?;
    if refused.is_empty() {
        Ok(())
    } else {
        Err(crate::exit_codes::ReportedFailure::Input.into())
    }
}

/// Print what was (or would be) changed, what needed nothing, and what was refused.
fn report(
    to: &LanguageCode,
    commit: Commit,
    changed: &[(PathBuf, PromotionStats)],
    already_primary: usize,
    refused: &[(PathBuf, Refused)],
) -> crate::exit_codes::CommandResult {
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
    if already_primary > 0 {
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
