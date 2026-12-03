//! Public transform wire contracts over canonical reference CHAT.

#![allow(clippy::expect_used, clippy::panic)]

use talkbank_model::ParseValidateOptions;
use talkbank_model::ReadChatFile as _;
use talkbank_model::model::{ChatFile, SemanticEq};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::chat_corpus::ChatCorpus;
use talkbank_parser_tests::repo_paths::workspace_root;
use talkbank_parser_tests::test_error::strict_parse;

#[path = "adjudication_corpus.rs"]
mod adjudication_contracts;

#[path = "speaker_identification_corpus.rs"]
mod speaker_identification_contracts;

#[path = "speaker_replacement_corpus.rs"]
mod speaker_replacement_contracts;

#[path = "speaker_mapping_corpus.rs"]
mod speaker_mapping_contracts;

#[path = "alignment_diagnostic_corpus.rs"]
mod alignment_diagnostic_contracts;
#[path = "build_chat_corpus.rs"]
mod build_chat_contracts;
#[path = "cache_corpus.rs"]
mod cache_contracts;
#[path = "catalog_corpus.rs"]
mod catalog_contracts;
#[path = "channel_corpus.rs"]
mod channel_contracts;
#[path = "comment_media_corpus.rs"]
mod comment_media_contracts;
#[path = "coordinated_corpus.rs"]
mod coordinated_contracts;
#[path = "diagnostic_corpus.rs"]
mod diagnostic_contracts;
#[path = "discovery_corpus.rs"]
mod discovery_contracts;
#[path = "transform_file_corpus.rs"]
mod file_contracts;
#[path = "gem_merge_corpus.rs"]
mod gem_merge_contracts;
#[path = "host_redirects_corpus.rs"]
mod host_redirects_contracts;
#[path = "transform_json_corpus.rs"]
mod json_contracts;
#[path = "transform_language_corpus.rs"]
mod language_contracts;
#[path = "marker_chain_corpus.rs"]
mod marker_chain_contracts;
#[path = "merge_corpus.rs"]
mod merge_contracts;
#[path = "pseudonymizer_corpus.rs"]
mod pseudonymizer_contracts;
#[path = "rediarize_corpus.rs"]
mod rediarize_contracts;
#[path = "replacement_admission_corpus.rs"]
mod replacement_admission_contracts;
#[path = "retrace_join_corpus.rs"]
mod retrace_join_contracts;
#[path = "runner_corpus.rs"]
mod runner_contracts;
#[path = "sanitize_corpus.rs"]
mod sanitize_contracts;
#[path = "semantic_diff_corpus.rs"]
mod semantic_diff_contracts;
#[path = "serialization_sink_corpus.rs"]
mod serialization_sink_contracts;
#[path = "source_admission_corpus.rs"]
mod source_admission_contracts;
#[path = "source_edit_from_source.rs"]
mod source_edit_contracts;
#[path = "splice_corpus.rs"]
mod splice_contracts;
#[path = "split_metadata_corpus.rs"]
mod split_metadata_contracts;
#[path = "text_tier_recovery_corpus.rs"]
mod text_tier_recovery_contracts;
#[path = "transform_tier_corpus.rs"]
mod tier_contracts;
#[path = "utterance_split_corpus.rs"]
mod utterance_split_contracts;
#[path = "validation_corpus.rs"]
mod validation_contracts;
#[path = "wor_timing_corpus.rs"]
mod wor_timing_contracts;
#[path = "word_suffix_corpus.rs"]
mod word_suffix_contracts;

// Test concurrency talkbank-parser-tests-transform-corpus-isolation: canonical corpus admission is
// shared immutably. Mutable edits and models belong to the invoking test.

// Test state talkbank-parser-tests-transform-corpus-state: committed reference and spec files are
// read-only. Each native parser, candidate, serializer and finding collector is local.

