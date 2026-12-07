//! The draft's paired terminal-bullet and receipt mutations.

use talkbank_model::model::{Line, Utterance, WrittenTiming};
use talkbank_model::validation::SpeakerTimingFinding;

use super::{MergeDraft, media::DraftMedia};
use crate::transcript_merge::{
    BulletEdit, BulletEditReason, BulletPreservation, CallerEditReason, OutputIdx,
    TerminalBulletOutcome,
};

/// Why a draft refused a bullet edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BulletEditError {
    /// The occupied terminal slot is rejected source, not editable timing.
    #[error("output utterance {output} has unparsed terminal timing")]
    UnparsedTerminalBullet {
        /// The output utterance the edit targeted.
        output: OutputIdx,
    },
    /// The draft has no output utterance at this position. For a repair, the
    /// finding names a turn the draft does not have: it came from another
    /// file.
    #[error("the merged draft has no output utterance {output}")]
    NoSuchUtterance {
        /// The output utterance the edit targeted.
        output: OutputIdx,
    },
    /// The utterance has no end-of-line bullet. A draft edit replaces or
    /// withdraws timing; it never gives an utterance timing it did not have,
    /// so a withdrawn bullet stays withdrawn.
    #[error("output utterance {output} has no end-of-line bullet to edit")]
    NoTerminalBullet {
        /// The output utterance the edit targeted.
        output: OutputIdx,
    },
    /// The finding a repair cites does not hold in the draft as it stands:
    /// taken from another file, or already repaired. Held means the same rule
    /// between the same two turns
    /// ([`talkbank_model::validation::SpeakerTimingFinding::key`]), so a
    /// finding an earlier repair edit changed but did not remove still holds.
    #[error("the finding the edit of output utterance {output} claims to repair does not hold")]
    RepairNotHeld {
        /// The output utterance the edit targeted.
        output: OutputIdx,
    },
}

/// Which turn of a speaker timing finding a repair edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindingTurn {
    /// The earlier turn the rule compared against
    /// ([`talkbank_model::validation::SpeakerTimingFinding::previous`]).
    Previous,
    /// The turn that violates the rule
    /// ([`talkbank_model::validation::SpeakerTimingFinding::current`]).
    Current,
}

impl FindingTurn {
    /// The output utterance this turn of `finding` is. A draft's utterances
    /// are its output utterances in order, so a finding of the draft names
    /// outputs by position.
    fn of(self, finding: &SpeakerTimingFinding) -> OutputIdx {
        OutputIdx::new(match self {
            Self::Previous => finding.previous().idx(),
            Self::Current => finding.current().idx(),
        })
    }
}

/// What a draft edit does to an end-of-line bullet.
#[derive(Debug, Clone, PartialEq)]
pub enum TerminalEdit {
    /// Replace the bullet with this one. Replacing it with the timing the
    /// merge assembled restores it: the edit record and its reasons go.
    Replace(talkbank_model::model::Bullet),
    /// Remove the bullet; the utterance's line and words stay.
    Withdraw,
}

impl<R: CallerEditReason> MergeDraft<R> {
    /// Repair `finding`, a speaker timing finding of this draft, by editing
    /// the end-of-line bullet of its `turn`.
    ///
    /// The edited output is the finding's own turn, so a repair cannot edit
    /// an utterance the finding does not name. The finding must hold in the
    /// draft as it stands, by its key: the same rule between the same two
    /// turns. So two repairs may cite the same finding as first observed, for
    /// instance shortening the earlier turn of an E704 overlap and then, if
    /// that cannot reach the bound, moving the later turn's start; the second
    /// is admitted because the shortened overlap is still that finding. Once
    /// a repair removes it, citing it again is refused with
    /// [`BulletEditError::RepairNotHeld`].
    ///
    /// The receipt records the finding as given, in
    /// [`BulletEditReason::Repairs`]. [`MergeDraft::validate`] refuses the draft
    /// while a cited finding still holds.
    pub fn repair_terminal_bullet(
        &mut self,
        finding: &SpeakerTimingFinding,
        turn: FindingTurn,
        edit: TerminalEdit,
    ) -> Result<(), BulletEditError> {
        let output = turn.of(finding);
        self.target(output)?.repair(finding, edit)
    }

    /// Replace the end-of-line bullet of output utterance `output` for the
    /// caller's `reason`. Editing an utterance again keeps its assembled
    /// timing in the record and adds the new reason; restoring that timing
    /// removes the record and its reasons.
    pub fn set_terminal_bullet(
        &mut self,
        output: OutputIdx,
        bullet: talkbank_model::model::Bullet,
        reason: R,
    ) -> Result<(), BulletEditError> {
        self.target(output)?.target.apply(
            TerminalEdit::Replace(bullet),
            BulletEditReason::Caller(reason),
        );
        Ok(())
    }

