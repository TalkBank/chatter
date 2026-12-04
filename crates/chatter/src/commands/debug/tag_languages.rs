//! `chatter experimental transform tag-languages`: give each unmarked
//! utterance a reader decided is in another declared language its
//! `[- code]` precode.
//!
//! The decisions arrive as the `--decisions` file (see
//! [`talkbank_transform::language_tagging`]), matched to each transcript by
//! the digest of its bytes. A detector reading recorded in it is reported
//! beside each decision and decides nothing. The run over the files is the
//! shared driver's ([`super::vetted_repair`]); this is what its report says.

use std::path::{Path, PathBuf};

use talkbank_transform::language_tagging::{
    LeftReason, TagLanguages, TaggedUtterance, UnmarkedEvidence,
};

use super::vetted_repair::{ReportedRepair, Tally};
use super::*;

impl ReportedRepair for TagLanguages {
    const NOT_COVERED: &'static str =
        "not in the decisions file as it is now (never read, or changed since)";
    const UNMATCHED: &'static str = "decision NOT APPLIED: not an unmarked utterance's main tier";

    fn summary(commit: Commit, tally: &Tally<'_, TaggedUtterance, LeftReason>) -> String {
        let action = match commit {
            Commit::Write => "Tagged",
            Commit::DryRun => "Would tag",
        };
        let reinterpreted: usize = tally
            .changed()
            .map(|tagged| tagged.shortcut_words_reinterpreted)
            .sum();
        format!(
            "{action} {} unmarked utterance(s) in {} file(s); left {} untagged, in {} file(s) \
             looked at; {reinterpreted} word(s) marked by a bare @s now resolve differently.",
            tally.changed().count(),
            tally.edited(),
            tally.left(),
            tally.looked_at()
        )
    }

    fn changed_text(tagged: &TaggedUtterance) -> String {
        let shortcut = match tagged.shortcut_words_reinterpreted {
            0 => String::new(),
            words => format!("; {words} bare @s word(s) now resolve differently"),
        };
        let explicit = match tagged.shortcut_words_made_explicit {
            0 => String::new(),
            words => format!("; {words} bare @s word(s) made explicit to keep their language"),
        };
        format!(
            "tagged [- {}] (detector: {}): {}{shortcut}{explicit}",
            tagged.code,
            detector_text(tagged.detector.as_ref()),
            tagged.reason
        )
    }

    fn left_text(reason: &LeftReason) -> String {
        let why = match reason {
            LeftReason::Kept(reason) => format!("kept: {reason}"),
            LeftReason::Unclear(reason) => format!("unclear: {reason}"),
            LeftReason::NotRead => "not read".to_owned(),
            LeftReason::NotASwitch(code) => format!(
                "the decision names {code}, which is not a switch from the primary language"
            ),
            LeftReason::ShortcutSpanUnderFurther(code) => format!(
                "the decision names {code}, a third or later language, and a bare <...> [@s] \
                 span here would then mean nothing (E248); mark the span's language explicitly"
            ),
        };
        format!("left: {why}")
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

/// Apply the recorded reading decisions to every named transcript.
///
/// Implements `chatter experimental transform tag-languages --decisions
/// FILE`; see [`super::vetted_repair::run`] for what is refused and how the
/// run exits. Unmarked utterances without a tag decision are left, listed by
/// line with the reader's reason, and are not a failure.
pub fn run_tag_languages(
    paths: &[PathBuf],
    decisions: &Path,
    commit: Commit,
) -> crate::exit_codes::CommandResult {
    super::vetted_repair::run(&TagLanguages, paths, decisions, commit)
}
