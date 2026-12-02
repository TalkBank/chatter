//! Apply a [`MappingSpec`] to a CHAT file: rewrite speaker codes,
//! drop/rename `@Participants` entries and `@ID` rows accordingly.

use talkbank_model::model::header::{EmptyHeader, Header, ParticipantEntries, ParticipantEntry};
use talkbank_model::model::{ChatFile, Line, TranscriptName};
use talkbank_model::{ErrorFreeDocument, NullErrorSink, WriteChat};

use crate::PipelineError;

use super::error::SpeakerIdError;
use super::mapping::{MappingSpec, SpeakerAssignment};
use super::mapping_admission::AdmittedMapping;

/// Apply a [`MappingSpec`] to `content`, returning the relabeled CHAT
/// text. Utterances for dropped speakers are removed; utterances for
/// renamed speakers have their main-tier speaker prefix rewritten
/// (everything else byte-stable). `@Participants` and `@ID` headers
/// reconcile per the contract in `speaker-id.md`.
///
/// The input must be a valid transcript, validated under `name`, and the
/// relabeled result is validated under the same name before it is written:
/// an invalid input or result returns its diagnostics and no text.
///
/// Speakers present in the input but absent from the mapping are
/// currently passed through unchanged. Enforcing "every input speaker
/// must be in the mapping" as an explicit-mode precondition is a
/// follow-up.
pub fn apply_mapping(
    content: &str,
    name: TranscriptName<'_>,
    mapping: &MappingSpec,
) -> Result<String, SpeakerIdError> {
    let chat = crate::pipeline::parse_valid(content, name)?;
    apply_mapping_chat(&chat, mapping)
}

/// Apply a [`MappingSpec`] to an already-parsed, valid document. Used
/// when the caller has the parsed AST in hand (e.g. reference mode,
/// which parses the donor once to feed `identify_mapping`), avoids
/// the redundant second parse that the `&str` entry point would
/// otherwise do. Absent, rejected or repeated participant declarations reject
/// before any output is built. The document is valid, so it holds no
/// unparsed `@ID` whose speaker references could not be renamed or dropped.
/// Replacement codes, roles and supplied names are admitted before rendering.
/// Retained participants must have distinct final codes, including unmapped
/// participants. Swaps and reuse of a dropped participant's code are allowed.
/// The relabeled model is validated under the input's rules and name
/// ([`ErrorFreeDocument::validate_successor`]) before it is rendered.
pub fn apply_mapping_chat(
    chat: &impl ErrorFreeDocument,
    mapping: &MappingSpec,
) -> Result<String, SpeakerIdError> {
    let input = crate::speaker_headers::SpeakerRewriteInput::admit(
        talkbank_model::validation::DeferredTimingDocument::deferred_timing_ref(chat),
    )?;
    let mapping = AdmittedMapping::admit(input, mapping)?;
    let relabeled = chat
        .validate_successor(relabel(mapping), &NullErrorSink)
        .map_err(PipelineError::from)?;
    Ok(relabeled.to_chat_string())
}

/// Build the relabeled model from an admitted mapping.
fn relabel(mapping: AdmittedMapping<'_>) -> ChatFile {
    let chat = mapping.file();
    let mut new_lines: Vec<Line> = Vec::new();

    for line in chat.lines().as_slice().iter() {
        match line {
            // A refused line has no speaker to relabel; it is kept as written.
            Line::Unreadable(_) | Line::Record(_) => new_lines.push(line.clone()),
            Line::Utterance(u) => match mapping.get(&u.main.speaker) {
                Some(SpeakerAssignment::Drop) => { /* skip */ }
                Some(SpeakerAssignment::Rename { code, .. }) => {
                    let mut cloned = u.as_ref().clone();
                    cloned.edit_tiers().main.speaker = code.clone();
                    new_lines.push(Line::Utterance(Box::new(cloned)));
                }
                None => new_lines.push(line.clone()),
            },
            Line::Header(header) => match rewrite_header(header.header(), &mapping) {
                // A rewritten header keeps its location and recovery record.
                HeaderRewrite::Keep(h) => new_lines.push(Line::Header(header.clone().rewritten(h))),
                HeaderRewrite::Drop => { /* skip */ }
            },
        }
    }

    ChatFile::new(new_lines)
}

/// Outcome of applying the mapping to a single header line.
//
// `large_enum_variant`: Header is ~256 bytes, Drop is 0. Boxing the
// Keep payload would add an allocation per header. Since this enum is
// constructed transiently inside `rewrite_header()` and consumed
// immediately by the caller, the inline-size cost is acceptable and
// the allocation cost of boxing is not worth saving 256 bytes of
// stack residency in a one-shot.
#[allow(clippy::large_enum_variant)]
enum HeaderRewrite {
    /// Replace the line with this (possibly rewritten) header.
    Keep(Header),
    /// Remove the line entirely (e.g. `@ID` row for a dropped speaker).
    Drop,
}