    /// Remove the end-of-line bullet of output utterance `output` for the
    /// caller's `reason`. The utterance's line and words stay; only its timing
    /// goes.
    ///
    /// For timing that cannot be repaired, such as a final bullet past the end
    /// of the measured media. A withdrawal after a replacement keeps the
    /// assembled timing in the record. A withdrawn bullet cannot be set again:
    /// a draft edit never gives an utterance timing it does not have.
    pub fn withdraw_terminal_bullet(
        &mut self,
        output: OutputIdx,
        reason: R,
    ) -> Result<(), BulletEditError> {
        self.target(output)?
            .target
            .apply(TerminalEdit::Withdraw, BulletEditReason::Caller(reason));
        Ok(())
    }

    /// Bind the receipt and exact utterance, keeping the surrounding lines
    /// available for a repair's timeline check.
    fn target(&mut self, output: OutputIdx) -> Result<LocatedTarget<'_, R>, BulletEditError> {
        let missing = BulletEditError::NoSuchUtterance { output };
        let ordinal = output.utterance().raw();
        let preservation = self
            .receipt
            .utterances
            .get_mut(ordinal)
            .ok_or(missing)?
            .terminal_bullet_mut();
        let lines = self.file.lines_mut().as_mut_slice();
        let line_index = lines
            .iter()
            .enumerate()
            .filter(|(_, line)| line.as_utterance().is_some())
            .nth(ordinal)
            .map(|(index, _)| index)
            .ok_or(missing)?;
        let (before, at_and_after) = lines.split_at_mut(line_index);
        let [Line::Utterance(utterance), after @ ..] = at_and_after else {
            return Err(missing);
        };
        let current = match &utterance.main.content.bullet {
            None => return Err(BulletEditError::NoTerminalBullet { output }),
            Some(talkbank_model::BulletState::Unparsed { .. }) => {
                return Err(BulletEditError::UnparsedTerminalBullet { output });
            }
            Some(talkbank_model::BulletState::Parsed(bullet)) => bullet.timing,
        };
        let assembled = match &*preservation {
            BulletPreservation::Source => current,
            BulletPreservation::Edited(edit) => edit.assembled,
        };
        Ok(LocatedTarget {
            output,
            before,
            target: EditTarget {
                utterance,
                preservation,
                assembled,
                media: &mut self.media,
            },
            after,
        })
    }
}

/// The repair observes the full utterance order while holding the exact
/// target exclusively. Its read-only borrow ends before the edit commits.
struct LocatedTarget<'draft, R> {
    output: OutputIdx,
    before: &'draft [Line],
    target: EditTarget<'draft, R>,
    after: &'draft [Line],
}

impl<R> LocatedTarget<'_, R> {
    fn repair(
        self,
        finding: &SpeakerTimingFinding,
        edit: TerminalEdit,
    ) -> Result<(), BulletEditError> {
        let utterances = self
            .before
            .iter()
            .filter_map(Line::as_utterance)
            .chain(std::iter::once(&*self.target.utterance))
            .chain(self.after.iter().filter_map(Line::as_utterance));
        if !finding.key().holds_among(utterances) {
            return Err(BulletEditError::RepairNotHeld {
                output: self.output,
            });
        }
        self.target
            .apply(edit, BulletEditReason::Repairs(finding.clone()));
        Ok(())
    }
}

/// One admitted terminal bullet and its receipt. Applying the edit consumes
/// the target and withdraws the utterance's previous runtime evidence.
struct EditTarget<'draft, R> {
    utterance: &'draft mut Utterance,
    preservation: &'draft mut BulletPreservation<R>,
    assembled: WrittenTiming,
    media: &'draft mut DraftMedia,
}

impl<R> EditTarget<'_, R> {
    fn apply(mut self, edit: TerminalEdit, reason: BulletEditReason<R>) {
        let slot = &mut self.utterance.edit_tiers().main.content.bullet;
        match edit {
            TerminalEdit::Replace(bullet) => {
                let replacement = bullet.timing;
                *slot = Some(talkbank_model::BulletState::Parsed(bullet));
                if replacement == self.assembled {
                    *self.preservation = BulletPreservation::Source;
                } else {
                    self.record(TerminalBulletOutcome::Replaced(replacement), reason);
                }
            }
            TerminalEdit::Withdraw => {
                *slot = None;
                self.record(TerminalBulletOutcome::Withdrawn, reason);
            }
        }
        self.media.timing_edited();
    }

    /// Record one edit: a first edit starts a record, a later one updates its
    /// outcome and adds its reason.
    fn record(&mut self, outcome: TerminalBulletOutcome, reason: BulletEditReason<R>) {
        match self.preservation {
            BulletPreservation::Edited(edit) => {
                edit.outcome = outcome;
                edit.reasons.push(reason);
            }
            BulletPreservation::Source => {
                *self.preservation = BulletPreservation::Edited(BulletEdit {
                    assembled: self.assembled,
                    outcome,
                    reasons: talkbank_model::model::NonEmptyVec::new(reason, []),
                });
            }
        }
    }
}