/// Guards: Header collections preserve ordered payloads through schema and wire
/// Kind: wire
/// Not a type: ParseProduct admission separates recovery-free source from editable or rejected
///   models. Validated owners retain named policy and computed alignment. MediaTimingState and
///   loss-checked Rewrite expose phase-specific capabilities, while external schema and
///   serialization boundaries still consume real bytes. Six authored header documents must
///   serialize to the generated schema, retain ordered language and option tokens, and reject a
///   false line-container payload.
/// State: [talkbank-parser-tests-transform-corpus-state]
/// Concurrency: [talkbank-parser-tests-transform-corpus-isolation]
#[test]
fn reference_header_json_conforms_to_generated_model_schema() {
    use talkbank_model::model::{
        ChatOptionFlags, Header, LanguageCode, LanguageCodes, ParticipantEntries,
    };
    let schema =
        serde_json::to_value(schemars::schema_for!(ChatFile)).expect("model schema serializes");
    let validator = jsonschema::validator_for(&schema).expect("generated schema compiles");
    let parser = TreeSitterParser::new().expect("parser");
    assert!(ChatOptionFlags::new(Vec::new()).is_err());
    let mut collections = [0usize; 3];
    for name in [
        "headers-time-and-types.cha",
        "clock-contexts.cha",
        "headers-recording.cha",
        "headers-media.cha",
        "headers-media-notrans.cha",
        "headers-speaker-info.cha",
    ] {
        let source =
            std::fs::read_to_string(workspace_root().join("corpus/reference/core").join(name))
                .expect("authored header reference");
        let file = strict_parse(parser.parse_chat_file(&source)).expect("reference parses");
        for header in file.headers() {
            let rebuilt = match header.clone() {
                Header::Languages { codes } => {
                    for code in &codes {
                        let spelling = code.as_str();
                        assert_eq!(
                            LanguageCode::try_from(spelling).expect("parsed code"),
                            *code
                        );
                        assert_eq!(
                            LanguageCode::try_from(spelling.to_owned()).expect("owned code"),
                            *code
                        );
                        assert_eq!(AsRef::<str>::as_ref(code), spelling);
                        assert_eq!(std::ops::Deref::deref(code), spelling);
                        assert_eq!(code.is_undetermined(), spelling == "und");
                        // Consumers can query a typed-key index without constructing
                        // another code; Borrow must use the same spelling and hash.
                        let lookup = std::collections::HashMap::from([(code.clone(), spelling)]);
                        assert_eq!(lookup.get(spelling), Some(&spelling));
                    }
                    let preview: Vec<_> = (&codes).into_iter().cloned().collect();
                    let moved: Vec<_> = codes.into_iter().collect();
                    assert_eq!(preview, moved, "borrowed and owned language order agree");
                    collections[0] += 1;
                    Header::Languages {
                        codes: LanguageCodes::new(moved),
                    }
                }
                Header::Participants { entries } => {
                    let moved = entries.into_iter().collect();
                    collections[1] += 1;
                    Header::Participants {
                        entries: ParticipantEntries::new(moved),
                    }
                }
                Header::Options { options } => {
                    let preview: Vec<_> = (&options).into_iter().cloned().collect();
                    // Nonempty by construction: an empty list is refused, so the
                    // rebuild starts from the first flag and pushes the rest.
                    let mut flags = options.into_iter();
                    let first = flags.next().expect("a parsed @Options names an option");
                    let mut rebuilt = ChatOptionFlags::from_flag(first);
                    for flag in flags {
                        rebuilt.push(flag);
                    }
                    assert_eq!(
                        rebuilt.as_slice(),
                        preview.as_slice(),
                        "option order is not a set"
                    );
                    collections[2] += 1;
                    Header::Options { options: rebuilt }
                }
                Header::Utf8
                | Header::Begin
                | Header::End
                | Header::UnparsedLanguages(_)
                | Header::UnparsedParticipants(_)
                | Header::UnparsedID(_)
                | Header::ID(_)
                | Header::EmptyContent(_)
                | Header::Date { .. }
                | Header::Comment { .. }
                | Header::Pid { .. }
                | Header::Media(_)
                | Header::Situation { .. }
                | Header::Types(_)
                | Header::BeginGem { .. }
                | Header::EndGem { .. }
                | Header::LazyGem { .. }
                | Header::Font { .. }
                | Header::Window { .. }
                | Header::ColorWords { .. }
                | Header::Number { .. }
                | Header::RecordingQuality { .. }
                | Header::Transcription { .. }
                | Header::NewEpisode
                | Header::TapeLocation { .. }
                | Header::TimeDuration { .. }
                | Header::TimeStart { .. }
                | Header::Location { .. }
                | Header::RoomLayout { .. }
                | Header::Birth { .. }
                | Header::Birthplace { .. }
                | Header::L1Of { .. }
                | Header::Blank
                | Header::Transcriber { .. }
                | Header::Warning { .. }
                | Header::Unknown { .. }
                | Header::Activities { .. }
                | Header::Bck { .. }
                | Header::Page { .. }
                | Header::Videos { .. }
                | Header::T { .. } => continue,
            };
            assert_eq!(
                &rebuilt, header,
                "public collection construction preserves the complete header"
            );
        }
        let emitted = serde_json::to_string(file.document()).expect("reference model JSON");
        let wire: serde_json::Value = serde_json::from_str(&emitted).expect("schema input");
        let failures: Vec<_> = validator
            .iter_errors(&wire)
            .map(|error| error.to_string())
            .collect();
        assert!(failures.is_empty(), "{name}: {failures:?}");
        // Value is a schema-validation view, not an order-preserving model
        // transport: its object maps may reorder participant keys.
        let decoded: ChatFile =
            talkbank_parser_tests::test_error::json_import(&emitted).expect("model admission");
        if !file.semantic_eq(&decoded) {
            use talkbank_model::{
                SemanticDiff, SemanticDiffContext, SemanticDiffReport, SemanticPath,
            };
            let mut differences = SemanticDiffReport::new(8);
            file.semantic_diff_into(
                &decoded,
                &mut SemanticPath::new(),
                &mut differences,
                &mut SemanticDiffContext::new(),
            );
            panic!("{name}: JSON changed semantics: {differences:?}");
        }

        // This mutates external wire data, not a model: a closed line container
        // must be rejected by both schema validation and model deserialization.
        let mut malformed = wire;
        let lines = malformed
            .get_mut("lines")
            .expect("serialized line container");
        *lines = serde_json::Value::Bool(false);
        assert!(
            !validator.is_valid(&malformed),
            "{name}: schema rejection control"
        );
        assert!(talkbank_parser_tests::test_error::json_import(&(malformed).to_string()).is_err());
    }
    assert!(
        collections.iter().all(|count| *count > 0),
        "language, participant and option witnesses must execute: {collections:?}"
    );
}

