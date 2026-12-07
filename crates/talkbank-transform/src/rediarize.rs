//! Re-attribute utterance speakers from an external diarization.
//!
//! Given a parsed [`ChatFile`] whose utterances carry media time bullets
//! (`\u{15}start_end\u{15}`) and a set of timestamped [`DiarizationTurn`]s
//! produced by an external diarizer (e.g. pyannote), reassign each
//! utterance's main-tier speaker to the diarization track that covers its
//! time span the most. This repairs transcripts whose word content is
//! correct but whose speaker attribution came from a weaker diarizer
//! (e.g. a bundled ASR that under-counts or mixes speakers).
//!
//! The diarizer is a pure DATA boundary: turns arrive as
//! [`DiarizationTurn`] values (a track code plus a [`TimeSpanMs`]), admitted
//! once to a start-ordered [`DiarizationTimeline`]; this module never touches
//! audio. It operates entirely on the typed CHAT model and re-serializes
//! through the model, never string-assembling CHAT.
//!
//! Design contract:
//! - An utterance with no bullet, or whose bullet overlaps NO turn, is
//!   left byte-stable and returned in [`RediarizeOutcome::flagged`] with
//!   the reason. When a contestation threshold is supplied, the report includes
//!   splits that meet it.
//! - `@Participants` / `@ID` headers are reconciled to exactly the set of
//!   tracks that end up used, so the output is self-consistent CHAT ready
//!   for the downstream `speaker-id` / `merge` pipeline, which assigns the
//!   real roles. This module only fixes WHICH anonymous track owns each
//!   utterance; it does not assign roles.

mod headers;
mod outcome;
mod ownership;
mod timeline;
mod wire;

use std::collections::HashSet;

use talkbank_model::model::{ChatFile, Line, SpeakerCode, TranscriptName};
use talkbank_model::validation::ValidChatFile;
use talkbank_model::{ErrorFreeDocument, ErrorFreeLine, NullErrorSink, WriteChat};

use crate::PipelineError;

use headers::reconcile_headers;

pub use crate::speaker_token::SpeakerTokenError;
pub use outcome::{ContestedUtterance, FlagReason, FlaggedUtterance, RediarizeOutcome};
pub use ownership::{ContestedThreshold, InvalidThreshold, RunnerUpShare, TrackOwnership};
pub use timeline::{DiarizationTimeline, DiarizationTurn, InvertedSpan, TimeSpanMs};
pub use wire::{TurnsJsonError, parse_turns_json};

/// Content-level entry point mirroring `speaker_id::apply_mapping`:
/// parse and validate `content` under `name`, run [`rediarize`], and
/// serialize the validated result. This is the seam the CLI (and any future
/// desktop surface) calls, so frontends share one implementation.
pub fn rediarize_content<'timeline>(
    content: &str,
    name: TranscriptName<'_>,
    timeline: &'timeline DiarizationTimeline,
    contested_at: Option<ContestedThreshold>,
) -> Result<(String, RediarizeOutcome<'timeline>), PipelineError> {
    let chat = crate::pipeline::parse_valid(content, name)?;
    let (rewritten, outcome) = rediarize(&chat, timeline, contested_at, &NullErrorSink)?;
    Ok((rewritten.to_chat_string(), outcome))
}

/// Re-attribute every bulleted utterance in `chat` to the diarization track
/// holding the greatest union of time across that track's turns, returning the
/// rewritten transcript and an outcome report. Headers are reconciled to the
/// set of tracks actually used.
///
/// Supply `contested_at` to have utterances whose time is meaningfully split
/// reported in [`RediarizeOutcome::contested`]. See
/// [`ContestedThreshold`].
///
/// The input `chat` is not mutated; a new model is built and validated under
/// the input's rules and name ([`ErrorFreeDocument::validate_successor`]), so
/// the result is a [`ValidChatFile`] or an error carrying its diagnostics,
/// which are also reported to `errors`.
/// Absent, rejected or repeated participant declarations return an error before
/// attribution or header reconciliation begins. The input is valid, so it
/// holds no unparsed `@ID` whose speaker references could not be reconciled.
pub fn rediarize<'timeline>(
    chat: &impl ErrorFreeDocument,
    timeline: &'timeline DiarizationTimeline,
    contested_at: Option<ContestedThreshold>,
    errors: &impl talkbank_model::ErrorSink,
) -> Result<(ValidChatFile, RediarizeOutcome<'timeline>), PipelineError> {
    let input = crate::speaker_headers::SpeakerRewriteInput::admit(
        talkbank_model::validation::DeferredTimingDocument::deferred_timing_ref(chat),
    )?;
    let (rewritten, outcome) = rediarize_admitted(input, timeline, contested_at);
    Ok((chat.validate_successor(rewritten, errors)?, outcome))
}

fn rediarize_admitted<'timeline>(
    input: crate::speaker_headers::SpeakerRewriteInput<'_>,
    timeline: &'timeline DiarizationTimeline,
    contested_at: Option<ContestedThreshold>,
) -> (ChatFile, RediarizeOutcome<'timeline>) {
    let mut outcome = RediarizeOutcome::for_timeline(timeline);
    let mut used_tracks: HashSet<SpeakerCode> = HashSet::new();
    let mut rewritten: Vec<Line> = Vec::with_capacity(input.file().lines().len());
    let mut utterance_index = 0usize;

    for line in input.error_free_lines().iter() {
        match line {
            ErrorFreeLine::Utterance(u) => {
                let index = utterance_index;
                utterance_index += 1;
                let placed = match u.terminal_timing() {
                    Ok(None) => Err(FlagReason::NoBullet),
                    Err(_) => Err(FlagReason::NonPositiveBullet),
                    Ok(Some(timing)) => {
                        TrackOwnership::of(timing, timeline).ok_or(FlagReason::NoOverlappingTurn)
                    }
                };
                let mut copied = Box::new(u.utterance().clone());
                match placed {
                    Ok(ownership) => {
                        let winner = ownership.winner();
                        used_tracks.insert(winner.clone());
                        if winner == &u.main.speaker {
                            outcome.unchanged += 1;
                        } else {
                            outcome.reassigned += 1;
                            copied.edit_tiers().main.speaker = winner.clone();
                        }
                        if contested_at.is_some_and(|at| at.contests(ownership.runner_up_share())) {
                            outcome.contested.push(ContestedUtterance {
                                utterance_index: index,
                                ownership,
                            });
                        }
                    }
                    Err(reason) => {
                        outcome.flagged.push(FlaggedUtterance {
                            utterance_index: index,
                            kept_speaker: u.main.speaker.clone(),
                            reason,
                        });
                        outcome.unchanged += 1;
                        used_tracks.insert(u.main.speaker.clone());
                    }
                }
                rewritten.push(Line::Utterance(copied));
            }
            ErrorFreeLine::Header(header) => rewritten.push(Line::Header(header.clone())),
        }
    }

    (
        ChatFile::new(reconcile_headers(rewritten, used_tracks)),
        outcome,
    )
}

#[cfg(test)]
mod tests;
