//! Operator-input failures must preserve corpus-backed pending work.

use std::collections::BTreeMap;
use talkbank_model::SemanticEq;
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::{
    chat_corpus::{ChatCorpus, ChatFixture},
    repo_paths::workspace_root,
    test_error::strict_valid,
};
use talkbank_transform::adjudication::{
    AdjudicationError, OperatorDecision, PendingAdjudications, PendingEntry, PendingKindData,
    ScriptedPrompter,
};
use talkbank_transform::speaker_id::{
    DecisionEngine, InsertedRoleSpec, OverrideFile, SpeakerAction,
};

/// One immutable admitted clock observation keeps pure decision matrices deterministic.
fn run_adjudication(
    pending: &mut PendingAdjudications,
    overrides: &mut OverrideFile,
    prompter: impl talkbank_transform::adjudication::Prompter,
    operator: String,
) -> Result<talkbank_transform::adjudication::AdjudicationOutcome, AdjudicationError> {
    static INSTANT: std::sync::OnceLock<talkbank_transform::recorded_time::RecordedTime> =
        std::sync::OnceLock::new();
    let instant = *INSTANT.get_or_init(|| {
        "2026-01-15T17:30:00Z"
            .parse()
            .expect("authored recorded instant")
    });
    talkbank_transform::adjudication::run_adjudication_at(
        pending, overrides, prompter, operator, instant,
    )
}

fn reference<'corpus>(corpus: &'corpus ChatCorpus, relative: &str) -> &'corpus ChatFixture {
    let path = workspace_root().join("corpus/reference").join(relative);
    corpus
        .fixtures()
        .iter()
        .find(|fixture| fixture.path() == path)
        .expect("committed reference")
}

fn choose_mother_role() -> OperatorDecision {
    OperatorDecision::ChooseRole {
        adult_roles: BTreeMap::from([(
            "MOT".to_owned(),
            InsertedRoleSpec {
                code: "MOT".to_owned(),
                tag: talkbank_model::StandardRole::Mother,
                specific_role: None,
            },
        )]),
        note: Some("Authored operator-input control".to_owned()),
    }
}

// Test concurrency talkbank-parser-tests-adjudication-corpus-isolation: canonical corpus and
// marker-specific mapping owners initialize once and remain immutable. Every queue replay owns its
// pending and override values. Native contract files are independently owned and written only
// after prior observations complete.

