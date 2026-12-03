//! `chatter experimental transform tag-languages`: give each unmarked
//! utterance a reader decided is in another declared language its
//! `[- code]` precode.
//!
//! The decisions arrive as the `--decisions` file (see
//! [`talkbank_transform::language_tagging`]), matched to each transcript by
//! the digest of its bytes. A detector reading recorded in it is reported
//! beside each decision and decides nothing.

use std::fmt;
use std::path::{Path, PathBuf};

use talkbank_transform::language_tagging::{
    LeftReason, LeftUtterance, ReadDecision, TagOutcome, TagRefusal, TaggedUtterance,
    UnmarkedEvidence, apply_read_decisions,
};
use talkbank_transform::language_vetting::Vettings;

use super::*;

/// Why one file was left unchanged and reported as refused.
enum Refused {
    /// It could not be opened for in-place editing; [`InPlace::open`] has
    /// already said why on stderr.
    NotEditable,
    /// The decisions file has no record for these exact bytes: never read,
    /// or changed since.
    NotRead,
    /// Its declaration or its decisions do not admit the edit.
    Tag(TagRefusal),
    /// The edited file could not be published; already reported on stderr.
    Publication,
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotEditable => f.write_str("cannot be rewritten in place (see the error above)"),
            Self::NotRead => {
                f.write_str("not in the decisions file as it is now (never read, or changed since)")
            }
            Self::Tag(refusal) => refusal.fmt(f),
            Self::Publication => f.write_str("cannot be published (see the error above)"),
        }
    }
}

/// One file the command looked at and did not refuse.
struct Done {
    path: PathBuf,
    outcome: TagOutcome,
}

