use talkbank_model::model::{
    Header, IDHeader, LanguageCodes, Line, ParticipantEntries, ParticipantEntry,
};

use super::TranscriptDescription;
use super::parser::BuildChatContext;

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
                codes: LanguageCodes::new(context.declaration().to_vec()),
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
    // order). Optional: emitted only when the caller supplies flags.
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
                    participant: participant.id.as_code().clone(),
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

    // Changeable headers follow `@Media`, in published order:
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

    // `@Comment` lines that close the header block (speaker usage
    // restrictions, preserved provenance) are the body's leading comments:
    // `BodyItem::Comment` before the first utterance writes exactly there.
    lines
}

fn build_participant_entries(desc: &TranscriptDescription) -> Vec<ParticipantEntry> {
    desc.participants
        .iter()
        .map(|participant| {
            ParticipantEntry::new(
                participant.id.as_code().clone(),
                participant.name.clone(),
                participant.role.into(),
            )
        })
        .collect()
}

fn build_id_headers(context: &BuildChatContext<'_>) -> Vec<IDHeader> {
    let desc = context.description();
    let lang_code = context.declaration().primary();

    desc.participants
        .iter()
        .map(|participant| {
            // No `corpus_name` placeholder: a plausible-looking invented value
            // reaching a published `@ID` header is worse than a refusal.
            let corpus = participant.corpus.as_str();
            let mut header = IDHeader::new(
                lang_code.clone(),
                participant.id.as_code().clone(),
                participant.role,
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