/// Guards: Current decision bytes preserve each source backed operator choice
/// Kind: policy
/// Not a type: The canonical fixture retains exact source bytes and completed diagnostic-free
///   native parse admission. Current-version from_toml constructs an owned ScriptedPrompter whose
///   consuming completion rejects unused decisions. Four actual choice kinds must resolve the
///   expected role and preserve every source payload through mapping replay. Nine malformed missing
///   and unsupported version controls remain raw byte-admission policy.
/// State: An immutable canonical fixture supplies its cached actual native model. Script bytes
///   choices and replay are in memory. One shared admitted recorded instant replaces live-clock
///   observations. No temporary script file or native command is required.
/// Concurrency: [talkbank-parser-tests-adjudication-corpus-isolation]
#[test]
fn reference_scripted_choice_shapes_require_admission_before_replay() {
    use talkbank_transform::adjudication::{AdjudicationKind, SuggestedSpeakerIdMapping};
    use talkbank_transform::speaker_id::apply_mapping_chat;
    for version in ["0", "1", "3", "4294967295", "-1", "'2'"] {
        let script = format!("schema_version = {version}\ndecisions = []\n");
        assert!(
            matches!(
                ScriptedPrompter::from_toml(&script),
                Err(AdjudicationError::Toml(_))
            ),
            "{version}"
        );
    }
    for script in ["", "decisions = []", "schema_version = ["] {
        assert!(matches!(
            ScriptedPrompter::from_toml(script),
            Err(AdjudicationError::Toml(_))
        ));
    }
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("canonical corpus");
    let fixture = reference(&corpus, "core/basic-conversation.cha");
    let source = &fixture
        .valid_tree_sitter(&parser)
        .expect("reference syntax");
    let suggested = SuggestedSpeakerIdMapping {
        mapping: BTreeMap::from([("MOT".to_owned(), SpeakerAction::Rename)]),
        adult_roles: BTreeMap::from([(
            "MOT".to_owned(),
            InsertedRoleSpec {
                code: "MOT".to_owned(),
                tag: talkbank_model::StandardRole::Mother,
                specific_role: None,
            },
        )]),
    };
    struct Case {
        kind: AdjudicationKind,
        choice: &'static str,
        expected_code: &'static str,
        expected_role: &'static str,
    }
    for case in [
        Case {
            kind: AdjudicationKind::SpeakerIdLowConfidence,
            choice: "{ kind = 'accept-suggested', note = 'authored acceptance' }",
            expected_code: "MOT",
            expected_role: "Mother",
        },
        Case {
            kind: AdjudicationKind::SpeakerIdLowConfidence,
            choice: "{ kind = 'override-mapping', mapping = { MOT = 'rename' }, adult_roles = { MOT = { code = 'INV', tag = 'Investigator' } }, note = 'authored override' }",
            expected_code: "INV",
            expected_role: "Investigator",
        },
        Case {
            kind: AdjudicationKind::SanityScanMisclassification,
            choice: "{ kind = 'override-mapping', mapping = { MOT = 'rename' }, adult_roles = { MOT = { code = 'INV', tag = 'Investigator' } }, note = 'authored override' }",
            expected_code: "INV",
            expected_role: "Investigator",
        },
        Case {
            kind: AdjudicationKind::ParentRoleLookup,
            choice: "{ kind = 'choose-role', adult_roles = { MOT = { code = 'MOT', tag = 'Mother' } }, note = 'authored role choice' }",
            expected_code: "MOT",
            expected_role: "Mother",
        },
    ] {
        // Authored operator/wire controls use real source participants; they
        // make no identity or confidence finding about the recording.
        let data = match case.kind {
            AdjudicationKind::SpeakerIdLowConfidence => PendingKindData::SpeakerIdLowConfidence {
                suggested: suggested.clone(),
            },
            AdjudicationKind::SanityScanMisclassification => {
                PendingKindData::SanityScanMisclassification {
                    suggested: suggested.clone(),
                    reason: "authored review control".into(),
                }
            }
            AdjudicationKind::ParentRoleLookup => PendingKindData::ParentRoleLookup {
                donor_speaker: "MOT".into(),
                speaker_mapping: suggested.mapping.clone(),
            },
        };
        let mut pending = PendingAdjudications {
            entries: vec![PendingEntry {
                session_id: "reference-control".into(),
                created_at: "2026-01-01T00:00:00Z".parse().expect("fixed timestamp"),
                data,
                scores: BTreeMap::new(),
                margin: None,
                threshold_used: None,
                engine: DecisionEngine::Deterministic,
                judgment: None,
            }],
        };
        assert_eq!(pending.entries[0].kind(), case.kind);
        let kind = serde_json::to_string(&case.kind).expect("wire discriminator");
        let script = format!(
            "schema_version = 2\n[[decisions]]\nsession_id = 'reference-control'\nkind = {kind}\nchoice = {}\n",
            case.choice
        );
        let prompter = ScriptedPrompter::from_toml(&script).expect("script admission");
        let mut overrides = OverrideFile::default();
        let outcome = run_adjudication(&mut pending, &mut overrides, prompter, "operator".into())
            .expect("compatible explicit choice");
        assert_eq!(outcome.resolved_count(), 1);
        assert!(pending.entries.is_empty());
        let accepted = overrides
            .get("reference-control")
            .expect("admitted decision");
        assert_eq!(accepted.adult_roles["MOT"].code, case.expected_code);
        assert_eq!(accepted.adult_roles["MOT"].tag.as_str(), case.expected_role);
        let mapping = accepted.to_mapping_spec().expect("typed replay admission");
        let output =
            apply_mapping_chat(source, &mapping).expect("admitted participant declaration");
        let replay = strict_valid(parser.parse_chat_file(&output)).expect("replayed CHAT");
        assert_eq!(replay.utterances().count(), source.utterances().count());
        for (actual, original) in replay.utterances().zip(source.utterances()) {
            let expected_code = if original.main.speaker.as_str() == "MOT" {
                case.expected_code
            } else {
                original.main.speaker.as_str()
            };
            assert_eq!(actual.main.speaker.as_str(), expected_code);
            assert!(actual.main.content.semantic_eq(&original.main.content));
        }
    }
}

