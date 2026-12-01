use std::path::Path;

use talkbank_model::model::{
    Header, IDHeader, LanguageCodes, Line, MediaFilename, MediaHeader, MediaType,
    ParticipantEntries, ParticipantEntry, ParticipantRole, SpeakerCode,
};

use super::parser::BuildChatContext;
use super::{BuildChatError, TranscriptDescription};

pub(super) fn build_header_lines(context: &BuildChatContext<'_>) -> Vec<Line> {
    let desc = context.description();
    let participant_entries = build_participant_entries(desc);
    let id_headers = build_id_headers(context);
    let mut lines: Vec<Line> = vec![Line::header(
        talkbank_model::Location::Unlocated,
        Header::Utf8,
    )];

    // `@PID` (persistent handle) sits between `@UTF8` and `@Begin` (published
    // order). Optional: emitted only when a PID is supplied (preserved, never
    // minted).
    if let Some(pid) = &desc.pid {
        lines.push(Line::header(
            talkbank_model::Location::Unlocated,
            Header::Pid { pid: pid.clone() },
        ));
    }

    lines.extend([
        Line::header(talkbank_model::Location::Unlocated, Header::Begin),
        Line::header(
            talkbank_model::Location::Unlocated,
            Header::Languages {
                codes: LanguageCodes::new(context.langs().cloned().collect()),
            },
        ),
        Line::header(
            talkbank_model::Location::Unlocated,
            Header::Participants {
                entries: ParticipantEntries::new(participant_entries),
            },
        ),
    ]);

    // `@Options` sits between `@Participants` and the `@ID` block (published
    // MICASE order). Optional: emitted only when the caller supplies flags.
    if let Some(options) = &desc.options {
        lines.push(Line::header(
            talkbank_model::Location::Unlocated,
            Header::Options {
                options: options.clone(),
            },
        ));
    }

    for id in id_headers {
        lines.push(Line::header(
            talkbank_model::Location::Unlocated,
            Header::ID(id),
        ));
    }

    // `@L1 of` is a constant participant header and must immediately follow the
    // `@ID` block (before `@Media`). Emitted only for participants that carry a
    // first language.
    for participant in &desc.participants {
        if let Some(language) = &participant.l1_language {
            lines.push(Line::header(
                talkbank_model::Location::Unlocated,
                Header::L1Of {
                    participant: SpeakerCode::new(participant.id.as_str()),
                    spacing: talkbank_model::model::ParticipantSpacing::Separated,
                    language: language.clone(),
                },
            ));
        }
    }

    if let Some(media_header) = context.media_header() {
        lines.push(Line::header(
            talkbank_model::Location::Unlocated,
            Header::Media(media_header.clone()),
        ));
    }

    // Changeable headers follow `@Media`, in published MICASE order:
    // `@Date` then `@Situation`. Each is optional.
    if let Some(date) = &desc.date {
        lines.push(Line::header(
            talkbank_model::Location::Unlocated,
            Header::Date { date: date.clone() },
        ));
    }
    if let Some(situation) = &desc.situation {
        lines.push(Line::header(
            talkbank_model::Location::Unlocated,
            Header::Situation {
                text: situation.clone(),
            },
        ));
    }

    if let Some(transcriber) = &desc.transcriber {
        lines.push(Line::header(
            talkbank_model::Location::Unlocated,
            Header::Transcriber {
                transcriber: transcriber.clone(),
            },
        ));
    }

    // `@Comment` lines close the header block (e.g. speaker usage restrictions,
    // preserved provenance).
    for comment in &desc.comments {
        lines.push(Line::header(
            talkbank_model::Location::Unlocated,
            Header::Comment {
                content: comment.clone(),
            },
        ));
    }

    lines
}

fn build_participant_entries(desc: &TranscriptDescription) -> Vec<ParticipantEntry> {
    desc.participants
        .iter()
        .map(|participant| {
            ParticipantEntry::new(
                SpeakerCode::new(participant.id.as_str()),
                participant.name.clone(),
                ParticipantRole::new(participant.role.as_str()),
            )
        })
        .collect()
}

fn build_id_headers(context: &BuildChatContext<'_>) -> Vec<IDHeader> {
    let desc = context.description();
    let lang_code = context.primary_lang();

    desc.participants
        .iter()
        .map(|participant| {
            // No `corpus_name` placeholder: a plausible-looking invented value
            // reaching a published `@ID` header is worse than a refusal.
            let corpus = participant.corpus.as_str();
            let mut header = IDHeader::new(
                lang_code.clone(),
                participant.id.as_str(),
                participant.role.as_str(),
            )
            .with_corpus(corpus);
            // Wire every demographic the caller supplied. A `None` field stays
            // an empty `@ID` slot; the previous version wired none of these, so
            // parsed demographics were silently dropped from every `@ID`.
            if let Some(age) = &participant.age {
                header = header.with_age(age.clone());
            }
            if let Some(sex) = &participant.sex {
                header = header.with_sex(sex.clone());
            }
            if let Some(group) = &participant.group {
                header = header.with_group(group.clone());
            }
            if let Some(ses) = &participant.ses {
                header = header.with_ses(ses.clone());
            }
            if let Some(education) = &participant.education {
                header = header.with_education(education.clone());
            }
            if let Some(custom) = &participant.custom {
                header = header.with_custom_field(custom.clone());
            }
            header
        })
        .collect()
}

/// Builds the `@Media` header, if the description names any media.
///
/// Fallible because the media name is EXTERNAL input (a caller hands over a
/// path or a stem it got from somewhere else), and `@Media` cannot represent
/// every string: the comma is its delimiter. Rejecting here is the whole
/// point, since the alternative is a transcript whose own header reads back
/// as a different filename than the one supplied.
pub(super) fn admit_media_header(
    desc: &TranscriptDescription,
) -> Result<Option<MediaHeader>, BuildChatError> {
    let Some(media_name) = desc.media_name.as_ref() else {
        return Ok(None);
    };
    let media_type = match desc.media_type.as_deref().map(MediaType::try_new) {
        None => MediaType::Audio,
        Some(Err(blank)) => {
            return Err(BuildChatError::Build(format!("@Media type: {blank}")));
        }
        Some(Ok(MediaType::Unsupported(value))) => {
            return Err(BuildChatError::Build(format!(
                "unsupported @Media type {value:?}"
            )));
        }
        Some(Ok(kind @ (MediaType::Audio | MediaType::Video))) => kind,
    };

    let filename = admit_media_name(media_name)?;
    let mut header = MediaHeader::new(filename, media_type);
    if let Some(status) = &desc.media_status {
        header = header.with_status(status.clone());
    }
    Ok(Some(header))
}

/// Preserve admitted remote references; only local inputs use filesystem stems.
/// Admit the complete spelling before path reduction, so discarded components
/// cannot hide malformed input. The reduced local stem is admitted again.
fn admit_media_name(raw: &str) -> Result<MediaFilename, BuildChatError> {
    let filename = MediaFilename::parse(raw)?;
    if filename.is_remote_url() {
        return Ok(filename);
    }

    let candidate = Path::new(filename.as_str());
    let normalized = candidate
        .file_stem()
        .filter(|stem| !stem.is_empty())
        .or_else(|| candidate.file_name())
        .filter(|name| !name.is_empty())
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| raw.to_string());
    Ok(MediaFilename::parse(&normalized)?)
}
