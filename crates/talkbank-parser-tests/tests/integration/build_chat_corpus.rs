//! Builder wire contracts from canonical parsed reference descriptions.
#![allow(clippy::expect_used, clippy::panic)]

use talkbank_model::ReadChatFile as _;
use talkbank_model::model::{Header, LanguageCode, Line, NonEmptyVec, SemanticEq};
use talkbank_model::validation::{MainTierSpeaker, SpeakerSpelling};
use talkbank_parser::{ParseProduct, TreeSitterParser};
use talkbank_parser_re2c::Re2cParser;
use talkbank_parser_tests::{chat_corpus::ChatCorpus, test_error::strict_parse};
use talkbank_transform::build_chat::{
    BodyItem, BuildChatError, MainTierInput, MediaDescription, ParticipantDesc, StatedCorpus,
    TranscriptDescription, TypedMainTier, UtteranceBuildError, UtteranceDesc, UtteranceFact,
    build_chat,
};

/// A participant code as a fixture declares it, admitted by the character
/// rule a declared code must meet.
fn declared(code: &str) -> SpeakerSpelling {
    SpeakerSpelling::admit(talkbank_model::model::SpeakerCode::new(code))
        .expect("fixture participant codes are admissible")
}

/// The utterance at `index` of a description whose body holds only
/// utterances (every description this file builds from a reference).
fn row(desc: &mut TranscriptDescription, index: usize) -> &mut UtteranceDesc {
    match &mut desc.body[index] {
        BodyItem::Utterance(row) => row,
        BodyItem::Comment(comment) => panic!("a reference body holds only utterances: {comment:?}"),
    }
}

/// The reason one utterance of a build was refused, if it was.
fn utterance_refusal(
    result: Result<talkbank_model::ChatFile, BuildChatError>,
) -> Option<UtteranceBuildError> {
    match result {
        Err(BuildChatError::Utterance { error, .. }) => Some(error),
        Ok(_) | Err(BuildChatError::Build(_)) => None,
    }
}

/// Whether a build was refused for one utterance stating `fact` twice.
fn refused_with(
    result: Result<talkbank_model::ChatFile, BuildChatError>,
    fact: UtteranceFact,
) -> bool {
    matches!(
        utterance_refusal(result),
        Some(UtteranceBuildError::StatedTwice(stated)) if stated == fact
    )
}

/// Whether a build was refused for one utterance's blank text.
fn refused_blank(result: Result<talkbank_model::ChatFile, BuildChatError>) -> bool {
    matches!(
        utterance_refusal(result),
        Some(UtteranceBuildError::BlankText)
    )
}

/// A parsed main tier's speaker as the builder takes it: admitted, as a
/// valid reference file's speakers are.
fn main_speaker(code: &talkbank_model::model::SpeakerCode) -> MainTierSpeaker {
    MainTierSpeaker::admit(code.clone()).expect("a valid reference main tier's speaker")
}

/// A parsed utterance's main tier as the builder's typed input: its nodes,
/// with the precode and terminal bullet moved to the description's typed
/// facts. A precode naming the primary language is not stated: it repeats
/// the language already in force, which the builder does not write (see
/// [`as_built`]).
fn typed_row(utterance: &talkbank_model::Utterance, primary: &LanguageCode) -> BodyItem {
    let content = &utterance.main.content;
    let items =
        NonEmptyVec::try_from(content.content.to_vec()).expect("a reference main tier has content");
    let tier = TypedMainTier::new(items, content.terminator.clone())
        .with_linkers(content.linkers.to_vec())
        .with_postcodes(content.postcodes.to_vec());
    let mut row = UtteranceDesc::new(
        main_speaker(&utterance.main.speaker),
        MainTierInput::Typed(tier),
    );
    if let Some(precode) = &content.language_code
        && &precode.code != primary
    {
        row = row.with_language(precode.code.clone());
    }
    if let Some(bullet) = &content.bullet {
        let timing = bullet
            .as_parsed()
            .expect("reference timing parses")
            .timing
            .try_admit()
            .expect("a valid reference bullet is a positive interval (E362)");
        row = row.with_timing(timing);
    }
    BodyItem::Utterance(row)
}