/// The scan is a review suggestion, never authority to relabel a speaker.
/// These authored operator controls use unchanged reference CHAT; they do not
/// assert that a child's longer turn is evidence of an actual identity swap.
/// Guards: Advisory scan suggestions require explicit operator acceptance before replay
/// Kind: policy
/// Not a type: Canonical fixtures retain actual source models. SanityScanThreshold admits finite
///   positive policy input. Suggestions remain pending and require an explicit consuming operator
///   decision before mapping replay. Pending schema metadata is fixed in the model. Three source
///   populations pin absence or exact lexical means. Native missing malformed unsupported and
///   invalid-UTF8 queue inputs and invalid-UTF8 scripts must retain their distinct refusal and
///   preservation effects.
/// State: The canonical corpus retains three actual native models. Owned native files qualify queue
///   initialization reads writes staging refusal and invalid-UTF8 script decoding. Scan choices and
///   replay use the shared in-memory decision source and one fixed admitted recorded instant.
/// Concurrency: [talkbank-parser-tests-adjudication-corpus-isolation]
#[test]
fn reference_sanity_scan_requires_operator_acceptance_before_mapping_replay() {
    use talkbank_model::SpeakerCode;
    use talkbank_transform::adjudication::SuggestedSpeakerIdMapping;
    use talkbank_transform::sanity_scan::{SanityScanThreshold, scan_session};
    use talkbank_transform::speaker_id::{MergeOverride, apply_mapping_chat};

    enum ReviewExpectation {
        NoSuggestion,
        SuggestSwap {
            anchor_mean: f64,
            inserted_mean: f64,
        },
    }
    let corpus = ChatCorpus::reference().expect("canonical corpus");
    let parser = TreeSitterParser::new().expect("parser");
    let role = InsertedRoleSpec {
        code: "MOT".to_owned(),
        tag: talkbank_model::StandardRole::Mother,
        specific_role: None,
    };
    let original = MergeOverride::operator_decision(
        BTreeMap::from([
            ("CHI".to_owned(), SpeakerAction::Drop),
            ("MOT".to_owned(), SpeakerAction::Rename),
        ]),
        BTreeMap::from([("MOT".to_owned(), role.clone())]),
        BTreeMap::new(),
        None,
        "operator".to_owned(),
        "2026-01-01T00:00:00Z".parse().expect("fixed timestamp"),
        None,
    );
    for (fixture, expectation) in [
        (
            "core/basic-conversation.cha",
            ReviewExpectation::NoSuggestion,
        ),
        (
            "annotation/groups-regular.cha",
            ReviewExpectation::NoSuggestion,
        ),
        (
            "annotation/groups-phonological.cha",
            ReviewExpectation::SuggestSwap {
                anchor_mean: 5.0,
                inserted_mean: 3.0,
            },
        ),
    ] {
        let source_fixture = reference(&corpus, fixture);
        let file = &source_fixture
            .valid_tree_sitter(&parser)
            .expect("reference syntax");
        let original_wire = serde_json::to_value(&original).expect("original decision");
        let result = scan_session(
            file,
            &original,
            &SpeakerCode::new("CHI"),
            SanityScanThreshold::DEFAULT,
        );
        assert_eq!(
            serde_json::to_value(&original).expect("unchanged decision"),
            original_wire
        );
        match expectation {
            ReviewExpectation::NoSuggestion => assert!(result.is_none(), "{fixture}"),
            ReviewExpectation::SuggestSwap {
                anchor_mean,
                inserted_mean,
            } => {
                let flag = result.expect("nested word counts trigger advisory review");
                assert_eq!(flag.anchor_mean_words, anchor_mean);
                assert_eq!(flag.inserted_mean_words, inserted_mean);
                assert_eq!(
                    flag.suggested_mapping,
                    BTreeMap::from([
                        ("CHI".to_owned(), SpeakerAction::Rename),
                        ("MOT".to_owned(), SpeakerAction::Drop),
                    ])
                );
                assert_eq!(flag.suggested_adult_roles.len(), 1);
                assert_eq!(flag.suggested_adult_roles["CHI"], role);
                assert!(flag.reason.contains("5.00"));
                assert!(flag.reason.contains("3.00"));
                let mut pending = PendingAdjudications {
                    entries: vec![PendingEntry {
                        session_id: fixture.to_owned(),
                        created_at: original.decided_at,
                        data: PendingKindData::SanityScanMisclassification {
                            suggested: SuggestedSpeakerIdMapping {
                                mapping: flag.suggested_mapping,
                                adult_roles: flag.suggested_adult_roles,
                            },
                            reason: flag.reason,
                        },
                        scores: BTreeMap::new(),
                        margin: None,
                        threshold_used: None,
                        engine: DecisionEngine::Deterministic,
                        judgment: None,
                    }],
                };
                // Persisting a pending suggestion still grants no mapping.
                let absent = tempfile::NamedTempFile::new().expect("reserved first-run path");
                let absent_path = absent.path().to_path_buf();
                absent
                    .close()
                    .expect("remove only this test's empty reservation");
                let first_run = PendingAdjudications::read_or_default(&absent_path)
                    .expect("only a missing path admits the initial empty queue");
                assert!(first_run.entries.is_empty());
                assert!(
                    matches!(PendingAdjudications::read(&absent_path),
                    Err(AdjudicationError::FileIo { path, source })
                    if path == absent_path && source.kind() == std::io::ErrorKind::NotFound),
                    "strict read must not silently initialize a missing queue"
                );
                let pending_file = tempfile::NamedTempFile::new().expect("pending file");
                let expected = serde_json::to_value(&pending).expect("pending fields");
                let mut unsupported =
                    toml::Value::try_from(&pending).expect("current wire control");
                unsupported["schema_version"] = toml::Value::Integer(0);
                std::fs::write(
                    pending_file.path(),
                    toml::to_string(&unsupported).expect("external raw version control"),
                )
                .expect("write untrusted bytes without constructing an invalid model");
                for result in [
                    PendingAdjudications::read(pending_file.path()),
                    PendingAdjudications::read_or_default(pending_file.path()),
                ] {
                    assert!(
                        matches!(
                            result,
                            Err(AdjudicationError::UnsupportedSchemaVersion {
                                found: Some(0),
                                supported: PendingAdjudications::CURRENT_SCHEMA_VERSION,
                            })
                        ),
                        "existing unsupported data must not become an empty queue: {result:?}"
                    );
                }
                std::fs::write(pending_file.path(), "schema_version = [")
                    .expect("truncated external queue control");
                for result in [
                    PendingAdjudications::read(pending_file.path()),
                    PendingAdjudications::read_or_default(pending_file.path()),
                ] {
                    assert!(
                        matches!(result, Err(AdjudicationError::Toml(_))),
                        "malformed existing data must not default away: {result:?}"
                    );
                }
                std::fs::write(pending_file.path(), [0xff]).expect("invalid UTF-8 control");
                for result in [
                    PendingAdjudications::read(pending_file.path()),
                    PendingAdjudications::read_or_default(pending_file.path()),
                ] {
                    assert!(
                        matches!(result, Err(AdjudicationError::FileIo { path, source })
                        if path == pending_file.path() && source.kind() == std::io::ErrorKind::InvalidData)
                    );
                }
                assert_eq!(
                    serde_json::to_value(&pending).expect("uncommitted queue"),
                    expected
                );
                pending
                    .write(pending_file.path())
                    .expect("write pending TOML");
                let saved = std::fs::read(pending_file.path()).expect("saved queue bytes");
                // A regular file cannot serve as the parent directory. This
                // portable failing destination is entirely owned by the test;
                // no permission changes or unrelated filesystem paths are used.
                let invalid_destination = pending_file.path().join("queue.toml");
                assert!(
                    matches!(pending.write(&invalid_destination),
                    Err(AdjudicationError::FileIo { path, .. })
                    if path == invalid_destination),
                    "staging failure must identify the requested destination, not invent a temporary path"
                );
                assert_eq!(
                    std::fs::read(pending_file.path()).expect("saved queue survives"),
                    saved
                );
                assert_eq!(
                    serde_json::to_value(&pending).expect("pending request survives"),
                    expected
                );
                pending =
                    PendingAdjudications::read(pending_file.path()).expect("read pending TOML");
                assert_eq!(
                    serde_json::to_value(&pending).expect("restored fields"),
                    expected
                );
                let existing = PendingAdjudications::read_or_default(pending_file.path())
                    .expect("existing queue cannot default away");
                assert_eq!(
                    serde_json::to_value(existing).expect("existing fields"),
                    expected
                );
                assert_eq!(
                    pending.entries[0].kind(),
                    talkbank_transform::adjudication::AdjudicationKind::SanityScanMisclassification
                );
                let mut overrides = OverrideFile::default();
                assert!(overrides.entries.is_empty());
                let decisions_file = tempfile::NamedTempFile::new().expect("decision file");
                assert!(
                    matches!(
                        ScriptedPrompter::read_toml(decisions_file.path()),
                        Err(AdjudicationError::Toml(_))
                    ),
                    "empty script cannot invent decisions"
                );
                std::fs::write(decisions_file.path(), [0xff])
                    .expect("invalid UTF-8 script control");
                assert!(matches!(ScriptedPrompter::read_toml(decisions_file.path()),
                    Err(AdjudicationError::FileIo { path, source })
                    if path == decisions_file.path() && source.kind() == std::io::ErrorKind::InvalidData));
                std::fs::write(decisions_file.path(), format!(
                    "schema_version = 2\n[[decisions]]\nsession_id = {fixture:?}\nkind = \"sanity-scan-misclassification\"\nchoice = {{ kind = \"accept-suggested\", note = \"Authored acceptance control, not an identity inference\" }}\n"
                )).expect("authored operator wire input");
                let prompter = ScriptedPrompter::read_toml(decisions_file.path())
                    .expect("read explicit operator acceptance");
                run_adjudication(
                    &mut pending,
                    &mut overrides,
                    prompter,
                    "operator".to_owned(),
                )
                .expect("explicit acceptance");
                assert!(pending.entries.is_empty());
                let accepted = overrides.get(fixture).expect("accepted decision");
                let mapping = accepted.to_mapping_spec().expect("admitted replay mapping");
                let replay = strict_valid(parser.parse_chat_file(
                    &apply_mapping_chat(file, &mapping).expect("admitted participant declaration"),
                ))
                .expect("replayed CHAT syntax");
                let retained: Vec<_> = file
                    .utterances()
                    .filter(|turn| turn.main.speaker.as_str() == "CHI")
                    .collect();
                assert_eq!(replay.utterances().count(), retained.len());
                for (actual, expected) in replay.utterances().zip(retained) {
                    assert_eq!(actual.main.speaker.as_str(), "MOT");
                    assert!(actual.main.content.semantic_eq(&expected.main.content));
                }
                assert!(
                    scan_session(
                        file,
                        &original,
                        &SpeakerCode::new("CHI"),
                        SanityScanThreshold::new(2.0).expect("finite positive scan threshold")
                    )
                    .is_none()
                );
            }
        }
        // Incomplete or unsupported wire decisions must not manufacture
        // evidence or a role. All identifiers come from the reference headers.
        let mut incomplete = original.clone();
        incomplete.adult_roles.clear();
        assert!(
            scan_session(
                file,
                &incomplete,
                &SpeakerCode::new("CHI"),
                SanityScanThreshold::DEFAULT
            )
            .is_none()
        );
        for action in [SpeakerAction::Drop, SpeakerAction::Rename] {
            let mut unsupported = original.clone();
            unsupported
                .mapping
                .values_mut()
                .for_each(|value| *value = action);
            assert!(
                scan_session(
                    file,
                    &unsupported,
                    &SpeakerCode::new("CHI"),
                    SanityScanThreshold::DEFAULT
                )
                .is_none()
            );
        }
        let mut no_pair = original.clone();
        no_pair.mapping.remove("CHI");
        assert!(
            scan_session(
                file,
                &no_pair,
                &SpeakerCode::new("CHI"),
                SanityScanThreshold::DEFAULT
            )
            .is_none()
        );

        // A successful speaker-removal transform leaves a parseable document,
        // but not the two observed populations required by this heuristic.
        // Exercise each missing side through the real wire/transform/parser
        // path rather than constructing an empty or fictitious AST speaker.
        for removed in ["CHI", "MOT"] {
            let mapping =
                talkbank_transform::speaker_id::parse_mapping_spec(&format!("{removed}=drop"))
                    .expect("explicit speaker-removal control");
            let remaining = strict_valid(parser.parse_chat_file(
                &apply_mapping_chat(file, &mapping).expect("admitted participant declaration"),
            ))
            .expect("speaker removal preserves CHAT syntax");
            let retained: Vec<_> = file
                .utterances()
                .filter(|turn| turn.main.speaker.as_str() != removed)
                .collect();
            assert!(!retained.is_empty(), "control retains the other population");
            assert_eq!(remaining.utterances().count(), retained.len());
            for (actual, expected) in remaining.utterances().zip(retained) {
                assert!(
                    actual.semantic_eq(expected),
                    "removal preserves retained turns and tiers"
                );
            }
            assert!(
                scan_session(
                    &remaining,
                    &original,
                    &SpeakerCode::new("CHI"),
                    SanityScanThreshold::DEFAULT,
                )
                .is_none(),
                "{fixture}: absent {removed} cannot justify a swap"
            );
        }
    }
}