/// Rewrite a single header per the mapping. `@Participants` filters +
/// rewrites its entry list; participant-specific headers follow the same
/// rename/drop assignment. Every other header has an explicit preservation arm.
#[deny(clippy::wildcard_enum_match_arm)]
fn rewrite_header(header: &Header, mapping: &AdmittedMapping<'_>) -> HeaderRewrite {
    match header {
        Header::Participants { entries } => {
            let mut new_entries: Vec<ParticipantEntry> = Vec::new();
            for entry in entries.iter() {
                match mapping.get(&entry.speaker_code) {
                    Some(SpeakerAssignment::Drop) => { /* skip */ }
                    Some(SpeakerAssignment::Rename {
                        code,
                        role,
                        specific_role,
                    }) => {
                        new_entries.push(ParticipantEntry::new(
                            code.clone(),
                            specific_role.clone().or_else(|| entry.name().cloned()),
                            role.clone(),
                        ));
                    }
                    None => new_entries.push(entry.clone()),
                }
            }
            HeaderRewrite::Keep(Header::Participants {
                entries: ParticipantEntries::new(new_entries),
            })
        }
        // A blank speaker names no one to reassign, so it is kept.
        Header::ID(id) => match id
            .speaker
            .written()
            .and_then(|speaker| mapping.get(speaker))
        {
            Some(SpeakerAssignment::Drop) => HeaderRewrite::Drop,
            Some(SpeakerAssignment::Rename { code, role, .. }) => HeaderRewrite::Keep(Header::ID(
                id.clone()
                    .with_speaker(code.clone())
                    .with_role(role.clone()),
            )),
            None => HeaderRewrite::Keep(Header::ID(id.clone())),
        },
        Header::Birth {
            participant,
            spacing,
            date,
        } => rewrite_reference(participant, mapping, |participant| Header::Birth {
            participant,
            spacing: *spacing,
            date: date.clone(),
        }),
        Header::Birthplace {
            participant,
            spacing,
            place,
        } => rewrite_reference(participant, mapping, |participant| Header::Birthplace {
            participant,
            spacing: *spacing,
            place: place.clone(),
        }),
        Header::L1Of {
            participant,
            spacing,
            language,
        } => rewrite_reference(participant, mapping, |participant| Header::L1Of {
            participant,
            spacing: *spacing,
            language: language.clone(),
        }),
        // An empty participant-qualified header still names its participant,
        // which follows the same rename/drop assignment.
        Header::EmptyContent(empty) => rewrite_empty_header(header, empty, mapping),
        // Exhaustive preservation: adding a header requires reviewing whether
        // it carries a speaker reference instead of silently keeping it.
        Header::Utf8
        | Header::Begin
        | Header::End
        | Header::Languages { .. }
        | Header::UnparsedLanguages(_)
        | Header::UnparsedParticipants(_)
        | Header::UnparsedID(_)
        | Header::Date { .. }
        | Header::Comment { .. }
        | Header::Pid { .. }
        | Header::Media(_)
        | Header::Situation { .. }
        | Header::Types(_)
        | Header::NewEpisode
        | Header::TapeLocation { .. }
        | Header::BeginGem { .. }
        | Header::EndGem { .. }
        | Header::LazyGem { .. }
        | Header::Blank
        | Header::Number { .. }
        | Header::RecordingQuality { .. }
        | Header::Transcription { .. }
        | Header::Font { .. }
        | Header::Window { .. }
        | Header::ColorWords { .. }
        | Header::TimeDuration { .. }
        | Header::TimeStart { .. }
        | Header::Location { .. }
        | Header::RoomLayout { .. }
        | Header::Transcriber { .. }
        | Header::Warning { .. }
        | Header::Unknown { .. }
        | Header::Activities { .. }
        | Header::Bck { .. }
        | Header::Options { .. }
        | Header::Page { .. }
        | Header::Videos { .. }
        | Header::T { .. } => HeaderRewrite::Keep(header.clone()),
    }
}

/// Rewrite the participant an empty participant-qualified header names; an
/// empty header naming nobody is kept as written.
fn rewrite_empty_header(
    header: &Header,
    empty: &EmptyHeader,
    mapping: &AdmittedMapping<'_>,
) -> HeaderRewrite {
    match empty {
        EmptyHeader::Qualified {
            kind,
            participant,
            spacing,
            separator,
        } => rewrite_reference(participant, mapping, |participant| {
            Header::EmptyContent(EmptyHeader::Qualified {
                kind: *kind,
                participant,
                spacing: *spacing,
                separator: *separator,
            })
        }),
        EmptyHeader::Plain { .. } => HeaderRewrite::Keep(header.clone()),
    }
}