/// Guards: Participant names and roles retain independent recovery evidence
/// Kind: boundary
/// Not a type: ParseProduct admission separates recovery-free source from editable or rejected
///   models. Validated owners retain named policy and computed alignment. MediaTimingState and
///   loss-checked Rewrite expose phase-specific capabilities, while external schema and
///   serialization boundaries still consume real bytes. E513 examples containing Ruth and Éva_Marie
///   must preserve valid siblings while missing MOT role selects exact source and refusal.
/// State: [talkbank-parser-tests-transform-corpus-state]
/// Concurrency: [talkbank-parser-tests-transform-corpus-isolation]
#[test]
fn participant_specs_preserve_names_and_retain_valid_siblings() {
    use talkbank_model::model::{Header, TranscriptName};
    use talkbank_model::{ErrorCode, ErrorCollector};

    let parser = TreeSitterParser::new().expect("parser");
    let corpus = workspace_root().join("spec/rules/E513");
    for (example, expected, rejection) in [
        (
            "code-name-and-role.cha",
            vec![("CHI", Some("Ruth"), Some("Target_Child"))],
            None,
        ),
        (
            "named-participants-with-a-joined-multiword-unicode-name.cha",
            vec![
                ("CHI", Some("Ruth"), Some("Target_Child")),
                ("MOT", Some("Éva_Marie"), Some("Mother")),
            ],
            None,
        ),
        (
            "delete-the-second-participant-name-and-role.cha",
            vec![
                ("CHI", Some("Ruth"), Some("Target_Child")),
                ("MOT", None, None),
            ],
            Some(ErrorCode::EmptyParticipantRole),
        ),
    ] {
        let source = std::fs::read_to_string(corpus.join(example))
            .expect("authored participant name/role spec");
        let errors = ErrorCollector::new();
        let file = parser.parse_chat_file_streaming(&source, &errors);
        let diagnostics = errors.into_vec();
        let declarations: Vec<_> = file
            .headers()
            .filter_map(|header| {
                let Header::Participants { entries } = header else {
                    return None;
                };
                Some(entries)
            })
            .collect();
        assert_eq!(declarations.len(), 1, "one surviving declaration header");
        let actual: Vec<_> = declarations[0]
            .iter()
            .map(|entry| {
                (
                    entry.speaker_code.as_str(),
                    entry.name().map(|name| name.as_str()),
                    entry.role().map(|role| role.as_str()),
                )
            })
            .collect();
        assert_eq!(
            actual, expected,
            "{example}: typed entries preserve names and roles"
        );

        match rejection {
            Some(code) => {
                // MOT remains declared; its matching ID cannot invent the
                // missing role or become spuriously orphaned.
                assert_eq!(
                    diagnostics
                        .iter()
                        .map(|error| error.code)
                        .collect::<Vec<_>>(),
                    vec![code]
                );
                let span = diagnostics[0].location.span().expect("located diagnostic");
                assert_eq!(&source[span.start()..span.end()], "MOT");
                // Recovery preserves the first entry without granting proof
                // that this rejected source was a valid transcript.
            }
            None => {
                assert!(diagnostics.is_empty(), "{diagnostics:?}");
                let errors = ErrorCollector::new();
                let admitted = file
                    .into_editable()
                    .expect("clean fixture")
                    .validate_construction(
                        talkbank_model::RuleSelection::new(),
                        &errors,
                        TranscriptName::Anonymous,
                    )
                    .expect("legal participant spec admits validity");
                assert!(errors.is_empty());
                let canonical = admitted
                    .document()
                    .unvalidated_text()
                    .into_unvalidated_string();
                assert_eq!(canonical, source);
                let wire = serde_json::to_string(admitted.document()).expect("model JSON");
                let decoded: ChatFile = talkbank_parser_tests::test_error::json_import(&wire)
                    .expect("model JSON admission");
                assert!(admitted.document().semantic_eq(&decoded));
                let reparsed = strict_parse(parser.parse_chat_file(&canonical))
                    .expect("serialized participant names parse");
                assert!(admitted.document().semantic_eq(&reparsed));
            }
        }
    }
}

/// Guards: participant separator normalization retains both declarations and stable output
/// Kind: transcript
/// Not a type: Admitted participant values cannot establish whether serialization emits the canonical separator spacing or whether parsing that output preserves the complete source semantics.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn participant_spacing_spec_normalizes_without_losing_entries() {
    use talkbank_model::{ErrorCollector, model::TranscriptName};
    let source = talkbank_parser_tests::repo_paths::spec_example(
        "rules/E506/space-before-participant-comma.cha",
    );
    let parser = TreeSitterParser::new().expect("parser");
    let parsed =
        strict_parse(parser.parse_chat_file(&source)).expect("spacing requires no recovery");
    let errors = ErrorCollector::new();
    let admitted = parsed
        .align()
        .validated(
            talkbank_model::RuleSelection::new(),
            &errors,
            TranscriptName::Anonymous,
        )
        .expect("both declared speakers remain valid");
    assert!(errors.is_empty());
    assert_eq!(admitted.document().all_participants().len(), 2);
    let canonical = admitted
        .document()
        .unvalidated_text()
        .into_unvalidated_string();
    assert_ne!(
        canonical, source,
        "optional separator whitespace is normalized"
    );
    assert!(canonical.contains("@Participants:\tCHI Target_Child, MOT Mother\n"));
    let reparsed =
        strict_parse(parser.parse_chat_file(&canonical)).expect("canonical output parses");
    assert!(
        admitted.document().semantic_eq(&reparsed),
        "normalization preserves participant roles, codes and all transcript content"
    );
    assert_eq!(
        reparsed.unvalidated_text().into_unvalidated_string(),
        canonical,
        "canonical spelling is stable"
    );
}

