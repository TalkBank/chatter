//! Builder wire contracts from canonical parsed reference descriptions.
#![allow(clippy::expect_used, clippy::panic)]

use talkbank_model::ReadChatFile as _;
use talkbank_model::model::{Header, Line, NonEmptyVec, SemanticEq};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::{chat_corpus::ChatCorpus, test_error::strict_parse};
use talkbank_transform::build_chat::{
    BuildChatError, ParticipantDesc, StatedCorpus, TranscriptDescription, UtteranceDesc, build_chat,
};

/// A selected source and actual output row must exist before coverage is held.
struct CommentWitness<'source> {
    source: &'source talkbank_parser_tests::chat_corpus::ChatFixture,
    row: Box<talkbank_model::Utterance>,
    expected: talkbank_model::ComTier,
}
impl CommentWitness<'_> {
    fn verify(self) {
        assert!(
            self.row.dependent_tiers.iter().any(|entry| matches!(
                &entry.tier, talkbank_model::DependentTier::Com(actual) if actual == &self.expected
            )),
            "{}: built comment owner",
            self.source.path().display()
        );
    }
}
struct LanguageWitness<'source> {
    source: &'source talkbank_parser_tests::chat_corpus::ChatFixture,
    actual: talkbank_model::MainTier,
    expected: &'source talkbank_model::MainTier,
}
impl LanguageWitness<'_> {
    fn verify(self) {
        assert!(
            self.actual.semantic_eq(self.expected),
            "{}: structured language override",
            self.source.path().display()
        );
    }
}
fn take_row(file: talkbank_model::ChatFile, index: usize) -> Box<talkbank_model::Utterance> {
    file.lines()
        .iter()
        .cloned()
        .filter_map(|line| match line {
            Line::Record(record) => panic!("a test fixture holds a file record: {record:?}"),
            Line::Unreadable(line) => {
                panic!(
                    "a test fixture holds an unreadable line: {:?}",
                    line.bytes()
                )
            }
            Line::Utterance(row) => Some(row),
            Line::Header(_) => None,
        })
        .nth(index)
        .expect("the actual built row belongs to the selected source position")
}

/// Participant-list consumers must distinguish absent demographics from actual
/// values; the convenience view must not substitute transcript defaults.
/// Guards: participant views preserve stated demographics and genuine absence.
/// Kind: policy
/// Not a type: Participant admission establishes declaration structure, while the actual supplied age and sex fields determine whether each demographic observation is known or absent.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn reference_participant_views_preserve_known_and_absent_demographics() {
    use talkbank_model::model::Sex;
    use talkbank_parser_tests::repo_paths::workspace_root;

    let parser = TreeSitterParser::new().expect("parser");
    let source = std::fs::read_to_string(
        workspace_root().join("corpus/reference/core/headers-speaker-info.cha"),
    )
    .expect("speaker metadata reference");
    let file = strict_parse(parser.parse_chat_file(&source)).expect("reference parses");
    for (code, age, sex, birth) in [
        ("CHI", Some("1;08.02"), Some(Sex::Female), true),
        ("MOT", None, Some(Sex::Female), true),
        ("F_A_T", None, None, false),
    ] {
        let participant = file.get_participant(code).expect("joined participant");
        assert_eq!(participant.speaker_code(), code);
        assert_eq!(participant.age(), age);
        assert_eq!(participant.sex(), sex.as_ref());
        assert_eq!(participant.has_birth_date(), birth);
        assert_eq!(participant.corpus(), Some("corpus"));
        assert_eq!(
            participant
                .languages()
                .iter()
                .map(|code| code.as_str())
                .collect::<Vec<_>>(),
            ["eng", "ara"],
        );
        let snapshot = participant.to_owned_participant();
        let decoded: talkbank_model::model::Participant =
            serde_json::from_str(&serde_json::to_string(&snapshot).expect("snapshot wire"))
                .expect("snapshot readback");
        for owned in [&snapshot, &decoded] {
            assert_eq!(owned.speaker_code(), code);
            assert_eq!(owned.age(), age);
            assert_eq!(owned.sex(), sex.as_ref());
            assert_eq!(owned.has_birth_date(), birth);
            assert_eq!(owned.corpus(), Some("corpus"));
            assert_eq!(
                owned
                    .languages()
                    .iter()
                    .map(|code| code.as_str())
                    .collect::<Vec<_>>(),
                ["eng", "ara"],
            );
        }
    }
    assert!(file.get_participant("UNK").is_none());

    // A syntactically structured ID can still lack its corpus. A readable
    // participant view is not a certificate that validation succeeded.
    let source = std::fs::read_to_string(workspace_root().join("spec/rules/E514/empty-corpus.cha"))
        .expect("empty-corpus specification");
    let file = strict_parse(parser.parse_chat_file(&source)).expect("ID syntax parses");
    let participant = file.get_participant("CHI").expect("ID join retained");
    assert_eq!(participant.corpus(), None);
    assert_eq!(participant.age(), None);
    assert_eq!(participant.sex(), None);
    assert!(!participant.has_birth_date());
    let snapshot = participant.to_owned_participant();
    let decoded: talkbank_model::model::Participant =
        serde_json::from_str(&serde_json::to_string(&snapshot).expect("recovery snapshot wire"))
            .expect("recovery snapshot readback");
    for owned in [&snapshot, &decoded] {
        assert_eq!(owned.speaker_code(), "CHI");
        assert_eq!(owned.corpus(), None);
        assert_eq!(owned.age(), None);
        assert_eq!(owned.sex(), None);
        assert!(!owned.has_birth_date());
    }
    let file = file.align().observe_validation(
        talkbank_model::RuleSelection::new(),
        &talkbank_model::NullErrorSink,
        talkbank_model::model::TranscriptName::Anonymous,
    );
    assert!(
        file.validation_diagnostics()
            .iter()
            .any(|error| error.code.to_string() == "E514")
    );
}