struct PreserveMother;
struct RemoveMother;

struct MotherMapping<State> {
    mapping: talkbank_transform::speaker_id::MappingSpec,
    state: std::marker::PhantomData<State>,
}

impl MotherMapping<PreserveMother> {
    fn admitted() -> &'static Self {
        static INPUT: std::sync::OnceLock<MotherMapping<PreserveMother>> =
            std::sync::OnceLock::new();
        INPUT.get_or_init(|| {
            use talkbank_transform::speaker_id::{SpeakerIdError, parse_mapping_spec};
            let command = "MOT=MOT:Mother";
            let mapping = parse_mapping_spec(command).expect("authored identity mapping");
            let spaced = parse_mapping_spec(" MOT = MOT : Mother ").expect("spaced mapping");
            assert_eq!(spaced, mapping);
            for malformed in [
                String::new(),
                format!("{command},"),
                format!("{command},,{command}"),
                "MOTMOT:Mother".into(),
                "MOT=MOT".into(),
                format!("{command},{command}"),
                format!("{command}, MOT=drop"),
            ] {
                assert!(
                    matches!(
                        parse_mapping_spec(&malformed),
                        Err(SpeakerIdError::InvalidMappingSpec(_))
                    ),
                    "{malformed:?}"
                );
            }
            Self {
                mapping,
                state: std::marker::PhantomData,
            }
        })
    }
}