/// Guards: Internal bullets establish the linked media capability
/// Kind: policy
/// Not a type: ParseProduct admission separates recovery-free source from editable or rejected
///   models. Validated owners retain named policy and computed alignment. MediaTimingState and
///   loss-checked Rewrite expose phase-specific capabilities, while external schema and
///   serialization boundaries still consume real bytes. E544's bullet-on-main-tier example contains only internal timing and
///   must become Timed, while E752_2 with the same timing and absent media must select
///   MissingMedia.
/// State: [talkbank-parser-tests-transform-corpus-state]
/// Concurrency: [talkbank-parser-tests-transform-corpus-isolation]
#[test]
fn internal_bullet_spec_enters_linked_media_state() {
    use talkbank_transform::media_timing::{MediaTimingState, reconcile_media_timing};

    // E544's legal control establishes that an internal main-tier bullet is
    // timing evidence, even with no utterance-final or dependent-tier bullet.
    let input =
        talkbank_parser_tests::repo_paths::spec_example("rules/E544/bullet-on-main-tier.cha");
    let parser = TreeSitterParser::new().expect("parser");
    let original = strict_parse(parser.parse_chat_file(&input)).expect("legal spec parses");
    let reconciled = reconcile_media_timing(original.edit_copy()).expect("usable linked media");
    assert!(
        matches!(reconciled, MediaTimingState::Timed(_)),
        "internal timing must produce the linked-media capability"
    );
    assert!(
        original.semantic_eq(reconciled.as_chat_file()),
        "already linked media must preserve semantics"
    );

    // The companion E752 mutation removes the declaration but keeps the same
    // internal timing: it must refuse, not certify an untimed document.
    let missing = std::fs::read_to_string(
        workspace_root().join("spec/rules/E752/bullet-inside-the-utterance.cha"),
    )
    .expect("canonical missing-media spec");
    let missing = strict_parse(parser.parse_chat_file(&missing)).expect("spec parses");
    assert!(matches!(
        reconcile_media_timing(missing.into_editable()),
        Err(talkbank_transform::media_timing::MediaTimingError::MissingMedia)
    ));
}

/// Guards: Required validation retains authored transcript name claims
/// Kind: policy
/// Not a type: ParseProduct admission separates recovery-free source from editable or rejected
///   models. Validated owners retain named policy and computed alignment. MediaTimingState and
///   loss-checked Rewrite expose phase-specific capabilities, while external schema and
///   serialization boundaries still consume real bytes. The E531 manifest supplies the exact
///   anonymous or named identity and expected diagnostic claim across accepted and rejected media
///   specimens.
/// State: [talkbank-parser-tests-transform-corpus-state]
/// Concurrency: [talkbank-parser-tests-transform-corpus-isolation]
#[test]
fn media_name_specs_keep_authored_identity_through_required_validation() {
    use talkbank_model::ErrorCollector;

    use talkbank_parser_tests::example_claims::ExampleDirectory;

    let page = ExampleDirectory::rule(talkbank_model::ErrorCode::MediaFilenameMismatch)
        .expect("the E531 rule page");
    let parser = TreeSitterParser::new().expect("parser");
    let mut outcomes = [0; 2];
    for row in page.examples() {
        let fixture = row.file().display();
        let input = row.read().expect("media-name example");
        // The transcript name E531 compares the `@Media` name with.
        let name = row.transcript_name();
        let errors = ErrorCollector::new();
        let result = talkbank_transform::parse_validated_with_parser(
            &parser,
            &input,
            talkbank_model::RuleSelection::new(),
            name,
            &errors,
        );
        let diagnostics = errors.to_vec();
        assert!(
            row.claim()
                .holds_for(|code| diagnostics.iter().any(|error| error.code == code)),
            "authored name/claim: {fixture} {diagnostics:?}"
        );
        match result {
            Ok(accepted) => {
                assert!(
                    !row.claim().invalidates(),
                    "accepted a violation: {fixture}"
                );
                assert!(!errors.has_errors());
                assert_eq!(accepted.name(), name);
                outcomes[0] += 1;
            }
            Err(talkbank_transform::ValidatedParseError::Validation(failure)) => {
                assert!(
                    row.claim().invalidates(),
                    "refused a valid example: {fixture}"
                );
                assert_eq!(failure.name(), name);
                assert!(errors.has_errors());
                outcomes[1] += 1;
            }
            Err(error) => panic!("media-name examples must parse cleanly: {fixture} {error}"),
        }
    }
    assert!(
        outcomes.iter().all(|count| *count > 0),
        "media-name specs need both admission and refusal: {outcomes:?}"
    );
}

