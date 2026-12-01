//! Replacement admission over both parsers and the unchecked JSON boundary.

#![allow(clippy::unwrap_used, clippy::panic)]

use talkbank_model::{
    ChatParser, CompletedDiagnostics, ErrorCollector, ErrorFreeChatFile, ParseProduct,
    ParticipantName, ParticipantRole, SpeakerCode, TranscriptName,
};
use talkbank_transform::speaker_id::{
    MappingAssignmentError, MappingSpec, SpeakerAssignment, SpeakerIdError, apply_mapping_chat,
};

enum RejectedField {
    Speaker(&'static str),
    Role(&'static str),
}

fn mapping(code: &str, role: &str, name: Option<&str>) -> MappingSpec {
    MappingSpec::from([(
        SpeakerCode::new("CHI"),
        SpeakerAssignment::Rename {
            code: SpeakerCode::new(code),
            role: ParticipantRole::new(role),
            specific_role: name.map(|name| ParticipantName::new(name).expect("one word")),
        },
    )])
}

// Test concurrency talkbank-parser-tests-speaker-mapping-corpus-isolation: no file writes,
// providers, workers or shared mutable source models.

// Test state talkbank-parser-tests-speaker-mapping-corpus-state: compiled-in canonical source and
// E549 control bytes. Each backend owns its admitted source, decoded model and actual reparsed
// rewrite. All mapping matrices are in-memory.

///
/// Guards: Replacement admission refuses unsafe identities and retains valid Unicode names
/// Kind: boundary
/// Not a type: ErrorFreeDocument is the sealed source capability for mapping admission.
///   AdmittedMapping binds replacement identities and unique final targets to the input
///   declaration. Closed rejected-field payloads derive the candidate and expected category
///   together. CompletedDiagnostics admits actual native observations before filtering errors.
///   Immutable source borrows remove 152 whole-document serialization replays. Fifteen exact
///   hostile speaker, role and name strings must select the corresponding typed refusal through
///   both backends and decoded JSON. Four legal names including multiword and Unicode controls must
///   produce valid real parser output with the exact participant name.
/// State: [talkbank-parser-tests-speaker-mapping-corpus-state]
/// Concurrency: [talkbank-parser-tests-speaker-mapping-corpus-isolation]
#[test]
fn speaker_mapping_admits_replacements_before_rendering() {
    fn check(parser: &impl ChatParser) {
        let source = include_str!("../../../../corpus/reference/core/headers-speaker-info.cha");
        let file = ErrorFreeChatFile::admit(ParseProduct::parse(parser, source)).unwrap();
        let errors = ErrorCollector::new();
        file.document().clone().report(
            talkbank_model::validation::ReportCoverage::new(
                talkbank_model::RuleSelection::new(),
                talkbank_model::validation::AlignmentValidation::Structure,
            ),
            &errors,
            TranscriptName::Anonymous,
        );
        let findings = CompletedDiagnostics::admit(errors.into_vec()).unwrap();
        assert!(
            !findings
                .diagnostics()
                .iter()
                .any(|finding| finding.is_error())
        );
        let decoded = talkbank_model::validation::ValidChatFile::from_json(
            &serde_json::to_string(file.document()).unwrap(),
            talkbank_model::model::TranscriptName::Anonymous,
        )
        .unwrap();
        for document in [
            talkbank_model::ErrorFreeDocument::error_free_ref(
                &talkbank_parser_tests::test_error::valid_copy(&file),
            ),
            talkbank_model::ErrorFreeDocument::error_free_ref(&decoded),
        ] {
            for field in [
                RejectedField::Speaker(""),
                RejectedField::Speaker("A B"),
                RejectedField::Speaker("A:B"),
                RejectedField::Speaker("A|B"),
                RejectedField::Speaker("CHILDREN"),
                RejectedField::Speaker("\n@End"),
                RejectedField::Role(""),
                RejectedField::Role("UnknownRole"),
                RejectedField::Role("Child|extra"),
                RejectedField::Role("Child\n@End"),
            ] {
                let candidate = match field {
                    RejectedField::Speaker(code) => mapping(code, "Child", None),
                    RejectedField::Role(role) => mapping("INV", role, None),
                };
                let error = apply_mapping_chat(&document, &candidate).unwrap_err();
                match (field, error) {
                    (
                        RejectedField::Speaker(_),
                        SpeakerIdError::InvalidAssignment(MappingAssignmentError::Speaker {
                            speaker,
                            ..
                        }),
                    )
                    | (
                        RejectedField::Role(_),
                        SpeakerIdError::InvalidAssignment(MappingAssignmentError::Role {
                            speaker,
                            ..
                        }),
                    ) => {
                        assert_eq!(speaker.as_str(), "CHI");
                    }
                    (_, error) => panic!("wrong refusal: {error:?}"),
                }
            }

            // Joined multiword and Unicode names are legal; replacement
            // admission is not an ASCII-only name policy.
            for name in [
                None,
                Some("First_Investigator"),
                Some("Alex_Marie"),
                Some("Éloïse"),
            ] {
                let output =
                    apply_mapping_chat(&document, &mapping("INV", "Investigator", name)).unwrap();
                let errors = ErrorCollector::new();
                let mut rewritten = parser
                    .parse_chat_file(&output, 0, &errors)
                    .into_option()
                    .unwrap();
                rewritten.report(
                    talkbank_model::validation::ReportCoverage::new(
                        talkbank_model::RuleSelection::new(),
                        talkbank_model::validation::AlignmentValidation::Structure,
                    ),
                    &errors,
                    TranscriptName::Anonymous,
                );
                let findings = CompletedDiagnostics::admit(errors.into_vec()).unwrap();
                assert!(
                    !findings
                        .diagnostics()
                        .iter()
                        .any(|finding| finding.is_error()),
                    "{output}"
                );
                let entry = rewritten
                    .participant_entries()
                    .unwrap()
                    .iter()
                    .find(|entry| entry.speaker_code.as_str() == "INV")
                    .unwrap();
                if let Some(name) = name {
                    assert_eq!(entry.name().map(ParticipantName::as_str), Some(name));
                }
            }
        }
    }
    check(&talkbank_parser::TreeSitterParser::new().unwrap());
    check(&talkbank_parser_re2c::Re2cParser::new());
}

/// E549 forbids repeated declarations, including those introduced by a mapping.
///
/// Guards: Simultaneous mapping admits unique final target declarations
/// Kind: policy
/// Not a type: ErrorFreeDocument is the sealed source capability for mapping admission.
///   AdmittedMapping binds replacement identities and unique final targets to the input
///   declaration. Closed rejected-field payloads derive the candidate and expected category
///   together. CompletedDiagnostics admits actual native observations before filtering errors.
///   Immutable source borrows remove 152 whole-document serialization replays. Actual
///   occupied-target and converging-target source mappings must report the precise CHI MOT
///   collision, while swaps, drops, identity rewrites and irrelevant sources remain accepted
///   through each parser and JSON. Static mapping ownership cannot choose these input-dependent
///   assignment outcomes.
/// State: [talkbank-parser-tests-speaker-mapping-corpus-state]
/// Concurrency: [talkbank-parser-tests-speaker-mapping-corpus-isolation]
#[test]
fn speaker_mapping_binds_unique_targets_to_the_input_declaration() {
    use talkbank_transform::speaker_id::parse_mapping_spec;
    fn check(parser: &impl ChatParser) {
        for source in [
            include_str!("../../../../corpus/reference/core/headers-speaker-info.cha"),
            include_str!("../../../../spec/rules/E549/two-speakers-two-ids.cha"),
        ] {
            let file = ErrorFreeChatFile::admit(ParseProduct::parse(parser, source)).unwrap();
            let errors = ErrorCollector::new();
            file.document().clone().report(
                talkbank_model::validation::ReportCoverage::new(
                    talkbank_model::RuleSelection::new(),
                    talkbank_model::validation::AlignmentValidation::Structure,
                ),
                &errors,
                TranscriptName::Anonymous,
            );
            let findings = CompletedDiagnostics::admit(errors.into_vec()).unwrap();
            assert!(
                !findings
                    .diagnostics()
                    .iter()
                    .any(|finding| finding.is_error())
            );
            let decoded = talkbank_model::validation::ValidChatFile::from_json(
                &serde_json::to_string(file.document()).unwrap(),
                talkbank_model::model::TranscriptName::Anonymous,
            )
            .unwrap();
            for document in [
                talkbank_model::ErrorFreeDocument::error_free_ref(
                    &talkbank_parser_tests::test_error::valid_copy(&file),
                ),
                talkbank_model::ErrorFreeDocument::error_free_ref(&decoded),
            ] {
                for (text, target) in [
                    ("CHI=MOT:Child", "MOT"),
                    ("CHI=INV:Child,MOT=INV:Mother", "INV"),
                    ("MOT=CHI:Mother", "CHI"),
                ] {
                    let candidate = parse_mapping_spec(text).unwrap();
                    match apply_mapping_chat(&document, &candidate).unwrap_err() {
                        SpeakerIdError::InvalidAssignment(
                            MappingAssignmentError::TargetCollision {
                                first,
                                second,
                                target: actual,
                            },
                        ) => {
                            assert_eq!(first.as_str(), "CHI");
                            assert_eq!(second.as_str(), "MOT");
                            assert_eq!(actual.as_str(), target);
                        }
                        other @ (SpeakerIdError::SpeakerRewrite(_)
                        | SpeakerIdError::InvalidAssignment(_)
                        | SpeakerIdError::InvalidMappingSpec(_)
                        | SpeakerIdError::ReferenceMissingAnchor { .. }
                        | SpeakerIdError::DonorTooFewSpeakers { .. }
                        | SpeakerIdError::LowConfidence(_)
                        | SpeakerIdError::SessionIdNotFound { .. }
                        | SpeakerIdError::OverrideRenameMissingRole { .. }
                        | SpeakerIdError::Parse(_)) => {
                            panic!("wrong collision refusal for {text}: {other:?}")
                        }
                    }
                }
                // Judge the simultaneous result, not occupancy of old names.
                for text in [
                    "CHI=MOT:Child,MOT=CHI:Mother",
                    "CHI=MOT:Child,MOT=drop",
                    "CHI=CHI:Child",
                    "CHI=INV:Child,MOT=ADU:Mother",
                    "ZZZ=CHI:Child",
                ] {
                    let output =
                        apply_mapping_chat(&document, &parse_mapping_spec(text).unwrap()).unwrap();
                    let errors = ErrorCollector::new();
                    let mut rewritten = parser
                        .parse_chat_file(&output, 0, &errors)
                        .into_option()
                        .unwrap();
                    rewritten.report(
                        talkbank_model::validation::ReportCoverage::new(
                            talkbank_model::RuleSelection::new(),
                            talkbank_model::validation::AlignmentValidation::Structure,
                        ),
                        &errors,
                        TranscriptName::Anonymous,
                    );
                    let findings = CompletedDiagnostics::admit(errors.into_vec()).unwrap();
                    assert!(
                        !findings
                            .diagnostics()
                            .iter()
                            .any(|finding| finding.is_error()),
                        "{text}"
                    );
                }
            }
        }
    }
    check(&talkbank_parser::TreeSitterParser::new().unwrap());
    check(&talkbank_parser_re2c::Re2cParser::new());
}