impl MotherMapping<RemoveMother> {
    fn admitted() -> &'static Self {
        static INPUT: std::sync::OnceLock<MotherMapping<RemoveMother>> = std::sync::OnceLock::new();
        INPUT.get_or_init(|| Self {
            mapping: talkbank_transform::speaker_id::parse_mapping_spec(" MOT = drop ")
                .expect("authored drop command"),
            state: std::marker::PhantomData,
        })
    }
}

/// Actual source/model identity and completed replay computations remain associated.
/// Queue refusal cases borrow this evidence after comparing their actual records.
struct ReferenceReplay<'fixture> {
    _fixture: &'fixture ChatFixture,
    request: PendingEntry,
    identity: &'static MotherMapping<PreserveMother>,
}

impl<'fixture> ReferenceReplay<'fixture> {
    fn admit(fixture: &'fixture ChatFixture, parser: &TreeSitterParser) -> Option<Self> {
        let file = &fixture.valid_tree_sitter(parser).expect("reference syntax");
        if !file
            .utterances()
            .any(|utterance| utterance.main.speaker.as_str() == "MOT")
        {
            return None;
        }
        use talkbank_transform::speaker_id::apply_mapping_chat;
        let identity = MotherMapping::<PreserveMother>::admitted();
        assert_eq!(
            apply_mapping_chat(file, &identity.mapping).expect("identity replay"),
            fixture.source()
        );
        let removal = MotherMapping::<RemoveMother>::admitted();
        let dropped_source = apply_mapping_chat(file, &removal.mapping).expect("speaker removal");
        let dropped =
            strict_valid(parser.parse_chat_file(&dropped_source)).expect("drop preserves syntax");
        let mut remaining = file
            .utterances()
            .filter(|turn| turn.main.speaker.as_str() != "MOT");
        for actual in dropped.utterances() {
            let expected = remaining.next().expect("no fabricated output turn");
            assert!(
                actual.semantic_eq(expected),
                "drop preserves other speakers' turns"
            );
        }
        assert!(remaining.next().is_none(), "every retained turn survives");
        let request = PendingEntry {
            session_id: talkbank_parser_tests::repo_paths::RelPath::under(
                workspace_root(),
                fixture.path(),
            )
            .expect("repository fixture")
            .as_str()
            .to_owned(),
            created_at: "2026-01-01T00:00:00Z"
                .parse()
                .expect("fixed audit timestamp"),
            data: PendingKindData::ParentRoleLookup {
                donor_speaker: "MOT".to_owned(),
                speaker_mapping: BTreeMap::from([("MOT".to_owned(), SpeakerAction::Rename)]),
            },
            scores: BTreeMap::new(),
            margin: None,
            threshold_used: None,
            engine: DecisionEngine::Deterministic,
            judgment: None,
        };
        Some(Self {
            _fixture: fixture,
            request,
            identity,
        })
    }
}