/// Guards: Media reconciliation selects authored timing states and stable output
/// Kind: policy
/// Not a type: ParseProduct admission separates recovery-free source from editable or rejected
///   models. Validated owners retain named policy and computed alignment. MediaTimingState and
///   loss-checked Rewrite expose phase-specific capabilities, while external schema and
///   serialization boundaries still consume real bytes. Eight E544, E531, E552, E535 and E536
///   specimens distinguish untimed correspondence from actual bullets and require exact stable
///   serialized states.
/// State: [talkbank-parser-tests-transform-corpus-state]
/// Concurrency: [talkbank-parser-tests-transform-corpus-isolation]
#[test]
fn media_specs_reconcile_recorded_timing_without_inventing_it() {
    use talkbank_transform::media_timing::{MediaTimingState, reconcile_media_timing};

    enum ExpectedTiming {
        Untimed,
        Linked,
    }
    let parser = TreeSitterParser::new().expect("parser");
    use talkbank_parser_tests::repo_paths::spec_example;
    // E544's correspondence-only %wor is not timing. E552's two examples
    // carry real timing on distinct surfaces and require removing unlinked.
    for (fixture, input, expected) in [
        (
            "rules/E544/audio-without-timing",
            spec_example("rules/E544/audio-without-timing.cha"),
            ExpectedTiming::Untimed,
        ),
        (
            "rules/E544/wor-tier-without-timing",
            spec_example("rules/E544/wor-tier-without-timing.cha"),
            ExpectedTiming::Untimed,
        ),
        (
            "rules/E544/missing-media",
            spec_example("rules/E544/missing-media.cha"),
            ExpectedTiming::Untimed,
        ),
        (
            "rules/E531/media_sample",
            spec_example("rules/E531/media_sample.cha"),
            ExpectedTiming::Untimed,
        ),
        (
            "rules/E552/bullet-on-main-tier",
            spec_example("rules/E552/bullet-on-main-tier.cha"),
            ExpectedTiming::Linked,
        ),
        (
            "rules/E552/bullet-on-wor-tier",
            spec_example("rules/E552/bullet-on-wor-tier.cha"),
            ExpectedTiming::Linked,
        ),
        (
            "rules/E535/audio-media-type",
            spec_example("rules/E535/audio-media-type.cha"),
            ExpectedTiming::Linked,
        ),
        (
            "rules/E536/no-media-status",
            spec_example("rules/E536/no-media-status.cha"),
            ExpectedTiming::Linked,
        ),
    ] {
        let original = strict_parse(parser.parse_chat_file(&input)).expect("spec parses cleanly");
        let reconciled = reconcile_media_timing(original.edit_copy()).expect("reconcilable media");
        match (&expected, &reconciled) {
            (ExpectedTiming::Untimed, MediaTimingState::Untimed(file)) => {
                assert!(
                    original.semantic_eq(file.as_chat_file()),
                    "untimed preservation: {fixture}"
                );
            }
            (ExpectedTiming::Linked, MediaTimingState::Timed(file)) => {
                assert!(
                    file.as_chat_file()
                        .media_header()
                        .expect("linked media")
                        .status
                        .is_none()
                );
            }
            _ => panic!("wrong timing capability: {fixture}: {reconciled:?}"),
        }
        // These specimens carry other validation errors, so the reconciled
        // model is not a writable transcript; its lines are observed instead.
        let reconciled_text = reconciled
            .as_chat_file()
            .unvalidated_text()
            .into_unvalidated_string();
        let reparsed = strict_parse(parser.parse_chat_file(&reconciled_text))
            .expect("reconciled CHAT parses cleanly");
        assert!(
            reconciled.as_chat_file().semantic_eq(&reparsed),
            "wire semantics: {fixture}"
        );
        let repeated =
            reconcile_media_timing(reparsed.into_editable()).expect("reconciliation is stable");
        assert_eq!(
            reconciled_text,
            repeated
                .as_chat_file()
                .unvalidated_text()
                .into_unvalidated_string(),
            "idempotence: {fixture}"
        );
    }
}

/// Guards: Unsupported media declarations retain typed refusal payloads
/// Kind: boundary
/// Not a type: ParseProduct admission separates recovery-free source from editable or rejected
///   models. Validated owners retain named policy and computed alignment. MediaTimingState and
///   loss-checked Rewrite expose phase-specific capabilities, while external schema and
///   serialization boundaries still consume real bytes. The E501 duplicate declaration, badtype and
///   badstatus bytes must select the specified count or original lexical refusal value.
/// State: [talkbank-parser-tests-transform-corpus-state]
/// Concurrency: [talkbank-parser-tests-transform-corpus-isolation]
#[test]
fn timed_media_spec_mutations_refuse_ambiguous_or_unsupported_declarations() {
    use talkbank_model::model::{MediaStatus, MediaType};
    use talkbank_parser_tests::repo_paths::spec_example;
    use talkbank_transform::media_timing::{MediaTimingError, reconcile_media_timing};

    let parser = TreeSitterParser::new().expect("parser");
    for (fixture, input, expected) in [
        (
            "rules/E501/second-media-timed",
            spec_example("rules/E501/second-media-timed.cha"),
            MediaTimingError::MultipleMedia { count: 2 },
        ),
        (
            "rules/E535/unsupported-media-type",
            spec_example("rules/E535/unsupported-media-type.cha"),
            MediaTimingError::UnusableMediaType {
                media_type: MediaType::try_new("badtype").expect("nonblank"),
            },
        ),
        (
            "rules/E536/unsupported-media-status",
            spec_example("rules/E536/unsupported-media-status.cha"),
            MediaTimingError::IncompatibleMediaStatus {
                status: MediaStatus::try_new("badstatus").expect("nonblank"),
            },
        ),
    ] {
        let parsed =
            strict_parse(parser.parse_chat_file(&input)).expect("mutation retains valid syntax");
        let refusal = reconcile_media_timing(parsed.into_editable())
            .expect_err("ambiguous or unsupported declaration cannot link timing");
        assert_eq!(
            refusal, expected,
            "typed refusal preserves authored value: {fixture}"
        );
    }
}

