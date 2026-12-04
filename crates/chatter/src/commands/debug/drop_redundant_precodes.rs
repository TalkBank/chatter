//! `chatter experimental transform drop-redundant-precodes`: remove the
//! redundant `[- code]` precodes (W780) a language detector has vetted.
//!
//! The detector is not in this binary (see
//! [`talkbank_transform::redundant_precode`]); its verdicts arrive as the
//! `--vetting` file `chatter-languages --format precodes` writes, matched to
//! each transcript by the digest of its bytes. The run over the files is the
//! shared driver's ([`super::vetted_repair`]); this is what its report says.

use std::path::{Path, PathBuf};

use talkbank_transform::redundant_precode::{
    DropRedundantPrecodes, KeptPrecode, KeptReason, RemovedPrecode,
};

use super::vetted_repair::{ReportedRepair, Tally};
use super::*;

impl ReportedRepair for DropRedundantPrecodes {
    const NOT_COVERED: &'static str = "not in the vetting as it is now (never vetted, or changed \
         since); run chatter-languages --format precodes on it again";
    const UNMATCHED: &'static str =
        "vetting item NOT APPLIED: not a precoded utterance's main tier";

    fn summary(commit: Commit, tally: &Tally<'_, RemovedPrecode, KeptPrecode>) -> String {
        let action = match commit {
            Commit::Write => "Removed",
            Commit::DryRun => "Would remove",
        };
        format!(
            "{action} {} redundant precode(s) in {} file(s); kept {} the detector did not \
             confirm, in {} file(s) looked at.",
            tally.changed().count(),
            tally.edited(),
            tally.left(),
            tally.looked_at()
        )
    }

    fn changed_text(removed: &RemovedPrecode) -> String {
        format!("removed [- {}]", removed.code)
    }

    fn left_text(kept: &KeptPrecode) -> String {
        let why = match &kept.reason {
            KeptReason::Contradicted => {
                "the detector read the utterance as another language".to_owned()
            }
            KeptReason::Unjudged => {
                "the detector could not confirm the language (too short or not confident)"
                    .to_owned()
            }
            KeptReason::NotVetted => "the vetting has no record for this precode".to_owned(),
            KeptReason::OtherCode(code) => {
                format!("the vetting's record for this utterance is about [- {code}]")
            }
        };
        format!("kept [- {}]: {why}", kept.code)
    }
}

/// Remove the vetted redundant precodes of every named transcript.
///
/// Implements `chatter experimental transform drop-redundant-precodes
/// --vetting FILE`; see [`super::vetted_repair::run`] for what is refused
/// and how the run exits. Redundant precodes the vetting does not confirm
/// are kept, listed by line, and are not a failure.
pub fn run_drop_redundant_precodes(
    paths: &[PathBuf],
    vetting: &Path,
    commit: Commit,
) -> crate::exit_codes::CommandResult {
    super::vetted_repair::run(&DropRedundantPrecodes, paths, vetting, commit)
}