/// Apply the recorded reading decisions to every named transcript.
///
/// Implements `chatter experimental transform tag-languages --decisions
/// FILE`. Preview by default; [`Commit::Write`] publishes. A file whose bytes
/// the decisions do not cover, that has no usable declaration, or that cannot
/// be opened for in-place editing is refused by name, left unchanged, and
/// makes the command exit with an input failure after every other file is
/// processed. Unmarked utterances without a tag decision are left, listed by
/// line with the reader's reason, and are not a failure.
pub fn run_tag_languages(
    paths: &[PathBuf],
    decisions: &Path,
    commit: Commit,
) -> crate::exit_codes::CommandResult {
    let text = std::fs::read_to_string(decisions)
        .map_err(|error| die(&format!("cannot read {}: {error}", decisions.display())))?;
    let read = Vettings::<ReadDecision>::read(&text)
        .map_err(|error| die(&format!("{}: {error}", decisions.display())))?;
    let (files, parser) = super::transcripts_and_parser(paths)?;

    let mut done: Vec<Done> = Vec::new();
    let mut refused: Vec<(PathBuf, Refused)> = Vec::new();

    for path in files {
        let Some(mut open) = InPlace::open(&parser, path.clone()) else {
            refused.push((path, Refused::NotEditable));
            continue;
        };
        let (source, model) = open.source_and_model_mut();
        let Some(decided) = read.of(source) else {
            refused.push((path, Refused::NotRead));
            continue;
        };
        let outcome = match apply_read_decisions(model, source, decided) {
            Ok(outcome) => outcome,
            Err(refusal @ TagRefusal::WriterDisagreed(_)) => {
                eprintln!("ERROR: {}: {refusal}", path.display());
                return Err(crate::exit_codes::ReportedFailure::Internal.into());
            }
            Err(refusal) => {
                refused.push((path, Refused::Tag(refusal)));
                continue;
            }
        };
        match (outcome.tagged.is_empty(), open.commit(commit)?) {
            (_, Err(error)) => {
                eprintln!("ERROR: cannot publish {}: {error}", path.display());
                refused.push((path, Refused::Publication));
                continue;
            }
            (true, Ok(Committed::Unchanged))
            | (false, Ok(Committed::Wrote | Committed::WouldWrite)) => {}
            // A tag always changes its line, and no tag changes nothing: any
            // other pairing is a defect, not a file to skip.
            (true, Ok(Committed::Wrote | Committed::WouldWrite))
            | (false, Ok(Committed::Unchanged)) => {
                eprintln!(
                    "ERROR: internal: tagging {} utterance(s) of {} changed the bytes inconsistently",
                    outcome.tagged.len(),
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

/// One reported unmarked utterance.
enum Spot<'a> {
    Tagged(&'a TaggedUtterance),
    Left(&'a LeftUtterance),
}

impl Spot<'_> {
    const fn line(&self) -> std::num::NonZeroUsize {
        match self {
            Self::Tagged(tagged) => tagged.line,
            Self::Left(left) => left.line,
        }
    }
}

/// What a left utterance's reason says to a person.
fn left_text(reason: &LeftReason) -> String {
    match reason {
        LeftReason::Kept(reason) => format!("kept: {reason}"),
        LeftReason::Unclear(reason) => format!("unclear: {reason}"),
        LeftReason::NotRead => "not read".to_owned(),
        LeftReason::NotASwitch(code) => {
            format!("the decision names {code}, which is not a switch from the primary language")
        }
    }
}

/// The detector's recorded evidence, for a person.
fn detector_text(detector: Option<&UnmarkedEvidence>) -> String {
    match detector {
        None => "no reading".to_owned(),
        Some(UnmarkedEvidence::InForce) => "in force".to_owned(),
        Some(UnmarkedEvidence::Declared(code)) => code.to_string(),
        Some(UnmarkedEvidence::Other) => "other".to_owned(),
        Some(UnmarkedEvidence::Unjudged) => "unjudged".to_owned(),
    }
}

/// Print every tag and every left utterance, one per line, then the refused
/// files: the preview is the audit trail of the edit.
fn report(
    commit: Commit,
    done: &[Done],
    refused: &[(PathBuf, Refused)],
) -> crate::exit_codes::CommandResult {
    let action = match commit {
        Commit::Write => "Tagged",
        Commit::DryRun => "Would tag",
    };
    let tagged: usize = done.iter().map(|file| file.outcome.tagged.len()).sum();
    let left: usize = done.iter().map(|file| file.outcome.left.len()).sum();
    let reinterpreted: usize = done
        .iter()
        .flat_map(|file| &file.outcome.tagged)
        .map(|tagged| tagged.shortcut_words_reinterpreted)
        .sum();
    let edited = done
        .iter()
        .filter(|file| !file.outcome.tagged.is_empty())
        .count();
    outln!(
        "{action} {tagged} unmarked utterance(s) in {edited} file(s); left {left} untagged, in {} \
         file(s) looked at; {reinterpreted} word(s) marked by a bare @s now resolve differently.",
        done.len()
    );
    for file in done {
        // Tags and left utterances in line order, one line each.
        let mut spots: Vec<Spot<'_>> = file
            .outcome
            .tagged
            .iter()
            .map(Spot::Tagged)
            .chain(file.outcome.left.iter().map(Spot::Left))
            .collect();
        spots.sort_by_key(Spot::line);
        for spot in spots {
            match spot {
                Spot::Tagged(tagged) => {
                    let shortcut = match tagged.shortcut_words_reinterpreted {
                        0 => String::new(),
                        words => format!("; {words} bare @s word(s) now resolve differently"),
                    };
                    outln!(
                        "  {}:{}: tagged [- {}] (detector: {}): {}{shortcut}",
                        file.path.display(),
                        tagged.line,
                        tagged.code,
                        detector_text(tagged.detector.as_ref()),
                        tagged.reason
                    );
                }
                Spot::Left(left) => outln!(
                    "  {}:{}: left: {}",
                    file.path.display(),
                    left.line,
                    left_text(&left.reason)
                ),
            }
        }
    }
    // A decision that met no unmarked utterance was not applied: reported.
    for file in done {
        for line in &file.outcome.unmatched {
            outln!(
                "  {}:{line}: decision NOT APPLIED: not an unmarked utterance's main tier",
                file.path.display()
            );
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