/// Guards: Validation adapters retain completed findings and refusal phases
/// Kind: contract
/// Not a type: ParseProduct admission separates recovery-free source from editable or rejected
///   models. Validated owners retain named policy and computed alignment. MediaTimingState and
///   loss-checked Rewrite expose phase-specific capabilities, while external schema and
///   serialization boundaries still consume real bytes. Actual spec bytes must agree across
///   required, streamed and raw-model APIs for both alignment policies, preserving speaker-ID
///   refusal receipts and parse-only selection.
/// State: [talkbank-parser-tests-transform-corpus-state]
/// Concurrency: [talkbank-parser-tests-transform-corpus-isolation]
#[test]
fn spec_validation_preserves_admission_and_streamed_evidence() {
    use talkbank_model::model::TranscriptName;
    use talkbank_model::validation::{AlignmentValidation, ReportCoverage};
    use talkbank_model::{CheckLevel, ErrorCollector, ParseRefusal, RuleSelection};
    use talkbank_transform::{PipelineError, ValidatedParseError};

    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::specification().expect("canonical spec fixtures");
    let mut outcomes = [0; 3];
    let mut model_outcomes = [0; 2];
    for fixture in corpus.fixtures() {
        for alignment in [
            AlignmentValidation::Structure,
            AlignmentValidation::IncludeTierAlignment,
        ] {
            let coverage = ReportCoverage::new(RuleSelection::new(), alignment);
            let policy = RuleSelection::new();
            let options = match alignment {
                AlignmentValidation::Structure => ParseValidateOptions::default().with_validation(),
                AlignmentValidation::IncludeTierAlignment => {
                    ParseValidateOptions::default().with_alignment()
                }
            };
            assert_eq!(options.level(), CheckLevel::Validate(alignment));
            let explicit = ParseValidateOptions::default()
                .with_level(CheckLevel::Validate(alignment))
                .with_validation();
            assert_eq!(explicit.validation_policy(), Some(coverage));
            let admitted_errors = ErrorCollector::new();
            let admitted = talkbank_transform::parse_validated_with_parser(
                &parser,
                fixture.source(),
                policy,
                TranscriptName::Anonymous,
                &admitted_errors,
            );
            let streamed_errors = ErrorCollector::new();
            let streamed = talkbank_transform::parse_and_validate_streaming_with_parser(
                &parser,
                fixture.source(),
                options,
                &streamed_errors,
            );
            assert_eq!(
                streamed_errors.to_vec(),
                admitted_errors.to_vec(),
                "streamed evidence: {} {alignment:?}",
                fixture.path().display()
            );
            // The model-only entry point accepts an existing document, not
            // parser admission. Compare its complete output with an explicit
            // policy on that same document, including recovered documents.
            let document = match &admitted {
                Ok(accepted) => Some(accepted.document()),
                Err(ValidatedParseError::Validation(failure)) => Some(failure.document()),
                Err(ValidatedParseError::Refused(
                    ParseRefusal::ParseErrors(_) | ParseRefusal::Internal(_),
                )) => None,
                Err(ValidatedParseError::Refused(ParseRefusal::UnreportedRecovery(recovered))) => {
                    panic!(
                        "parser defect: kept {} without an error: {}",
                        recovered.recovery(),
                        fixture.path().display()
                    )
                }
            };
            if let Some(document) = document {
                let before = document.unvalidated_text().into_unvalidated_string();
                let mut direct = document.clone();
                let expected = ErrorCollector::new();
                direct.report(coverage, &expected, TranscriptName::Anonymous);
                let expected = expected.into_vec();
                model_outcomes[usize::from(!expected.is_empty())] += 1;
                // A report never edits the transcript.
                assert_eq!(direct.unvalidated_text().into_unvalidated_string(), before);
                // Strict rule selection alone does not enable validation, and
                // explicitly downgrading an aligned request skips it.
                for skipped in [
                    ParseValidateOptions::default().with_strict_linkers(),
                    explicit.with_level(CheckLevel::ParseOnly),
                ] {
                    assert_eq!(skipped.level(), CheckLevel::ParseOnly);
                    assert_eq!(skipped.validation_policy(), None);
                }
            }
            if let (Err(admission), Err(pipeline)) = (&admitted, &streamed) {
                use talkbank_transform::speaker_id::{
                    RecordedSpeakerIdentificationAttempt, RecordedSpeakerIdentificationInput,
                };
                // The admission failure owns the expected diagnostics. The
                // speaker-id wire adapter consumes the independent pipeline
                // result; neither may turn invalid CHAT into a lexical score.
                let (phase, diagnostics) = match admission {
                    ValidatedParseError::Refused(ParseRefusal::ParseErrors(product)) => {
                        ("parse", product.diagnostics())
                    }
                    ValidatedParseError::Refused(ParseRefusal::Internal(refusal)) => {
                        ("internal_failure", refusal.failure().diagnostics())
                    }
                    ValidatedParseError::Validation(failure) if failure.has_incomplete_parse() => {
                        ("incomplete_validation", failure.diagnostics())
                    }
                    ValidatedParseError::Validation(failure) => {
                        ("validation", failure.diagnostics())
                    }
                    ValidatedParseError::Refused(ParseRefusal::UnreportedRecovery(recovered)) => {
                        panic!(
                            "parser defect: kept {} without an error: {}",
                            recovered.recovery(),
                            fixture.path().display()
                        )
                    }
                };
                let expected_codes: Vec<_> = diagnostics
                    .iter()
                    .map(|diagnostic| diagnostic.code.to_string())
                    .collect();
                for (input, label) in [
                    (RecordedSpeakerIdentificationInput::Donor, "donor"),
                    (RecordedSpeakerIdentificationInput::Reference, "reference"),
                ] {
                    let record =
                        RecordedSpeakerIdentificationAttempt::input_rejected(input, pipeline);
                    let wire = serde_json::to_value(record).expect("rejected input evidence wire");
                    assert_eq!(wire["schema_version"], 1);
                    assert_eq!(wire["outcome"], "input_rejected");
                    assert_eq!(wire["input"], label);
                    assert_eq!(wire["failure_kind"], phase);
                    assert_eq!(wire["diagnostic_codes"], serde_json::json!(expected_codes));
                    assert!(
                        wire.get("match_report").is_none(),
                        "no match without admitted inputs"
                    );
                }
            }
            match (admitted, streamed) {
                (Ok(accepted), Ok(model)) => {
                    assert_eq!(accepted.rules(), policy);
                    assert!(!admitted_errors.has_errors());
                    assert!(
                        accepted
                            .document()
                            .lines()
                            .semantic_eq(model.document().lines()),
                        "accepted model: {}",
                        fixture.path().display()
                    );
                    outcomes[0] += 1;
                }
                (
                    Err(ValidatedParseError::Refused(ParseRefusal::ParseErrors(product))),
                    Err(PipelineError::Parse(errors)),
                ) => {
                    assert_eq!(product.diagnostics(), errors.errors.as_slice());
                    assert!(
                        admitted_errors.has_errors(),
                        "parse refusal needs evidence: {}",
                        fixture.path().display()
                    );
                    outcomes[1] += 1;
                }
                (
                    Err(ValidatedParseError::Validation(failure)),
                    Err(PipelineError::Validation(errors)),
                ) => {
                    assert_eq!(failure.rules(), policy);
                    assert!(!failure.has_incomplete_parse());
                    assert_eq!(failure.diagnostics(), errors.as_slice());
                    outcomes[2] += 1;
                }
                (
                    Err(ValidatedParseError::Validation(failure)),
                    Err(PipelineError::IncompleteValidation(other)),
                ) => {
                    assert!(failure.has_incomplete_parse());
                    assert_eq!(failure.rules(), other.rules());
                    assert_eq!(failure.diagnostics(), other.diagnostics());
                    assert!(failure.document().semantic_eq(other.document()));
                    outcomes[2] += 1;
                }
                (admitted, streamed) => panic!(
                    "admission differs: {} {alignment:?}: {admitted:?} / {streamed:?}",
                    fixture.path().display()
                ),
            }
        }
    }
    assert!(
        outcomes.iter().all(|count| *count > 0),
        "spec corpus must witness acceptance and both rejection phases: {outcomes:?}"
    );
    assert!(
        model_outcomes.iter().all(|count| *count > 0),
        "model-only dispatch needs clean and diagnostic outcomes: {model_outcomes:?}",
    );
}