/// A parsed main tier as the typed route builds it: a precode naming the
/// primary language (one reference file states `[- eng]` in an English
/// transcript, which validation admits) is removed, as the maintainer ruled
/// for markers repeating the language in force; everything else is kept.
fn as_built(main: &talkbank_model::MainTier, primary: &LanguageCode) -> talkbank_model::MainTier {
    let mut main = main.clone();
    if main
        .content
        .language_code
        .as_ref()
        .is_some_and(|precode| &precode.code == primary)
    {
        main.content.language_code = None;
    }
    main
}

/// Read written text with both backends, requiring error-free parses.
fn read_with_both(written: &str) -> [talkbank_model::ErrorFreeChatFile; 2] {
    let tree_sitter = TreeSitterParser::new().expect("parser");
    [
        strict_parse(ParseProduct::parse(&tree_sitter, written)).expect("tree-sitter reads it"),
        strict_parse(ParseProduct::parse(&Re2cParser::new(), written)).expect("re2c reads it"),
    ]
}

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

/// Guards: Builder descriptions preserve all representable reference demographics, speech and
///   explicit field decisions, on both the text route and the typed route, and a typed build
///   reads back on both parser backends into the model that was built.
/// Kind: transcript
/// Not a type: TranscriptDescription carries required nonempty languages and participant
///   descriptions with stated corpus admission; timing is one MediaTiming and a precode one
///   LanguageCode, so half a timing and a blank precode cannot be stated. Raw main-tier text and
///   media names remain builder input boundaries. CommentWitness and LanguageWitness retain
///   actual produced rows, the original immutable fixture and their expected source payload
///   until consuming comparison. Source-derived descriptions exercise text admission, per-ID
///   primary-language policy, timing, a fact stated twice, blank text refused rather than
///   skipped, comment ownership, precodes as switches to a declared secondary language and
///   local/remote media normalization; the typed route's node constructors cannot show that
///   the written bytes read back as the same nodes, which only both real parsers can.
/// State: [spec-registry-inputs]
/// Concurrency: [spec-registry-inputs-isolation]
#[test]
fn reference_descriptions_preserve_main_tiers_and_participant_demographics() {
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("reference corpus");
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
                    declared(id.speaker.as_written()),
                    id.role
                        .written()
                        .and_then(|role| role.known())
                        .expect("reference @ID writes a standard role"),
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
                            .find(|entry| &entry.speaker_code == participant.id.as_code())
                            && let Some(name) = entry.name()
                        {
                            participant = participant.with_name(name.clone());
                        }
                    } else if let Header::L1Of {
                        participant: code,
                        language,
                        ..
                    } = header
                        && code == participant.id.as_code()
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
            media: None,
            pid: None,
            date: None,
            situation: None,
            options: None,
            transcriber: None,
            body: Vec::new(),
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
                let described = MediaDescription::new(
                    media.filename.as_str(),
                    media
                        .media_type
                        .known()
                        .expect("reference @Media writes a CHAT media type"),
                )
                .expect("reference @Media name is admissible");
                desc.media = Some(match &media.status {
                    Some(status) => described.with_status(
                        status
                            .known()
                            .expect("reference @Media writes a CHAT media status"),
                    ),
                    None => described,
                });
            }
        }
        // Test the builder's documented text boundary with serialized main-tier
        // content. No semantic facts are re-derived from those bytes.
        desc.body = source
            .utterances()
            .map(|u| {
                BodyItem::Utterance(UtteranceDesc::new(
                    main_speaker(&u.main.speaker),
                    MainTierInput::Text(u.main.content.to_content_string()),
                ))
            })
            .collect();
        let built = match build_chat(desc.clone()) {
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
                row(&mut commented, index).comment = Some(comment.clone());
                let with_comment = build_chat(commented.clone()).expect("reference row comment");
                // Blank text is no utterance: it is refused, with or without
                // a comment, never dropped with whatever it carried.
                row(&mut commented, index).main = MainTierInput::Text(String::new());
                assert!(
                    refused_blank(build_chat(commented.clone())),
                    "a row comment must not disappear with empty speech"
                );
                row(&mut commented, index).comment = None;
                assert!(
                    refused_blank(build_chat(commented)),
                    "blank text is refused, not skipped"
                );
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
                let bare_text = payload.to_content_string();
                row(&mut overridden, index).main = MainTierInput::Text(bare_text);
                row(&mut overridden, index).language = Some(code.code.clone());
                let result = build_chat(overridden.clone())
                    .expect("source language through structured input");

                // A precode is a switch to a secondary language: one naming
                // the primary language, already in force, is refused, and so
                // is one naming a language @Languages does not declare.
                let mut primary = overridden.clone();
                row(&mut primary, index).language = Some(desc.langs.first().clone());
                assert!(
                    matches!(
                        utterance_refusal(build_chat(primary)),
                        Some(UtteranceBuildError::PrimaryLanguage { language })
                            if &language == desc.langs.first()
                    ),
                    "a primary-language precode is refused"
                );
                let undeclared = LanguageCode::new("nld").expect("a language code");
                assert!(!desc.langs.iter().any(|declared| declared == &undeclared));
                let mut stray = overridden.clone();
                row(&mut stray, index).language = Some(undeclared.clone());
                assert!(
                    matches!(
                        utterance_refusal(build_chat(stray)),
                        Some(UtteranceBuildError::UndeclaredLanguage { language })
                            if language == undeclared
                    ),
                    "an undeclared precode language is refused"
                );

                // Text that holds its own precode cannot state another.
                let mut twice = desc.clone();
                row(&mut twice, index).language = Some(code.code);
                assert!(
                    refused_with(build_chat(twice), UtteranceFact::Language),
                    "a precode in the text and in the description is refused, not chosen"
                );
                language_witness = Some(LanguageWitness {
                    source: fixture,
                    actual: take_row(result, index).into_tiers().main,
                    expected: &original.main,
                });
            }
        }
        if let Some(source_media) = desc.media.clone() {
            fn media_header(
                file: &talkbank_model::model::ChatFile,
            ) -> &talkbank_model::MediaHeader {
                file.media_header().expect("built media")
            }
            assert_eq!(media_header(&built).media_type, source_media.media_type());
            let original_media = media_header(source);
            if !original_media.filename.is_remote_url() {
                let renamed = |name: String| {
                    MediaDescription::new(&name, source_media.media_type()).map(|renamed| {
                        match source_media.status() {
                            Some(status) => renamed.with_status(status),
                            None => renamed,
                        }
                    })
                };
                let mut local = desc.clone();
                local.media = Some(
                    renamed(format!("recordings/{}.wav", media_header(&built).filename))
                        .expect("valid directory control"),
                );
                assert_eq!(
                    media_header(&build_chat(local).expect("valid directory control")).filename,
                    media_header(&built).filename,
                );
                for directory in ["bad,dir", "bad\ndir", "bad\rdir", "bad\"dir", " leading"] {
                    assert!(
                        renamed(format!("{directory}/{}.wav", original_media.filename)).is_err(),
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
                .find(|e| &e.speaker_code == participant.id.as_code())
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
                (code == participant.id.as_code()).then_some(language)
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

        // The typed route: every main tier as model nodes, its precode and
        // terminal bullet as the description's typed facts. It builds the
        // main tiers the source holds, and its written text reads back on
        // both backends into the model that was built.
        let mut typed = desc.clone();
        let primary = desc.langs.first();
        typed.body = source
            .utterances()
            .map(|utterance| typed_row(utterance, primary))
            .collect();
        let typed_built = build_chat(typed).expect("typed reference description builds");
        assert_eq!(
            typed_built.utterances().count(),
            source.utterances().count()
        );
        for (built, original) in typed_built.utterances().zip(source.utterances()) {
            assert!(
                built.main.semantic_eq(&as_built(&original.main, primary)),
                "typed main tier: {}",
                fixture.path().display()
            );
        }
        let written = typed_built.unvalidated_text().into_unvalidated_string();
        let [tree_sitter, re2c] = read_with_both(&written);
        assert!(
            typed_built.semantic_eq(&tree_sitter),
            "typed build reads back on tree-sitter: {}",
            fixture.path().display()
        );
        assert!(
            tree_sitter.semantic_eq(&re2c),
            "both backends read the typed build into one model: {}",
            fixture.path().display()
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
                .expect("valid reference timing")
                .timing
                .try_admit()
                .expect("a valid reference bullet is a positive interval (E362)");
            row(&mut timed, index).main = MainTierInput::Text(content.to_content_string());
            row(&mut timed, index).timing = Some(bullet);
            let completed = build_chat(timed.clone())
                .expect("source timing supplied through structured fields");
            assert!(
                completed
                    .utterances()
                    .nth(index)
                    .expect("built timed row")
                    .main
                    .semantic_eq(&original.main)
            );
            // Text that holds its own terminal bullet cannot state another.
            let mut twice = desc.clone();
            row(&mut twice, index).timing = Some(bullet);
            assert!(
                refused_with(build_chat(twice), UtteranceFact::Timing),
                "a bullet in the text and in the description is refused, not chosen"
            );
            row(&mut timed, index).main = MainTierInput::Text(String::new());
            assert!(
                refused_blank(build_chat(timed)),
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

/// One typed word, from compile-time checked text.
fn word(text: talkbank_model::WordTextLiteral) -> talkbank_model::model::UtteranceContent {
    use talkbank_model::model::{UtteranceContent, Word};
    UtteranceContent::Word(Box::new(Word::new(
        talkbank_model::Location::Unlocated,
        text.into(),
    )))
}

/// One unindexed overlap mark standing on its own.
fn mark(kind: talkbank_model::model::OverlapPointKind) -> talkbank_model::model::UtteranceContent {
    talkbank_model::model::UtteranceContent::OverlapPoint(talkbank_model::model::OverlapPoint::new(
        talkbank_model::Location::Unlocated,
        kind,
        None,
    ))
}

/// A typed utterance ending in a period.
fn said(
    speaker: &str,
    first: talkbank_model::model::UtteranceContent,
    rest: impl IntoIterator<Item = talkbank_model::model::UtteranceContent>,
) -> UtteranceDesc {
    let period = talkbank_model::model::Terminator::Period {
        location: talkbank_model::Location::Unlocated,
    };
    UtteranceDesc::new(
        main_speaker(&talkbank_model::model::SpeakerCode::new(speaker)),
        MainTierInput::Typed(TypedMainTier::new(
            NonEmptyVec::new(first, rest),
            Some(period),
        )),
    )
}

/// Guards: A converter's whole route stays typed and round-trips: a CA transcript built from
///   model nodes, with comments between utterances, a language precode, timing, an omitted
///   word and unindexed overlap marks (one inside a word), takes the indices the overlap
///   query proposes through the typed writer, passes validation, and its written text reads
///   back on both parser backends into the model that was built. Read back as an admitted source, its index
///   returns each utterance's stated interval as its terminal bullet, and the overlap query
///   over that admitted source leaves unsettled exactly the openings the typed file does.
/// Kind: journey
/// Not a type: The builder, the pairing writer and both parsers are separate programs over the
///   same model; that the written bytes are read back as the built nodes (and not as other
///   syntax) is only observable by writing and reading them with both backends.
/// State: none
/// Concurrency: none
#[test]
fn a_typed_ca_transcript_with_applied_overlap_indices_round_trips_on_both_parsers() {
    use talkbank_model::model::overlaps::{IndexProposals, OpeningId, OverlapQuery};
    use talkbank_model::model::{
        ChatOptionFlag, ChatOptionFlags, CommentContent, KnownChatOptionFlag, MediaTiming,
        OverlapIndex, OverlapPoint, OverlapPointKind, UtteranceContent, Word, WordCategory,
        WordContent, WordContents,
    };
    use talkbank_model::word_text;
    let unlocated = talkbank_model::Location::Unlocated;
    // Each utterance's stated interval, in body order.
    let interval = |start, end| MediaTiming::try_new(start, end).expect("a positive interval");
    let intervals = [
        interval(0, 2000),
        interval(1000, 2500),
        interval(1500, 3000),
    ];

    let corpus = StatedCorpus::new("corpus").expect("nonblank");
    let participant = |code: &str, role: talkbank_model::StandardRole| {
        ParticipantDesc::new(declared(code), role, corpus.clone())
    };
    let language = |code: &str| LanguageCode::new(code).expect("a language code");
    let comment = |text: &str| {
        BodyItem::Comment(CommentContent::try_from_text(text).expect("a nonblank comment"))
    };
    // `butt⌈er`: the top mark sits inside the word.
    let butter = UtteranceContent::Word(Box::new(
        Word::from_content(
            unlocated,
            WordContents::new([
                WordContent::Text(word_text!("butt").into()),
                WordContent::OverlapPoint(OverlapPoint::new(
                    unlocated,
                    OverlapPointKind::TopOverlapBegin,
                    None,
                )),
                WordContent::Text(word_text!("er").into()),
            ])
            .expect("text runs split by a mark"),
        )
        .expect("a letter after the mark"),
    ));
    // `0is`: an omitted word is a word node of the omission category, the
    // only route to text beginning with `0` (word text itself never does).
    let omitted = UtteranceContent::Word(Box::new(
        Word::from_marked_content(
            unlocated,
            WordContents::single(WordContent::Text(word_text!("is").into())),
            Some(WordCategory::Omission),
            None,
        )
        .expect("one leaf"),
    ));
    let desc = TranscriptDescription {
        langs: NonEmptyVec::new(language("eng"), [language("spa")]),
        participants: NonEmptyVec::new(
            participant("MOT", talkbank_model::StandardRole::Mother),
            [
                participant("FAT", talkbank_model::StandardRole::Father),
                participant("CHI", talkbank_model::StandardRole::TargetChild),
            ],
        ),
        media: Some(
            MediaDescription::new("session.wav", talkbank_model::model::KnownMediaType::Audio)
                .expect("an admissible media name"),
        ),
        pid: None,
        date: None,
        situation: None,
        options: Some(ChatOptionFlags::from_flag(ChatOptionFlag::Known(
            KnownChatOptionFlag::Ca,
        ))),
        transcriber: None,
        body: vec![
            comment("the recording begins mid conversation"),
            BodyItem::Utterance(
                said(
                    "MOT",
                    butter,
                    [
                        word(word_text!("one")),
                        mark(OverlapPointKind::TopOverlapEnd),
                    ],
                )
                .with_timing(intervals[0]),
            ),
            comment("the father speaks Spanish"),
            BodyItem::Utterance(
                said(
                    "FAT",
                    mark(OverlapPointKind::TopOverlapBegin),
                    [
                        word(word_text!("dos")),
                        mark(OverlapPointKind::TopOverlapEnd),
                    ],
                )
                .with_language(language("spa"))
                .with_timing(intervals[1]),
            ),
            BodyItem::Utterance(
                said(
                    "CHI",
                    mark(OverlapPointKind::BottomOverlapBegin),
                    [
                        word(word_text!("three")),
                        mark(OverlapPointKind::BottomOverlapEnd),
                        omitted,
                    ],
                )
                .with_timing(intervals[2]),
            ),
        ],
    };
    let built = build_chat(desc).expect("the typed description builds");

    // CHI's bottom could answer MOT's or FAT's top: number it and MOT's.
    let query = OverlapQuery::of(&built);
    let (mot, chi) = (
        OpeningId::Top(query.overlaps().top_ids().next().expect("MOT's top")),
        OpeningId::Bottom(query.overlaps().bottom_ids().next().expect("CHI's bottom")),
    );
    assert!(
        query
            .overlaps()
            .unsettled_unindexed()
            .any(|opening| opening == chi)
    );
    let two = OverlapIndex::FIRST;
    let applied = IndexProposals::new(&query, [(mot, two), (chi, two)])
        .expect("proposals")
        .pair()
        .sound()
        .expect("numbering the set settles it")
        .apply()
        .expect("the writer reaches every planned point")
        .into_file();

    let valid = applied
        .clone()
        .validate_construction(
            talkbank_model::RuleSelection::new(),
            &talkbank_model::NullErrorSink,
            talkbank_model::model::TranscriptName::Anonymous,
        )
        .expect("the built transcript is valid");
    let written = talkbank_model::WriteChat::to_chat_string(&valid);
    assert!(written.contains("*MOT:\tbutt⌈2er one ⌉2 ."), "{written}");
    assert!(written.contains("*FAT:\t[- spa] ⌈ dos ⌉ ."), "{written}");
    assert!(written.contains("*CHI:\t⌊2 three ⌋2 0is ."), "{written}");
    let [tree_sitter, re2c] = read_with_both(&written);
    assert!(
        applied.semantic_eq(&tree_sitter),
        "tree-sitter reads the built model"
    );
    assert!(
        tree_sitter.semantic_eq(&re2c),
        "both backends read one model"
    );

    // Where the typed route meets the source index: the written text,
    // admitted with its source, indexes each stated interval as that
    // utterance's terminal bullet, and its admitted overlap query agrees
    // with the model the typed writer applied the indices to.
    let admitted = talkbank_transform::parse_source_with_parser(
        &TreeSitterParser::new().expect("parser"),
        &written,
    )
    .admit(
        talkbank_model::model::TranscriptName::Anonymous,
        &talkbank_model::NullErrorSink,
    )
    .expect("the written transcript is admitted with its source");
    let indexed = admitted.index().expect("an admitted source indexes");
    let read_back: Vec<_> = indexed
        .utterances()
        .map(|utterance| {
            utterance
                .terminal_bullet()
                .map(talkbank_transform::TimedBullet::timing)
        })
        .collect();
    assert_eq!(read_back, intervals.map(Some));
    let admitted_query = talkbank_transform::overlap_indices::AdmittedOverlapQuery::of(&admitted);
    assert_eq!(
        admitted_query
            .overlaps()
            .unsettled_unindexed()
            .collect::<Vec<_>>(),
        OverlapQuery::of(&applied)
            .overlaps()
            .unsettled_unindexed()
            .collect::<Vec<_>>(),
        "the admitted source leaves unsettled exactly the openings the typed file does"
    );
}

/// Guards: The legal neighbours of the leaves a written form could absorb into the leaf
///   before them build and round-trip on both parser backends into the model that was built: a
///   letter after an unindexed overlap point (`wa⌈ter`), text after an indexed one
///   (`butt⌈2er`), one lengthening of two (`no::`), and CA omissions, whose opened body is
///   written inside one pair of parentheses: a digit after an unindexed point (`⌈(2er)`) and a
///   linkage inside (`(all_right)`, which writing each text leaf on its own once turned into
///   the two shortenings `(all)_(right)`), and a CA omission stated with its category and marks
///   outside its parentheses (`⌈(a):`); one with a mark inside them (`(a⌈b)`), which both
///   parsers refuse to read, is refused when it is built.
/// Kind: transcript
/// Not a type: what a written leaf absorbs and how a CA omission's parentheses are read is
///   decided by both parsers' tokenizers; that the built nodes write as text both read back as
///   the same nodes is observable only by writing and reading them.
/// State: none
/// Concurrency: none
#[test]
fn typed_words_beside_absorbing_marks_round_trip_on_both_parsers() {
    use talkbank_model::model::{
        NonEmptyVec as Items, OverlapIndex, OverlapPoint, OverlapPointKind, ShorteningItem,
        ShorteningMarker, UtteranceContent, Word, WordContent, WordContents, WordLengthening,
        WordLinkageMarker, WordShortening,
    };
    use talkbank_model::word_text;
    let unlocated = talkbank_model::Location::Unlocated;
    let point = |kind, index| WordContent::OverlapPoint(OverlapPoint::new(unlocated, kind, index));
    let text = |literal: talkbank_model::WordTextLiteral| WordContent::Text(literal.into());
    let word = |leaves: Vec<WordContent>| {
        UtteranceContent::Word(Box::new(
            Word::from_content(
                unlocated,
                WordContents::new(leaves).expect("one run is one leaf"),
            )
            .expect("legal neighbours"),
        ))
    };
    // A typed CA omission is stated as a shortening; the builder's `@Options`
    // interpretation opens it, as the parser does.
    let shortening = |first: ShorteningItem, rest: Vec<ShorteningItem>| {
        WordContent::Shortening(
            WordShortening::new(
                ShorteningMarker::unlocated(),
                Items::new(first, rest),
                ShorteningMarker::unlocated(),
            )
            .expect("a linkage between text runs"),
        )
    };
    let shortened = |literal: talkbank_model::WordTextLiteral| ShorteningItem::Text(literal.into());

    let two = Some(OverlapIndex::FIRST);
    let indexed_then_text = word(vec![
        text(word_text!("butt")),
        point(OverlapPointKind::TopOverlapBegin, two),
        text(word_text!("er")),
    ]);
    let unindexed_then_letter = word(vec![
        text(word_text!("wa")),
        point(OverlapPointKind::TopOverlapBegin, None),
        text(word_text!("ter")),
    ]);
    let long = word(vec![
        text(word_text!("no")),
        WordContent::Lengthening(WordLengthening::with_count(
            unlocated,
            std::num::NonZeroUsize::new(2).expect("two"),
        )),
    ]);
    let omitted_digits = word(vec![
        point(OverlapPointKind::TopOverlapBegin, None),
        shortening(shortened(word_text!("2er")), vec![]),
    ]);
    let omitted_linkage = word(vec![shortening(
        shortened(word_text!("all")),
        vec![
            ShorteningItem::Linkage(WordLinkageMarker::new(unlocated)),
            shortened(word_text!("right")),
        ],
    )]);
    // A CA omission stated with its category: its opened body is written
    // inside one pair of parentheses, marks outside them (`⌈(a):`). A mark
    // inside that span has no CHAT (`(a⌈b)` is refused by both parsers), so
    // no constructor builds it.
    let ca_word = |leaves: Vec<WordContent>| {
        Word::from_marked_content(
            unlocated,
            WordContents::new(leaves).expect("one run is one leaf"),
            Some(talkbank_model::model::WordCategory::CAOmission),
            None,
        )
    };
    assert!(matches!(
        ca_word(vec![
            text(word_text!("a")),
            point(OverlapPointKind::TopOverlapBegin, None),
            text(word_text!("b")),
        ]),
        Err(talkbank_model::model::WrittenWordRefusal::CaOmissionNotOneSpan(_))
    ));
    let stated_omission = UtteranceContent::Word(Box::new(
        ca_word(vec![
            point(OverlapPointKind::TopOverlapBegin, None),
            text(word_text!("a")),
            WordContent::Lengthening(WordLengthening::new(unlocated)),
        ])
        .expect("marks outside the parentheses"),
    ));
    let bare =
        |kind, index| UtteranceContent::OverlapPoint(OverlapPoint::new(unlocated, kind, index));
    let corpus = StatedCorpus::new("corpus").expect("nonblank");
    let desc = TranscriptDescription {
        langs: NonEmptyVec::new(LanguageCode::new("eng").expect("a language code"), []),
        participants: NonEmptyVec::new(
            ParticipantDesc::new(
                declared("MOT"),
                talkbank_model::StandardRole::Mother,
                corpus.clone(),
            ),
            [ParticipantDesc::new(
                declared("CHI"),
                talkbank_model::StandardRole::TargetChild,
                corpus,
            )],
        ),
        media: None,
        pid: None,
        date: None,
        situation: None,
        options: Some(talkbank_model::model::ChatOptionFlags::from_flag(
            talkbank_model::model::ChatOptionFlag::Known(
                talkbank_model::model::KnownChatOptionFlag::Ca,
            ),
        )),
        transcriber: None,
        body: vec![
            BodyItem::Utterance(said(
                "MOT",
                indexed_then_text,
                [bare(OverlapPointKind::TopOverlapEnd, two)],
            )),
            BodyItem::Utterance(said(
                "CHI",
                bare(OverlapPointKind::BottomOverlapBegin, two),
                [long, bare(OverlapPointKind::BottomOverlapEnd, two)],
            )),
            BodyItem::Utterance(said(
                "MOT",
                unindexed_then_letter,
                [bare(OverlapPointKind::TopOverlapEnd, None)],
            )),
            BodyItem::Utterance(said(
                "CHI",
                omitted_digits,
                [omitted_linkage, bare(OverlapPointKind::TopOverlapEnd, None)],
            )),
            BodyItem::Utterance(said(
                "MOT",
                stated_omission,
                [bare(OverlapPointKind::TopOverlapEnd, None)],
            )),
        ],
    };
    let built = build_chat(desc).expect("the typed description builds");
    let written = built.unvalidated_text().into_unvalidated_string();
    assert!(written.contains("*MOT:\tbutt⌈2er ⌉2 ."), "{written}");
    assert!(written.contains("*CHI:\t⌊2 no:: ⌋2 ."), "{written}");
    assert!(written.contains("*MOT:\twa⌈ter ⌉ ."), "{written}");
    assert!(
        written.contains("*CHI:\t⌈(2er) (all_right) ⌉ ."),
        "{written}"
    );
    assert!(written.contains("*MOT:\t⌈(a): ⌉ ."), "{written}");
    let [tree_sitter, re2c] = read_with_both(&written);
    assert!(
        built.semantic_eq(&tree_sitter),
        "tree-sitter reads the built model"
    );
    assert!(
        tree_sitter.semantic_eq(&re2c),
        "both backends read one model"
    );
}

/// Guards: Replacing the text a word begins with (a split utterance's capital) keeps every
///   other leaf and writes a main tier both parsers read back into the edited model, for a
///   compound, a nonword, a filler, a linkage and a word whose text runs into an overlap mark;
///   a word that begins with anything but text offers no such edit.
/// Kind: contract
/// Not a type: `LeadingText` exists only for a word that begins with text and takes an admitted
///   `WordText`, so the edit has no refusal; that the edited leaves are written as text two
///   independent lexers read back unchanged is a property of the writer and both parsers.
/// State: none
/// Concurrency: none
#[test]
fn replacing_a_words_leading_text_reads_back_on_both_parsers() {
    use talkbank_model::model::{UtteranceContent, WordText, WriteChat};
    use talkbank_model::{ChatParser, ErrorCollector};

    let source = "*CHI:\tso+what &~gaga butt\u{2308}er \u{2309} &-um ice_cream (be)cause .\n";
    fn check(parser: &impl ChatParser, source: &str) {
        let errors = ErrorCollector::new();
        let mut main = parser
            .parse_main_tier(source, 0, &errors)
            .into_option()
            .expect("the authored main tier parses");
        assert!(errors.into_vec().is_empty(), "{source:?}");
        let mut edited = Vec::new();
        let mut declined = Vec::new();
        for item in &mut main.content.content {
            let UtteranceContent::Word(word) = item else {
                continue;
            };
            let spelled = word.to_chat();
            match word.leading_text_mut() {
                Some(leading) => {
                    let mut letters = leading.text().chars();
                    let capital: String = letters
                        .next()
                        .map(|first| first.to_ascii_uppercase())
                        .into_iter()
                        .chain(letters)
                        .collect();
                    leading.replace(WordText::new(capital).expect("a capital is word text"));
                    edited.push((spelled, word.to_chat()));
                }
                None => declined.push(spelled),
            }
        }
        assert_eq!(
            edited,
            [
                ("so+what", "So+what"),
                ("&~gaga", "&~Gaga"),
                ("butt\u{2308}er", "Butt\u{2308}er"),
                ("&-um", "&-Um"),
                ("ice_cream", "Ice_cream"),
            ]
            .map(|(before, after)| (before.to_owned(), after.to_owned()))
        );
        assert_eq!(declined, ["(be)cause"]);
        let written = main.to_chat_string();
        let errors = ErrorCollector::new();
        let read = parser
            .parse_main_tier(&written, 0, &errors)
            .into_option()
            .expect("the edited main tier parses");
        assert!(errors.into_vec().is_empty(), "{written:?}");
        assert!(read.content.semantic_eq(&main.content), "{written:?}");
    }
    check(&TreeSitterParser::new().expect("parser"), source);
    check(&Re2cParser::new(), source);
}
