//! `chatter experimental transform retag-language`, corpus-wide correction of a mislabelled code.

use std::path::PathBuf;

use talkbank_model::model::{LanguageCode, Relabel, SameCode};
use talkbank_transform::retag_language::{RetagRefusal, RetagStats, retag_language};

use super::*;

/// Retag every occurrence of one language code as another, in place.
///
/// Implements `chatter experimental transform retag-language --from X --to Y`. A code is named by
/// `@Languages`, by the language field of each `@ID`, by `[- code]` utterance
/// scopes and by `word@s:code` markers, and all of them move together; a file
/// naming it with a `<a b> [@s:code]` span or a mixed `@s:a+b` / `@s:a&b`
/// marker is REFUSED rather than partially retagged, because moving four
/// notations out of five produces a file that contradicts itself.
///
/// `--to` is deduplicated in `@Languages`: retagging a code the file already
/// declares merges the two entries at the earlier position, so the primary
/// language keeps its place. A `[- code]` scope that the retag leaves naming
/// the primary language is removed, since the utterance is in that language
/// without it (W780). A file where the merge would change what a bare `@s`
/// switches to is refused, as is a scope naming an undeclared `--from`.
///
/// A file that cannot be opened for in-place editing is reported and
/// skipped, so one bad file does not kill a multi-file run; see
/// [`InPlace::open`] for what that covers.
pub fn run_retag_language(
    paths: &[PathBuf],
    from: LanguageCode,
    to: LanguageCode,
    commit: Commit,
) -> crate::exit_codes::CommandResult {
    let relabel = Relabel::new(from, to).map_err(|SameCode(code)| {
        die(&format!(
            "--from and --to are both {code}; nothing to retag"
        ))
    })?;
    let (from, to) = (relabel.source(), relabel.target());

    let (files, parser) = super::transcripts_and_parser(paths)?;
    let mut files_changed = 0usize;
    let mut totals = RetagStats::default();
    let mut refused: Vec<PathBuf> = Vec::new();
    let mut declaration_refusals = 0usize;

    for path in files {
        let Some(open) = InPlace::open(&parser, path.clone()) else {
            refused.push(path);
            continue;
        };

        let mut open = open.begin_edit();
        let stats = match retag_language(open.model_mut(), relabel.clone()) {
            Ok(stats) => stats,
            Err(RetagRefusal::Declaration(reason)) => {
                declaration_refusals += 1;
                eprintln!(
                    "Refusing language retag for {}: {reason}",
                    open.path().display()
                );
                continue;
            }
            Err(
                RetagRefusal::NamesCodeInSpan
                | RetagRefusal::NamesCodeInMixedMarker
                | RetagRefusal::UndeclaredScope
                | RetagRefusal::ShortcutMeaningChanges,
            ) => {
                refused.push(open.path().to_path_buf());
                continue;
            }
        };
        if stats.is_empty() {
            continue;
        }
        let path = open.path().to_owned();
        match open.commit(commit)? {
            Ok(Committed::Wrote | Committed::WouldWrite) => {
                files_changed += 1;
                totals += stats;
            }
            Ok(Committed::Unchanged) => {}
            Err(error) => {
                eprintln!("ERROR: cannot publish {}: {error}", path.display());
                refused.push(path);
            }
        }
    }

    let action = match commit {
        Commit::Write => "Retagged",
        Commit::DryRun => "Would retag",
    };
    if files_changed == 0 && declaration_refusals == 0 && refused.is_empty() {
        outln!("No {from} occurrences to retag.");
    } else {
        let RetagStats {
            declarations,
            id_languages,
            utterance_scopes,
            utterance_scopes_removed,
            word_markers,
        } = totals;
        outln!(
            "{action} {from} -> {to} in {files_changed} file(s): \
             {declarations} declaration(s), {id_languages} @ID language field(s), {utterance_scopes} utterance scope(s), {word_markers} word marker(s); \
             {utterance_scopes_removed} utterance scope(s) removed as naming the primary language."
        );
    }

    // REPORTED, not silently skipped: a refusal is the tool declining to leave a
    // file half-retagged, and the operator has to know which files still name
    // the old code.
    if !refused.is_empty() {
        outln!(
            "\nREFUSED {} file(s) that cannot be rewritten. They are UNCHANGED and still name the old code:",
            refused.len()
        );
        for path in &refused {
            outln!("  {}", path.display());
        }
    }
    if !refused.is_empty() || declaration_refusals > 0 {
        return Err(crate::exit_codes::ReportedFailure::Input.into());
    }
    Ok(())
}