/// Guards: Normalization retains canonical model semantics and stable output
/// Kind: wire
/// Not a type: ParseProduct admission separates recovery-free source from editable or rejected
///   models. Validated owners retain named policy and computed alignment. MediaTimingState and
///   loss-checked Rewrite expose phase-specific capabilities, while external schema and
///   serialization boundaries still consume real bytes. The reference population must survive
///   loss-checked normalization, independent output parsing and a stable second normalization pass.
/// State: [talkbank-parser-tests-transform-corpus-state]
/// Concurrency: [talkbank-parser-tests-transform-corpus-isolation]
#[test]
fn reference_normalization_preserves_models_and_is_idempotent() {
    use talkbank_model::model::TranscriptName;
    use talkbank_transform::NormalizationSource;

    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("canonical reference corpus");
    for fixture in corpus.fixtures() {
        let original = strict_parse(parser.parse_chat_file(fixture.source()))
            .expect("reference parses cleanly");
        // Rewrite is the public admission capability for loss-checked output.
        // Do not bypass it by serializing a model directly in this workflow.
        let source =
            NormalizationSource::new(fixture.source(), TranscriptName::for_path(fixture.path()));
        let rewrite = talkbank_transform::normalize_chat(source)
            .unwrap_or_else(|error| panic!("normalize {}: {error}", fixture.path().display()));
        let reparsed = strict_parse(parser.parse_chat_file(rewrite.text()))
            .expect("normalized reference parses cleanly");
        assert!(
            original.semantic_eq(&reparsed),
            "semantics: {}",
            fixture.path().display()
        );
        let repeated_source =
            NormalizationSource::new(rewrite.text(), TranscriptName::for_path(fixture.path()));
        let repeated = talkbank_transform::normalize_chat(repeated_source)
            .expect("normalized output remains rewritable");
        assert_eq!(
            repeated.text(),
            rewrite.text(),
            "idempotence: {}",
            fixture.path().display()
        );
    }
}

/// Guards: language retagging is reversible or refuses without partial changes.
/// Kind: policy
/// Not a type: Closed language code types do not determine whether a concrete span or mixed-marker notation is supported or whether two successive admitted rewrites preserve the original semantics.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn reference_language_retagging_is_reversible_or_refuses_atomically() {
    use talkbank_model::model::LanguageCode;
    use talkbank_transform::retag_language::{RetagRefusal, retag_language};

    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("canonical reference corpus");
    let temporary = LanguageCode::new("qaa").expect("nonempty language code");
    let probe_target = LanguageCode::new("qab").expect("nonempty language code");
    let mut accepted = 0;
    let mut refused = 0;
    for fixture in corpus.fixtures() {
        let original = strict_parse(parser.parse_chat_file(fixture.source()))
            .expect("reference parses cleanly");
        // Establish a collision-free temporary name over the transform's
        // complete supported domain, including undeclared word markers.
        let mut probe = original.edit_copy();
        let probe_stats = retag_language(&mut probe, &temporary, &probe_target)
            .expect("temporary code absent from unsupported spans");
        assert!(
            probe_stats.is_empty(),
            "temporary-name collision: {}",
            fixture.path().display()
        );
        assert!(original.semantic_eq(&probe));
        for from in original
            .language_declaration()
            .expect("admitted declaration")
            .iter()
        {
            let mut unchanged = original.edit_copy();
            let identity = retag_language(&mut unchanged, from, from)
                .expect("identity retagging needs no unsupported-span rewrite");
            assert!(
                identity.is_empty(),
                "identity retagging must report no changes"
            );
            assert!(
                original.semantic_eq(&unchanged),
                "identity must preserve declarations and content"
            );
            let mut renamed = original.edit_copy();
            match retag_language(&mut renamed, from, &temporary) {
                Ok(stats) => {
                    assert!(stats.declarations > 0, "declared source must move");
                    let restored_stats = retag_language(&mut renamed, &temporary, from)
                        .expect("supported rename must be reversible");
                    assert_eq!(
                        stats,
                        restored_stats,
                        "notation counts: {}",
                        fixture.path().display()
                    );
                    assert!(
                        original.semantic_eq(&renamed),
                        "inverse semantics: {}",
                        fixture.path().display()
                    );
                    accepted += 1;
                }
                Err(RetagRefusal::Declaration(reason)) => {
                    panic!("valid reference declaration rejected: {reason}")
                }
                // A fresh code merges with nothing, and every source here is
                // declared: neither shortcut meaning nor an undeclared scope
                // can refuse it.
                Err(
                    refusal
                    @ (RetagRefusal::ShortcutMeaningChanges | RetagRefusal::UndeclaredScope),
                ) => {
                    panic!(
                        "fresh-code retag refused: {refusal:?}: {}",
                        fixture.path().display()
                    )
                }
                Err(RetagRefusal::NamesCodeInSpan | RetagRefusal::NamesCodeInMixedMarker) => {
                    assert!(
                        original.semantic_eq(&renamed),
                        "refusal must be atomic: {}",
                        fixture.path().display()
                    );
                    refused += 1;
                }
            }
        }
    }
    assert!(
        accepted > 0,
        "reference corpus must exercise successful retagging"
    );
    assert!(
        refused > 0,
        "reference corpus must exercise unsupported-notation refusal"
    );
}

