//! Reconcile speech ownership and the already admitted participant declarations.

use std::collections::{HashMap, HashSet};

use talkbank_model::SpeakerCode;
use talkbank_model::model::{ChatFile, ParticipantEntry};

use super::{MergeError, SourceBoundDonorSelection, ordered::Placement};
use crate::speaker_headers::SpeakerRewriteInput;

enum RetainedSpeech {
    None,
    Untimed,
    WithBullet,
}

/// Entries to insert and declarations whose reference metadata already wins.
/// The latter borrow the actual donor codes so opening ID selection applies
/// the same reconciliation without rediscovering any participant.
pub(super) struct ParticipantAdditions<'donor> {
    opening_source: &'donor ChatFile,
    retain: &'donor [SpeakerCode],
    inserted: Vec<ParticipantEntry>,
    deduped: HashSet<&'donor SpeakerCode>,
}

impl<'donor> ParticipantAdditions<'donor> {
    pub(super) fn admit(
        reference: &SpeakerRewriteInput<'_>,
        donor: &SpeakerRewriteInput<'donor>,
        retain: &'donor [SpeakerCode],
        placement: Placement,
        selection: Option<&SourceBoundDonorSelection<'donor>>,
    ) -> Result<Self, MergeError> {
        let mut reference_speakers = HashSet::new();
        let mut retained = RetainedSpeech::None;
        for row in reference.file().utterances() {
            reference_speakers.insert(&row.main.speaker);
            if retain.contains(&row.main.speaker) {
                retained = match (retained, row.main.content.bullet.as_ref()) {
                    (RetainedSpeech::WithBullet, _) | (_, Some(_)) => RetainedSpeech::WithBullet,
                    (_, None) => RetainedSpeech::Untimed,
                };
            }
        }
        match (retained, placement) {
            // A selected donor can supply the only speech for a header-only reference.
            (RetainedSpeech::None, _)
                if selection.is_some() && retain.is_empty() && reference_speakers.is_empty() => {}
            (RetainedSpeech::None, _) => {
                return Err(MergeError::RetainSpeakersMissing {
                    retain: retain.to_vec(),
                });
            }
            (RetainedSpeech::Untimed, Placement::Timed) => {
                return Err(MergeError::NoTimelineInFile1);
            }
            (RetainedSpeech::Untimed, Placement::SourceOrder) | (RetainedSpeech::WithBullet, _) => {
            }
        }

        // Preserve the first conflict in donor document order.
        if let Some(speaker) = donor
            .file()
            .utterances()
            .map(|row| &row.main.speaker)
            .find(|speaker| !retain.contains(speaker) && reference_speakers.contains(*speaker))
        {
            return Err(MergeError::AmbiguousSpeaker {
                speaker: speaker.clone(),
            });
        }

        let reference_entries: HashMap<_, _> = reference
            .participants()
            .iter()
            .map(|entry| (&entry.speaker_code, entry))
            .collect();
        let mut inserted = Vec::new();
        let mut deduped = HashSet::new();
        for entry in donor
            .participants()
            .iter()
            .filter(|entry| !retain.contains(&entry.speaker_code))
        {
            let code = &entry.speaker_code;
            if let Some(existing) = reference_entries.get(code) {
                let required_role = |entry: &ParticipantEntry| MergeError::MissingParticipantRole {
                    speaker: entry.speaker_code.clone(),
                };
                let reference_role = existing.role().ok_or_else(|| required_role(existing))?;
                let donor_role = entry.role().ok_or_else(|| required_role(entry))?;
                // A name can conflict only when both entries supply one.
                let names_match = existing
                    .name()
                    .zip(entry.name())
                    .is_none_or(|(a, b)| a == b);
                if reference_speakers.contains(code) || reference_role != donor_role || !names_match
                {
                    return Err(MergeError::ParticipantAlreadyDeclared {
                        speaker: code.clone(),
                        file1_role: reference_role.clone(),
                        donor_role: donor_role.clone(),
                    });
                }
                deduped.insert(code);
            } else {
                inserted.push(entry.clone());
            }
        }
        Ok(Self {
            opening_source: selection
                .map_or_else(|| donor.file(), SourceBoundDonorSelection::original),
            retain,
            inserted,
            deduped,
        })
    }

    pub(super) fn opening_source(&self) -> &'donor ChatFile {
        self.opening_source
    }

    pub(super) fn copy_id(&self, speaker: &SpeakerCode) -> bool {
        !self.retain.contains(speaker) && !self.deduped.contains(speaker)
    }

    pub(super) fn into_inserted(self) -> Vec<ParticipantEntry> {
        self.inserted
    }
}