// Test state spec-registry-inputs: immutable authored specification reference or registry input
// supplies exact bytes. Native parser state real serde buffers schema validators and candidate raw
// edits are owned locally. Source reads are read-only. No external process network clock or
// mutable environment is needed.

// Test concurrency spec-registry-inputs-isolation: inputs are immutable. Each test owns parser
// instances mutable raw candidates captures and observations. Canonical shared fixture admission
// retains its existing OnceLock isolation when used.

/// Guards: Raw builder descriptions preserve all representable reference demographics speech and
///   explicit field decisions
/// Kind: transcript
/// Not a type: TranscriptDescription carries required nonempty languages and participant
///   descriptions with stated corpus admission. Raw text media and timing remain builder input
///   boundaries. CommentWitness and LanguageWitness retain actual produced rows the original
///   immutable fixture and their expected source payload until consuming comparison. No boolean
///   alone can declare those observations complete. Missing timing endpoints use distinct closed
///   variants.  Actual source-derived descriptions exercise builder text admission per-ID
///   primary-language policy complete timing half-timing refusal comment ownership language
///   override and local/remote media normalization. Each raw text field still requires actual
///   boundary parsing. Source-derived typed model input cannot replace this public wire-input
///   contract.
/// State: [spec-registry-inputs]
/// Concurrency: [spec-registry-inputs-isolation]
#[test]
fn reference_descriptions_preserve_main_tiers_and_participant_demographics() {
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("reference corpus");
    let unsupported_input =
        talkbank_parser_tests::repo_paths::spec_example("rules/E535/unsupported-media-type.cha");
    let unsupported =
        strict_parse(parser.parse_chat_file(&unsupported_input)).expect("E535 parses");
    let unsupported_type = unsupported
        .media_header()
        .map(|media| media.media_type.clone())
        .expect("E535 media declaration");
    assert!(matches!(
        unsupported_type,
        talkbank_model::model::MediaType::Unsupported(_)
    ));
    let mut built_count = 0;
    let mut construction_failures = Vec::new();
    let mut timing_witnesses = 0;
    let mut media_witnesses = 0;
    let mut comment_witness = None;
    let mut language_witness = None;
    for fixture in corpus.fixtures() {
        let source = fixture
            .parsed_tree_sitter(&parser)
            .expect("reference parses");
        // This is an explicit projection into the builder's input vocabulary,
        // not a claim that it can reconstruct every header/dependent tier.
        // The two lists a description cannot exist without come first.
        let mut langs = Vec::new();
        let mut participants = Vec::new();
        let mut original_ids = Vec::new();
        for header in source.headers() {
            if let Header::Languages { codes } = header {
                langs = codes.iter().cloned().collect();
            } else if let Header::ID(id) = header {
                let mut participant = ParticipantDesc::new(
                    id.speaker.as_written(),
                    id.role.as_written(),
                    StatedCorpus::new(id.corpus.as_written())
                        .expect("reference @ID names a corpus"),
                );
                if let Some(age) = &id.age {
                    participant = participant.with_age(age.clone());
                }
                if let Some(sex) = &id.sex {
                    participant = participant.with_sex(sex.clone());
                }
                if let Some(group) = &id.group {
                    participant = participant.with_group(group.clone());
                }
                if let Some(ses) = &id.ses {
                    participant = participant.with_ses(ses.clone());
                }
                if let Some(education) = &id.education {
                    participant = participant.with_education(education.clone());
                }
                if let Some(custom) = &id.custom_field {
                    participant = participant.with_custom(custom.clone());
                }
                participants.push(participant);
                original_ids.push(id);
            }
        }
        // Move each participant through its consuming builder methods. No
        // placeholder or cloned participant is needed to move out of a borrow.
        let participants: Vec<_> = participants
            .into_iter()
            .map(|mut participant| {
                for header in source.headers() {
                    if let Header::Participants { entries } = header {
                        if let Some(entry) = entries
                            .iter()
                            .find(|entry| entry.speaker_code.as_str() == participant.id)
                            && let Some(name) = entry.name()
                        {
                            participant = participant.with_name(name.clone());
                        }
                    } else if let Header::L1Of {
                        participant: code,
                        language,
                        ..
                    } = header
                        && code.as_str() == participant.id
                    {
                        participant = participant.with_l1_language(language.clone());
                    }
                }
                participant
            })
            .collect();
        let mut desc = TranscriptDescription {
            langs: NonEmptyVec::try_from(langs).expect("reference declares @Languages"),
            participants: NonEmptyVec::try_from(participants).expect("reference declares @ID"),
            media_name: None,
            media_type: None,
            pid: None,
            media_status: None,
            date: None,
            situation: None,
            options: None,
            transcriber: None,
            comments: Vec::new(),
            utterances: Vec::new(),
        };
        for header in source.headers() {
            if let Header::Pid { pid } = header {
                desc.pid = Some(pid.clone());
            } else if let Header::Options { options } = header {
                desc.options = Some(options.clone());
            } else if let Header::Date { date } = header {
                desc.date = Some(date.clone());
            } else if let Header::Situation { text } = header {
                desc.situation = Some(text.clone());
            } else if let Header::Transcriber { transcriber } = header {
                desc.transcriber = Some(transcriber.clone());
            } else if let Header::Media(media) = header {
                desc.media_name = Some(media.filename.as_str().to_owned());
                desc.media_type = Some(media.media_type.as_str().to_owned());
                desc.media_status = media.status.clone();
            }
        }
        // Test the builder's documented text boundary with serialized main-tier
        // content. No semantic facts are re-derived from those bytes.
        desc.utterances = source
            .utterances()
            .map(|u| UtteranceDesc {
                speaker: u.main.speaker.as_str().to_owned(),
                text: u.main.content.to_content_string(),
                comment: None,
                start_ms: None,
                end_ms: None,
                lang: None,
            })
            .collect();
        let built = match build_chat(&desc) {
            Ok(built) => built,
            Err(error) => {
                construction_failures.push(format!("{}: {error}", fixture.path().display()));
                continue;
            }
        };
        if comment_witness.is_none() {
            let observed_comment =
                source
                    .utterances()
                    .enumerate()
                    .find_map(|(index, utterance)| {
                        utterance.dependent_tiers.iter().find_map(|entry| {
                            let talkbank_model::model::DependentTier::Com(comment) = &entry.tier
                            else {
                                return None;
                            };
                            Some((index, comment.clone()))
                        })
                    });
            if let Some((index, comment)) = observed_comment {
                let mut commented = desc.clone();
                commented.utterances[index].comment = Some(comment.clone());
                let with_comment = build_chat(&commented).expect("reference row comment");
                commented.utterances[index].text.clear();
                assert!(
                    matches!(build_chat(&commented), Err(BuildChatError::Build(_))),
                    "an orphan row comment must not disappear with empty speech"
                );
                commented.utterances[index].comment = None;
                let omitted = build_chat(&commented).expect("empty row without attached evidence");
                let remaining: Vec<_> = omitted.utterances().collect();
                let expected: Vec<_> = built
                    .utterances()
                    .enumerate()
                    .filter_map(|(i, row)| (i != index).then_some(row))
                    .collect();
                assert_eq!(remaining.len(), expected.len());
                for (actual, expected) in remaining.iter().zip(expected) {
                    assert!(
                        actual.semantic_eq(expected),
                        "surviving rows retain order and payload"
                    );
                }
                comment_witness = Some(CommentWitness {
                    source: fixture,
                    row: take_row(with_comment, index),
                    expected: comment,
                });
            }
        }
        if language_witness.is_none() {
            let observed = source.utterances().enumerate().find(|(_, utterance)| {
                utterance
                    .main
                    .content
                    .language_code
                    .as_ref()
                    .is_some_and(|precode| precode.code.as_str() != desc.langs.first().as_str())
            });
            if let Some((index, original)) = observed {
                let mut overridden = desc.clone();
                let mut payload = original.main.content.clone();
                let code = payload.language_code.take().expect("observed override");
                overridden.utterances[index].text = payload.to_content_string();
                overridden.utterances[index].lang = Some(code.code.as_str().to_owned());
                let result =
                    build_chat(&overridden).expect("source language through structured input");

                let mut primary = desc.clone();
                primary.utterances[index].lang = Some(desc.langs.first().as_str().to_owned());
                let unchanged = build_chat(&primary).expect("primary language is no override");
                assert!(unchanged.semantic_eq(&built));

                overridden.utterances[index].lang = Some(String::new());
                assert!(
                    matches!(build_chat(&overridden), Err(BuildChatError::Build(_))),
                    "empty explicit override must be refused, not replaced by a default"
                );
                language_witness = Some(LanguageWitness {
                    source: fixture,
                    actual: take_row(result, index).into_tiers().main,
                    expected: &original.main,
                });
            }
        }
        if desc.media_name.is_some() {
            fn media_header(
                file: &talkbank_model::model::ChatFile,
            ) -> &talkbank_model::MediaHeader {
                file.media_header().expect("built media")
            }
            assert_eq!(
                media_header(&built).media_type.as_str(),
                desc.media_type.as_deref().expect("source media type")
            );
            let original_media = media_header(source);
            if !original_media.filename.is_remote_url() {
                let mut local = desc.clone();
                local.media_name =
                    Some(format!("recordings/{}.wav", media_header(&built).filename));
                assert_eq!(
                    media_header(&build_chat(&local).expect("valid directory control")).filename,
                    media_header(&built).filename,
                );
                for directory in ["bad,dir", "bad\ndir", "bad\rdir", "bad\"dir", " leading"] {
                    local.media_name = Some(format!("{directory}/{}.wav", original_media.filename));
                    assert!(
                        build_chat(&local).is_err(),
                        "discarded malformed directory: {directory:?}"
                    );
                }
            }
            if original_media.filename.is_remote_url()
                && media_header(&built).filename != original_media.filename
            {
                construction_failures.push(format!(
                    "{}: remote URL changed from {:?} to {:?}",
                    fixture.path().display(),
                    original_media.filename,
                    media_header(&built).filename,
                ));
            }
            let mut implicit = desc.clone();
            implicit.media_type = None;
            assert_eq!(
                media_header(&build_chat(&implicit).expect("documented absent-type default"))
                    .media_type,
                talkbank_model::model::MediaType::Audio
            );
            let mut invalid = desc.clone();
            invalid.media_type = Some(unsupported_type.as_str().to_owned());
            assert!(
                matches!(build_chat(&invalid), Err(BuildChatError::Build(_))),
                "unsupported authored type must not silently become audio"
            );
            media_witnesses += 1;
        }
        assert_eq!(built.utterances().count(), source.utterances().count());
        for (built, original) in built.utterances().zip(source.utterances()) {
            assert!(
                built.main.semantic_eq(&original.main),
                "main-tier payload: {}\nbuilt: {:?}\noriginal: {:?}",
                fixture.path().display(),
                built.main,
                original.main
            );
        }
        let built_ids: Vec<_> = built.id_headers().collect();
        assert_eq!(built_ids.len(), original_ids.len());
        for participant in &desc.participants {
            let entries = built
                .headers()
                .find_map(|header| {
                    let Header::Participants { entries } = header else {
                        return None;
                    };
                    Some(entries)
                })
                .expect("built participant declarations");
            let entry = entries
                .iter()
                .find(|e| e.speaker_code.as_str() == participant.id)
                .expect("built participant entry");
            assert_eq!(
                entry.name().map(|name| name.as_str()),
                participant.name.as_deref()
            );
            let l1 = built.headers().find_map(|header| {
                let Header::L1Of {
                    participant: code,
                    language,
                    ..
                } = header
                else {
                    return None;
                };
                (code.as_str() == participant.id).then_some(language)
            });
            assert_eq!(l1, participant.l1_language.as_ref());
        }
        for (actual, original) in built_ids.iter().zip(original_ids) {
            let mut expected = original.clone();
            // The builder explicitly writes the transcript's primary language
            // into every ID; per-ID language sets are outside its input schema.
            expected.language =
                talkbank_model::model::LanguageCodes::new(vec![desc.langs.first().clone()]).into();
            assert!(
                actual.semantic_eq(&expected),
                "all representable ID demographics survive"
            );
        }
        let reparsed = strict_parse(
            parser.parse_chat_file(&built.unvalidated_text().into_unvalidated_string()),
        )
        .expect("builder wire parses");
        assert!(
            built.semantic_eq(&reparsed),
            "builder participant map agrees with serialized headers"
        );
        if let Some((index, original)) = source
            .utterances()
            .enumerate()
            .find(|(_, u)| u.main.content.bullet.is_some())
        {
            let mut timed = desc.clone();
            let mut content = original.main.content.clone();
            let bullet = content
                .bullet
                .take()
                .expect("observed terminal timing")
                .into_parsed()
                .expect("valid reference timing");
            let row = &mut timed.utterances[index];
            row.text = content.to_content_string();
            row.start_ms = Some(bullet.timing.start_ms);
            row.end_ms = Some(bullet.timing.end_ms);
            let completed =
                build_chat(&timed).expect("source timing supplied through structured fields");
            assert!(
                completed
                    .utterances()
                    .nth(index)
                    .expect("built timed row")
                    .main
                    .semantic_eq(&original.main)
            );
            enum MissingEndpoint {
                Start,
                End,
            }
            for missing in [MissingEndpoint::Start, MissingEndpoint::End] {
                let mut partial = timed.clone();
                match missing {
                    MissingEndpoint::Start => partial.utterances[index].start_ms = None,
                    MissingEndpoint::End => partial.utterances[index].end_ms = None,
                }
                assert!(
                    matches!(build_chat(&partial), Err(BuildChatError::Build(_))),
                    "a one-field timing omission must refuse, not erase supplied evidence"
                );
            }
            timed.utterances[index].text.clear();
            assert!(
                matches!(build_chat(&timed), Err(BuildChatError::Build(_))),
                "complete timing without main-tier content must not silently disappear"
            );
            timing_witnesses += 1;
        }
        built_count += 1;
    }
    assert!(
        construction_failures.is_empty(),
        "{}",
        construction_failures.join("\n")
    );
    assert!(
        built_count > 0,
        "reference descriptions witness builder admission"
    );
    comment_witness
        .expect("actual reference comment witness")
        .verify();
    language_witness
        .expect("actual reference language override witness")
        .verify();
    assert!(
        timing_witnesses > 0,
        "source timing witnesses complete and deliberate omission cases"
    );
    assert!(
        media_witnesses > 0,
        "reference media controls and authored unsupported-type mutation"
    );
}