/// Guards: Language retagging rewrites the declaration, utterance scopes and
///   explicit word markers to produce the independently validated bytes, and a
///   retag of the primary language keeps its position and removes the scope that
///   would name the new primary (E780).
/// Kind: policy
/// Not a type: Consuming validation permits editing only the admitted source.
///   The authored scopes and replacement code still determine the exact
///   output and edit counts, including spellings that resemble a code and the
///   declaration order that decides which scope names the language in force.
/// State: Two authored reference pairs with shared native parse evidence.
/// Concurrency: Immutable fixtures are cached once; the repair owns its edit.
#[test]
fn language_retagging_matches_authored_reference_output() {
    use talkbank_model::model::LanguageCode;
    use talkbank_transform::retag_language::{RetagStats, retag_language};

    let root = workspace_root().join("corpus/reference/word-features");
    let corpus = ChatCorpus::reference().expect("authored reference corpus");
    let parser = TreeSitterParser::new().expect("parser");
    for (source, target, expected_stats) in [
        (
            "retag-source.cha",
            "retag-expected.cha",
            RetagStats {
                declarations: 1,
                id_languages: 1,
                utterance_scopes: 1,
                utterance_scopes_removed: 0,
                word_markers: 3,
            },
        ),
        (
            "retag-primary-source.cha",
            "retag-primary-expected.cha",
            RetagStats {
                declarations: 1,
                id_languages: 1,
                utterance_scopes: 0,
                utterance_scopes_removed: 1,
                word_markers: 0,
            },
        ),
    ] {
        let source = corpus.fixture(&root.join(source)).expect("authored source");
        let target = corpus.fixture(&root.join(target)).expect("authored target");
        let mut actual = source
            .valid_tree_sitter(&parser)
            .expect("source passes required validation")
            .into_editable();
        let expected = target
            .valid_tree_sitter(&parser)
            .expect("target passes required validation");
        let stats = retag_language(
            &mut actual,
            &LanguageCode::new("sun").expect("source code"),
            &LanguageCode::new("fin").expect("target code"),
        )
        .expect("all authored notations supported");
        assert_eq!(stats, expected_stats);
        assert_eq!(
            actual.unvalidated_text().into_unvalidated_string(),
            expected.unvalidated_text().into_unvalidated_string()
        );
    }
}

/// Guards: Regenerated tier entries preserve ordering
/// Kind: policy
/// Not a type: ParseProduct admission separates recovery-free source from editable or rejected
///   models. Validated owners retain named policy and computed alignment. MediaTimingState and
///   loss-checked Rewrite expose phase-specific capabilities, while external schema and
///   serialization boundaries still consume real bytes. Source-derived MOR, GRA, WOR and user tiers
///   must replace their original payload or append while retaining all neighbors.
/// State: [talkbank-parser-tests-transform-corpus-state]
/// Concurrency: [talkbank-parser-tests-transform-corpus-isolation]
#[test]
fn reference_regenerated_tiers_replace_in_place_or_append_cleanly() {
    use talkbank_model::model::DependentTier;
    use talkbank_transform::dependent_tiers::replace_or_add_tier;

    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("canonical reference corpus");
    let mut witnessed = [0; 4];
    for fixture in corpus.fixtures() {
        let file =
            strict_parse(parser.parse_chat_file(fixture.source())).expect("reference parses");
        for utterance in file.utterances() {
            for (index, entry) in utterance.dependent_tiers.iter().enumerate() {
                // Only the helper's documented regeneration families.
                let family = if let DependentTier::Mor(_) = &entry.tier {
                    0
                } else if let DependentTier::Gra(_) = &entry.tier {
                    1
                } else if let DependentTier::Wor(_) = &entry.tier {
                    2
                } else if let DependentTier::UserDefined(_) = &entry.tier {
                    3
                } else {
                    continue;
                };
                let mut replaced = utterance.dependent_tiers.clone();
                replace_or_add_tier(&mut replaced, entry.tier.clone());
                assert_eq!(
                    replaced,
                    utterance.dependent_tiers,
                    "identity replacement preserves order and provenance: {}",
                    fixture.path().display()
                );

                let mut appended = utterance.dependent_tiers.clone();
                let removed = appended.remove(index);
                let retained = appended.clone();
                replace_or_add_tier(&mut appended, removed.tier.clone());
                assert_eq!(appended.len(), retained.len() + 1);
                assert_eq!(&appended[..retained.len()], retained.as_slice());
                let last = appended.last().expect("newly appended entry");
                assert_eq!(last.tier, removed.tier);
                witnessed[family] += 1;
            }
        }
    }
    assert!(
        witnessed.iter().all(|count| *count > 0),
        "reference corpus must exercise all regeneration families: {witnessed:?}"
    );
}
