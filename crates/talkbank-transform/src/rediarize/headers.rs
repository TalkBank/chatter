//! Participant and ID declaration updates after utterance attribution.

use std::collections::HashSet;

use talkbank_model::model::header::{Header, ParticipantEntries, ParticipantEntry};
use talkbank_model::model::{Line, SpeakerCode};

/// Reconcile declarations using the speakers actually present after rewrite.
/// A transcript without utterances retains its existing declarations.
pub(super) fn reconcile_headers(lines: Vec<Line>, used_tracks: HashSet<SpeakerCode>) -> Vec<Line> {
    match NonEmptyTracks::admit(used_tracks) {
        Some(tracks) => rebuild_declarations(lines, &tracks),
        None => lines,
    }
}

/// Attribution evidence required before declarations may be pruned.
struct NonEmptyTracks(HashSet<SpeakerCode>);

impl NonEmptyTracks {
    fn admit(tracks: HashSet<SpeakerCode>) -> Option<Self> {
        if tracks.is_empty() {
            None
        } else {
            Some(Self(tracks))
        }
    }
}

/// Rebuild declarations for the admitted nonempty track population. Existing
/// used entries survive; new tracks copy a template, and unused tracks drop.
fn rebuild_declarations(
    lines: Vec<Line>,
    NonEmptyTracks(used_tracks): &NonEmptyTracks,
) -> Vec<Line> {
    let mut participant_details = None;
    let mut template_id = None;
    for line in &lines {
        let Line::Header(header) = line else {
            continue;
        };
        if participant_details.is_none()
            && let Header::Participants { entries } = header.as_ref()
        {
            participant_details = entries.first().map(|entry| entry.details.clone());
        }
        if template_id.is_none()
            && let Header::ID(id) = header.as_ref()
        {
            template_id = Some(id.clone());
        }
        if participant_details.is_some() && template_id.is_some() {
            break;
        }
    }

    let mut declared_ids: HashSet<SpeakerCode> = HashSet::new();
    let mut result: Vec<Line> = Vec::with_capacity(lines.len());
    let mut after_declarations = None;
    let mut first_utterance = None;

    for mut line in lines {
        match &mut line {
            Line::Unreadable(_) | Line::Record(_) => {}
            Line::Header(header) => {
                if let Header::Participants { entries } = header.header_mut() {
                    let mut kept = entries.take();
                    let mut present = HashSet::new();
                    kept.retain(|entry| {
                        let Some(track) = used_tracks.get(&entry.speaker_code) else {
                            return false;
                        };
                        present.insert(track);
                        true
                    });
                    if let Some(details) = &participant_details {
                        kept.extend(
                            used_tracks
                                .iter()
                                .filter(|track| !present.contains(*track))
                                .map(|track| ParticipantEntry {
                                    speaker_code: track.clone(),
                                    details: details.clone(),
                                }),
                        );
                    }
                    kept.sort_by(|a, b| a.speaker_code.as_str().cmp(b.speaker_code.as_str()));
                    *entries = ParticipantEntries::new(kept);
                    after_declarations = Some(result.len() + 1);
                } else if let Header::ID(id) = header.header() {
                    // Blank and unused speakers have no matching track.
                    let Some(speaker) = id
                        .speaker
                        .written()
                        .filter(|code| used_tracks.contains(*code))
                    else {
                        continue;
                    };
                    declared_ids.insert(speaker.clone());
                    after_declarations = Some(result.len() + 1);
                }
            }
            Line::Utterance(_) => {
                first_utterance.get_or_insert(result.len());
            }
        }
        result.push(line);
    }

    // Insert @ID rows for used tracks that had none, cloned from a
    // template. They must land WITH the header block (after the last
    // surviving @ID row, or after @Participants when every original
    // @ID was dropped), never appended at end-of-file: an appended row
    // lands after @End and makes the output invalid CHAT (E501; caught
    // on the first real corpus file, 2026-07-08).
    if let Some(tpl) = template_id {
        let mut ordered: Vec<&SpeakerCode> = used_tracks.iter().collect();
        ordered.sort_by(|a, b| a.as_str().cmp(b.as_str()));
        let new_rows: Vec<Line> = ordered
            .into_iter()
            .filter(|track| !declared_ids.contains(*track))
            .map(|track| {
                let new_id = tpl.clone().with_speaker(track.clone());
                Line::header(talkbank_model::Location::Unlocated, Header::ID(new_id))
            })
            .collect();
        if !new_rows.is_empty() {
            let insert_at = after_declarations
                .or(first_utterance)
                .unwrap_or(result.len());
            result.splice(insert_at..insert_at, new_rows);
        }
    }

    result
}