/// Apply the existing closed assignment type once to a participant reference.
/// The typed constructor preserves the header's payload while changing its owner.
fn rewrite_reference(
    participant: &talkbank_model::SpeakerCode,
    mapping: &AdmittedMapping<'_>,
    build: impl FnOnce(talkbank_model::SpeakerCode) -> Header,
) -> HeaderRewrite {
    match mapping.get(participant) {
        Some(SpeakerAssignment::Drop) => HeaderRewrite::Drop,
        Some(SpeakerAssignment::Rename { code, .. }) => HeaderRewrite::Keep(build(code.clone())),
        None => HeaderRewrite::Keep(build(participant.clone())),
    }
}

#[cfg(test)]
mod tests {
    use talkbank_model::{ParticipantName, ParticipantRole, SpeakerCode};

    use super::*;

    const FIX_TWO_DONOR_SPEAKERS: &str = "@UTF8
@Begin
@Languages:\teng
@Participants:\tPAR0 Adult, PAR1 Adult
@ID:\teng|corpus|PAR0|||||Adult|||
@ID:\teng|corpus|PAR1|||||Adult|||
@Media:\tspecific-role, audio
*PAR0:\thello there . \u{15}0_1000\u{15}
*PAR1:\thi yourself . \u{15}1000_2000\u{15}
@End
";

    /// `Rename` with `specific_role: Some(...)` must use it as the
    /// `@Participants` name/specific-role field, overriding whatever the
    /// donor's original entry carried (nothing, here).
    /// Guards: Distinct role labels become the corresponding participant names after rename.
    /// Kind: policy
    /// Not a type: MappingSpec uses the closed SpeakerAssignment domain and rename admission
    ///   rejects invalid codes. The transform parses/adjudicates the input before mutating the
    ///   model; role/name preservation remains a semantic policy. The supplied two-speaker
    ///   transcript must emit the First_Investigator and Second_Investigator names beside their own
    ///   INV1/INV2 codes.
    /// State: none
    /// Concurrency: none
    #[test]
    fn rename_with_specific_role_sets_participant_name() {
        let mut mapping = MappingSpec::new();
        mapping.insert(
            SpeakerCode::new("PAR0"),
            SpeakerAssignment::Rename {
                code: SpeakerCode::new("INV1"),
                role: ParticipantRole::new("Investigator"),
                specific_role: Some(ParticipantName::new("First_Investigator").expect("one word")),
            },
        );
        mapping.insert(
            SpeakerCode::new("PAR1"),
            SpeakerAssignment::Rename {
                code: SpeakerCode::new("INV2"),
                role: ParticipantRole::new("Investigator"),
                specific_role: Some(ParticipantName::new("Second_Investigator").expect("one word")),
            },
        );
        let result = apply_mapping(
            FIX_TWO_DONOR_SPEAKERS,
            talkbank_model::model::TranscriptName::Anonymous,
            &mapping,
        )
        .expect("apply_mapping should succeed");

        assert!(
            result.contains("INV1 First_Investigator Investigator"),
            "expected INV1's @Participants entry to carry the specific-role label.\n{result}"
        );
        assert!(
            result.contains("INV2 Second_Investigator Investigator"),
            "expected INV2's @Participants entry to carry the specific-role label.\n{result}"
        );
    }

    /// `Rename` with `specific_role: None` must fall back to the donor's
    /// original `@Participants` name field (today, `None`), matching the
    /// pre-existing single-role behavior exactly.
    /// Guards: A rename without a specific-role label follows the plain-role preservation rule.
    /// Kind: policy
    /// Not a type: MappingSpec uses the closed SpeakerAssignment domain and rename admission
    ///   rejects invalid codes. The transform parses/adjudicates the input before mutating the
    ///   model; role/name preservation remains a semantic policy. The supplied PAR0 rename and PAR1
    ///   drop must emit INV Investigator without fabricating an INV_ name.
    /// State: none
    /// Concurrency: none
    #[test]
    fn rename_without_specific_role_preserves_donor_name() {
        let mut mapping = MappingSpec::new();
        mapping.insert(
            SpeakerCode::new("PAR0"),
            SpeakerAssignment::Rename {
                code: SpeakerCode::new("INV"),
                role: ParticipantRole::new("Investigator"),
                specific_role: None,
            },
        );
        mapping.insert(SpeakerCode::new("PAR1"), SpeakerAssignment::Drop);
        let result = apply_mapping(
            FIX_TWO_DONOR_SPEAKERS,
            talkbank_model::model::TranscriptName::Anonymous,
            &mapping,
        )
        .expect("apply_mapping should succeed");

        assert!(
            result.contains("INV Investigator") && !result.contains("INV_"),
            "expected plain 'INV Investigator' with no specific-role label.\n{result}"
        );
    }
}