/// Guards: Refused decisions preserve ordered pending work and allow prefix safe resume
/// Kind: policy
/// Not a type: ReferenceReplay privately binds each source-selected request to its actual fixture
///   and completed identity/removal observations. Preserving and removing mapping states have
///   distinct phantom types. Three admitted witnesses form an array and AcceptedPrefix selects only
///   empty first or all. Six authored refusal and retry populations must preserve the exact pending
///   suffix and accepted prefix. Per-outcome records must admit and equal the carried preserving
///   mapping.
/// State: Three immutable native reference fixtures each qualify identity payload and one actual
///   drop-output parse. Typed immutable mapping inputs share wire controls once. Queue refusal and
///   retry use ScriptedPrompter and the same fixed admitted recorded instant. There are no
///   filesystem mutations subprocesses or live-clock observations.
/// Concurrency: [talkbank-parser-tests-adjudication-corpus-isolation]
#[test]
fn reference_adjudication_refusals_preserve_uncommitted_queue_and_resume() {
    enum Refusal {
        Prompt,
        Kind,
        Mapping,
        Trailing,
    }
    #[derive(Clone, Copy)]
    enum AcceptedPrefix {
        Empty,
        First,
        All,
    }

    impl AcceptedPrefix {
        fn count(self) -> usize {
            match self {
                Self::Empty => 0,
                Self::First => 1,
                Self::All => 3,
            }
        }
        fn remaining(self, entries: &[PendingEntry; 3]) -> &[PendingEntry] {
            match self {
                Self::Empty => entries,
                Self::First => &entries[1..],
                Self::All => &[],
            }
        }
    }

    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("canonical corpus");
    let witnesses: Vec<_> = corpus
        .fixtures()
        .iter()
        .filter_map(|fixture| ReferenceReplay::admit(fixture, &parser))
        .take(3)
        .collect();
    let Ok(witnesses): Result<[_; 3], _> = witnesses.try_into() else {
        panic!("three distinct source-backed requests");
    };
    let entries = witnesses.each_ref().map(|witness| witness.request.clone());
    let first = || (entries[0].session_id.clone(), choose_mother_role());
    for (decisions, prefix, refusal) in [
        (vec![], AcceptedPrefix::Empty, Refusal::Prompt),
        (vec![first()], AcceptedPrefix::First, Refusal::Prompt),
        (
            vec![
                first(),
                (entries[2].session_id.clone(), choose_mother_role()),
            ],
            AcceptedPrefix::First,
            Refusal::Prompt,
        ),
        (
            vec![
                first(),
                (
                    entries[1].session_id.clone(),
                    OperatorDecision::AcceptSuggested { note: None },
                ),
            ],
            AcceptedPrefix::First,
            Refusal::Kind,
        ),
        (
            vec![
                first(),
                (
                    entries[1].session_id.clone(),
                    OperatorDecision::ChooseRole {
                        adult_roles: BTreeMap::new(),
                        note: None,
                    },
                ),
            ],
            AcceptedPrefix::First,
            Refusal::Mapping,
        ),
        (
            entries
                .iter()
                .map(|entry| (entry.session_id.clone(), choose_mother_role()))
                .chain(std::iter::once(first()))
                .collect(),
            AcceptedPrefix::All,
            Refusal::Trailing,
        ),
    ] {
        let committed = prefix.count();
        let mut pending = PendingAdjudications {
            entries: entries.to_vec(),
        };
        let mut overrides = OverrideFile::default();
        let prompter = ScriptedPrompter::from_decisions(decisions);
        let error = run_adjudication(&mut pending, &mut overrides, prompter, "operator".into())
            .expect_err("scripted refusal");
        assert!(
            match (refusal, &error) {
                (
                    Refusal::Trailing,
                    AdjudicationError::UnconsumedScriptedDecision { session_id },
                ) => session_id == &entries[0].session_id,
                (Refusal::Prompt, AdjudicationError::PrompterFailed { .. })
                | (Refusal::Kind, AdjudicationError::DecisionKindMismatch { .. }) => true,
                (
                    Refusal::Mapping,
                    AdjudicationError::InvalidDecisionMapping {
                        source:
                            talkbank_transform::speaker_id::SpeakerIdError::OverrideRenameMissingRole {
                                speaker,
                            },
                        ..
                    },
                ) => speaker.as_str() == "MOT",
                _ => false,
            },
            "specific refusal required: {error}"
        );
        assert_eq!(
            serde_json::to_value(&pending.entries).expect("pending wire"),
            serde_json::to_value(prefix.remaining(&entries)).expect("remaining wire"),
            "failed and later entries must survive intact and in order"
        );
        assert_eq!(overrides.entries.len(), committed);
        let accepted = serde_json::to_value(&overrides).expect("accepted prefix wire");
        let retry = ScriptedPrompter::from_decisions(
            pending
                .entries
                .iter()
                .map(|entry| (entry.session_id.clone(), choose_mother_role()))
                .collect(),
        );
        let outcome = run_adjudication(&mut pending, &mut overrides, retry, "operator".into())
            .expect("resume remaining decisions");
        assert_eq!(outcome.resolved_count(), 3 - committed);
        assert!(pending.entries.is_empty());
        assert_eq!(overrides.entries.len(), 3);
        if committed != 0 {
            let resumed = serde_json::to_value(&overrides).expect("resumed wire");
            assert_eq!(
                accepted[&entries[0].session_id],
                resumed[&entries[0].session_id]
            );
        }
        for witness in &witnesses {
            let resolved = overrides
                .get(&witness.request.session_id)
                .expect("resolved session");
            assert_eq!(
                resolved.adult_roles["MOT"].tag,
                talkbank_model::StandardRole::Mother
            );
            assert_eq!(resolved.mapping["MOT"], SpeakerAction::Rename);
            assert_eq!(
                resolved.to_mapping_spec().expect("admit recorded mapping"),
                witness.identity.mapping
            );
        }
    }
}
