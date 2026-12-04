//! `chatter experimental transform tag-word-languages`: put single words in
//! the language a person decided, with the smallest marker that resolves to
//! it.
//!
//! The decisions arrive as the `--decisions` file (see
//! [`talkbank_transform::word_tagging`]), matched to each transcript by the
//! digest of its bytes. The run over the files is the shared driver's
//! ([`super::vetted_repair`]); this is what its report says.

use std::path::{Path, PathBuf};

use talkbank_model::model::WordLanguageMarker;
use talkbank_transform::word_tagging::{LeftWords, TagWordLanguages, TaggedWords, WordKey};

use super::vetted_repair::{ReportedRepair, Tally};
use super::*;

impl ReportedRepair for TagWordLanguages {
    const NOT_COVERED: &'static str =
        "not in the decisions file as it is now (never read, or changed since)";
    const UNMATCHED: &'static str = "decision NOT APPLIED: no utterance's main tier at this line";

    fn summary(commit: Commit, tally: &Tally<'_, TaggedWords, LeftWords>) -> String {
        let action = match commit {
            Commit::Write => "Wrote",
            Commit::DryRun => "Would write",
        };
        let words: usize = tally.changed().map(|tagged| tagged.written.len()).sum();
        format!(
            "{action} the language of {words} word(s) on {} line(s) in {} file(s); \
             left {} line(s), in {} file(s) looked at.",
            tally.changed().count(),
            tally.edited(),
            tally.left(),
            tally.looked_at()
        )
    }

    fn changed_text(tagged: &TaggedWords) -> String {
        let mut parts: Vec<String> = tagged
            .written
            .iter()
            .map(|word| {
                format!(
                    "{}: {} -> {} ({}): {}",
                    word.key,
                    marker_text(word.before.as_ref()),
                    word.mark,
                    word.language,
                    word.reason
                )
            })
            .collect();
        parts.extend(
            tagged
                .already_right
                .iter()
                .map(|key| format!("{key}: already right")),
        );
        // A licensed word the write walk did not reach is a defect, shown
        // rather than dropped.
        parts.extend(
            tagged
                .missed
                .iter()
                .map(|key| format!("{key}: INTERNAL ERROR, licensed but NOT WRITTEN")),
        );
        parts.join("; ")
    }

    fn left_text(left: &LeftWords) -> String {
        match left {
            LeftWords::AlreadyRight(words) => format!("left: already right: {}", keys(words)),
            LeftWords::Refused(refused) => format!(
                "left, NOTHING written on this line: {}",
                refused
                    .iter()
                    .map(|(key, why)| format!("{key}: {why}"))
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
            LeftWords::UtteranceLanguageUndeclared => {
                "left: the utterance's precode names an undeclared language".to_owned()
            }
        }
    }
}

/// A word's marker before the write, for a person.
fn marker_text(marker: Option<&WordLanguageMarker>) -> String {
    match marker {
        None => "no marker".to_owned(),
        Some(WordLanguageMarker::Shortcut) => "@s".to_owned(),
        Some(WordLanguageMarker::Explicit(code)) => format!("@s:{code}"),
        Some(WordLanguageMarker::Multiple(codes)) => {
            format!("@s:{}", joined(codes.as_slice(), "+"))
        }
        Some(WordLanguageMarker::Ambiguous(codes)) => {
            format!("@s:{}", joined(codes.as_slice(), "&"))
        }
    }
}

/// Codes joined by a marker's separator.
fn joined(codes: &[talkbank_model::model::LanguageCode], separator: &str) -> String {
    codes
        .iter()
        .map(talkbank_model::model::LanguageCode::as_str)
        .collect::<Vec<_>>()
        .join(separator)
}

/// Words, for a person.
fn keys(words: &[WordKey]) -> String {
    words
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

/// Apply the recorded word decisions to every named transcript.
///
/// Implements `chatter experimental transform tag-word-languages
/// --decisions FILE`; see [`super::vetted_repair::run`] for what is refused
/// and how the run exits. A line left (a word not found, inside a span, or
/// unable to take a marker) is listed with every word's reason and is not a failure.
pub fn run_tag_word_languages(
    paths: &[PathBuf],
    decisions: &Path,
    commit: Commit,
) -> crate::exit_codes::CommandResult {
    super::vetted_repair::run(&TagWordLanguages, paths, decisions, commit)
}
