// Test code: the panic-family clippy lints are relaxed by policy
// (assertions and fixture unwraps are the testing idiom); the
// workspace [lints] table holds production code to deny.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo,
    clippy::unimplemented
)]

//! Tests for `ChatFile::declared_speakers`.
//!
//! The property under test is that the `@Participants` header, not the `@ID`
//! join, decides who is in a transcript. It needs a real parse to be
//! meaningful, since the divergence between the two is created by the parser's
//! participant builder rather than by anything a hand-built model would
//! reproduce, so it lives here rather than in `talkbank-model`.
//!
//! Parse idiom (inherent `parse_chat_file`, not the trait method of the same
//! name): see the header of `utterance_containment.rs`.

use talkbank_model::model::ReadChatFile;
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::test_error::ParseProductTestExt;
use talkbank_parser_tests::test_error::TestError;
use talkbank_parser_tests::test_error::refused_by_validation;
use talkbank_parser_tests::test_error::valid_copy;

// Test concurrency talkbank-parser-tests-declared-speakers-isolation: sources and models are local
// to the test. Header mutations target only owned raw models and every rewrite is freshly
// parsed/validated before comparison; no external transcript is written.

// Test state talkbank-parser-tests-declared-speakers-state: the authored missing-role and roster
// controls read their committed spec-derived fixtures through the admitted root. Other controls
// use literal/embedded sources and local raw/current-JSON models. No private participant cache
// field is synthesized.

/// Header edits and legacy JSON cannot supply stale demographics to readers.
/// Guards: Participant metadata reflects actual current headers after raw edits.
/// Kind: contract
/// Not a type: Declared-speaker views derive from current declaration headers and enrich from the
///   current ID join. Editing the raw model invalidates previous metadata assumptions, and current
///   JSON import grants no parser provenance. Obsolete injected participant-cache compatibility
///   projections have been removed; current source/import and missing-role policies remain. Both
///   existing backends must lose birth then ID-derived age facts after their header removals,
///   preserve declaration membership through current JSON and report exactly one missing-ID error.
/// State: [talkbank-parser-tests-declared-speakers-state]
/// Concurrency: [talkbank-parser-tests-declared-speakers-isolation]
#[test]
fn participant_metadata_tracks_current_headers_in_both_backends() {
    use talkbank_model::model::{ChatFile, Header, Line, TranscriptName};
    use talkbank_model::{ChatParser, ErrorCode, ErrorCollector};
    use talkbank_parser_re2c::Re2cParser;
    use talkbank_parser_tests::repo_paths::workspace_root;

    fn check(parser: &impl ChatParser, source: &str) {
        let errors = ErrorCollector::new();
        let mut file = parser
            .parse_chat_file(source, 0, &errors)
            .into_option()
            .expect("reference")
            .into_editable()
            .expect("clean fixture");
        assert!(!errors.has_errors());
        assert_eq!(
            file.get_participant("CHI").expect("CHI").age(),
            Some("1;08.02")
        );
        assert!(file.get_participant("CHI").expect("CHI").has_birth_date());
        assert_eq!(
            talkbank_transform::speaker_id::judgment::session_context(None, "reference", &file)
                .age_months,
            Some(talkbank_transform::speaker_id::judgment::AgeMonths(20))
        );

        let birth = file.lines().iter().position(|line| matches!(line,
            Line::Header(header) if matches!(header.as_ref(), Header::Birth { participant, .. } if participant.as_str() == "CHI")
        )).expect("birth header");
        file.lines_mut().remove(birth);
        assert!(!file.get_participant("CHI").expect("CHI").has_birth_date());
        let id = file.lines().iter().position(|line| matches!(line,
            Line::Header(header) if matches!(header.as_ref(), Header::ID(id) if id.speaker.as_written() == "CHI")
        )).expect("ID header");
        file.lines_mut().remove(id);

        let imported: ChatFile = talkbank_parser_tests::test_error::json_import(
            &(serde_json::to_value(&file).expect("wire")).to_string(),
        )
        .expect("current JSON");
        for document in [&file, &imported] {
            assert!(document.get_participant("CHI").is_none());
            assert_eq!(
                talkbank_transform::speaker_id::judgment::session_context(
                    None,
                    "reference",
                    document
                )
                .age_months,
                None
            );
            assert_eq!(document.participant_count(), 2);
            assert_eq!(document.declared_speakers().count(), 3);
            assert!(
                document
                    .declared_speakers()
                    .find(|speaker| speaker.code().as_str() == "CHI")
                    .expect("declared CHI")
                    .id_metadata()
                    .is_none()
            );
            let errors = ErrorCollector::new();
            document.clone().report(
                talkbank_model::validation::ReportCoverage::new(
                    talkbank_model::RuleSelection::new(),
                    talkbank_model::validation::AlignmentValidation::Structure,
                ),
                &errors,
                TranscriptName::Anonymous,
            );
            assert_eq!(
                errors
                    .to_vec()
                    .iter()
                    .filter(|error| error.code == ErrorCode::SpeakerNotDefined)
                    .count(),
                1
            );
            assert!(
                serde_json::to_value(document)
                    .expect("export")
                    .get("participants")
                    .is_none()
            );
        }
    }
    let source = std::fs::read_to_string(
        workspace_root().join("corpus/reference/core/headers-speaker-info.cha"),
    )
    .expect("reference");
    check(&TreeSitterParser::new().expect("parser"), &source);
    check(&Re2cParser::new(), &source);
}

// Test state embedded-authored-chat: embedded authored CHAT supplies the observed bytes. Parsers,
// candidates, JSON values and diagnostic collectors are locally owned.

/// Public mutable-model callers must not rewrite through absent or competing declarations.
/// Guards: an absent or a repeated participant declaration fails validation (a repeated one, E501, validated until a second header was found accepted), so no speaker transform receives either.
/// Kind: policy
/// Not a type: completed edit admission permits recovery-free absent or repeated participant headers; validation is the edge that refuses both sequences, judged over an edited model rather than parsed source.
/// State: [embedded-authored-chat]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn speaker_transform_admission_distinguishes_absent_and_repeated_headers() {
    use talkbank_model::model::{ChatFileLines, Header, Line};
    let source = include_str!("../../../../spec/rules/E513/code-name-and-role.cha");
    let file = TreeSitterParser::new()
        .expect("parser")
        .parse_chat_file(source)
        .expect_valid();
    let original: Vec<_> = file.lines().iter().cloned().collect();
    let declaration = original
        .iter()
        .find(|line| {
            matches!(line,
        Line::Header(header) if matches!(header.as_ref(), Header::Participants { .. }))
        })
        .expect("declaration")
        .clone();
    // Each declaration candidate completes recovery-free edit admission before
    // the speaker transforms evaluate its actual declaration state.
    let mut absent = file.edit_copy();
    *absent.document_mut().lines_mut() = ChatFileLines::from(
        original
            .iter()
            .filter(|line| {
                !matches!(line,
        Line::Header(header) if matches!(header.as_ref(), Header::Participants { .. }))
            })
            .cloned()
            .collect::<Vec<_>>(),
    );
    let mut repeated_lines = original;
    let after_declaration = repeated_lines
        .iter()
        .position(|line| {
            matches!(line, Line::Header(header) if matches!(header.as_ref(), Header::Participants { .. }))
        })
        .expect("reference declares its roster")
        + 1;
    repeated_lines.insert(after_declaration, declaration);
    let mut repeated = file.into_editable();
    *repeated.document_mut().lines_mut() = ChatFileLines::from(repeated_lines);
    // Neither an absent nor a repeated declaration is valid CHAT (a missing
    // required header, and E501), so neither reaches a speaker transform.
    assert!(!refused_by_validation(absent).is_empty());
    assert!(
        refused_by_validation(repeated)
            .iter()
            .any(|error| error.code == talkbank_model::ErrorCode::DuplicateHeader)
    );
}

/// Authored omissions survive both parsers and JSON without borrowed ID roles.
/// Guards: Missing roles retain actual declaration entries without unrelated diagnostic cascades.
/// Kind: contract
/// Not a type: Declared-speaker views derive from current declaration headers and enrich from the
///   current ID join. Editing the raw model invalidates previous metadata assumptions, and current
///   JSON import grants no parser provenance. Obsolete injected participant-cache compatibility
///   projections have been removed; current source/import and missing-role policies remain. The
///   four authored E513 examples under all three line endings two offsets and both adapters must
///   retain exact missing-role findings declaration counts canonical output and standalone-entry
///   refusal.
/// State: [talkbank-parser-tests-declared-speakers-state]
/// Concurrency: [talkbank-parser-tests-declared-speakers-isolation]
#[test]
fn authored_missing_roles_preserve_declarations_without_cascades() {
    use talkbank_model::model::TranscriptName;
    use talkbank_model::{ChatParser, ErrorCode, ErrorCollector};
    use talkbank_parser_re2c::Re2cParser;
    use talkbank_parser_tests::repo_paths::workspace_root;

    /// Whether the example's last entry has its role.
    #[derive(Clone, Copy)]
    enum Role {
        Declared,
        Missing,
    }
    /// How many participants the example declares.
    #[derive(Clone, Copy)]
    enum Roster {
        One,
        Two,
    }
    fn check(parser: &impl ChatParser, role: Role, roster: Roster, source: &str, offset: usize) {
        let missing = matches!(role, Role::Missing);
        let errors = ErrorCollector::new();
        let file = parser
            .parse_chat_file(source, offset, &errors)
            .into_option()
            .expect("retained file");
        let findings = errors.into_vec();
        assert_eq!(
            findings
                .iter()
                .any(|error| error.code == ErrorCode::EmptyParticipantRole),
            missing
        );
        assert!(
            findings
                .iter()
                .all(|error| error.code == ErrorCode::EmptyParticipantRole),
            "{}: {findings:?}",
            parser.parser_name()
        );
        for finding in &findings {
            let span = finding.location.span().expect("source-located omission");
            assert!(span.start() >= offset && span.end() <= offset + source.len());
        }
        // The wire keeps the declaration where the file imports at all: a
        // missing role is a reported error, so its lenient parse is refused
        // on import as a recovery and has no decoded model.
        let decoded = talkbank_parser_tests::test_error::json_import_unless_recovered(
            &(serde_json::to_value(&file).expect("wire")).to_string(),
        )
        .expect("import");
        assert_eq!(decoded.is_none(), missing, "{}", parser.parser_name());
        for round_trip in
            talkbank_parser_tests::test_error::RoundTripFile::both(&file, decoded.as_ref())
        {
            let document = round_trip.view();
            let entries = document.participant_entries().expect("declaration");
            assert_eq!(
                entries.len(),
                match roster {
                    Roster::One => 1,
                    Roster::Two => 2,
                }
            );
            assert_eq!(
                entries
                    .iter()
                    .filter(|entry| entry.role().is_none())
                    .count(),
                usize::from(missing)
            );
            let errors = ErrorCollector::new();
            round_trip.report_copy(
                talkbank_model::validation::ReportCoverage::new(
                    talkbank_model::RuleSelection::new(),
                    talkbank_model::validation::AlignmentValidation::Structure,
                ),
                &errors,
                TranscriptName::Anonymous,
            );
            let findings = errors.into_vec();
            assert_eq!(
                findings
                    .iter()
                    .any(|error| error.code == ErrorCode::EmptyParticipantRole),
                missing
            );
            assert!(
                findings
                    .iter()
                    .all(|error| error.code == ErrorCode::EmptyParticipantRole),
                "{findings:?}"
            );
            assert_eq!(
                document.unvalidated_text().into_unvalidated_string(),
                source.replace("\r\n", "\n").replace('\r', "\n")
            );
        }
        if matches!(roster, Roster::One) {
            let normalized = source.replace("\r\n", "\n").replace('\r', "\n");
            let body = normalized
                .lines()
                .find_map(|line| line.strip_prefix("@Participants:\t"))
                .expect("authored declaration");
            let errors = ErrorCollector::new();
            assert_eq!(
                parser
                    .parse_participant_entry(body, offset, &errors)
                    .into_option()
                    .is_none(),
                missing
            );
        }
    }

    let tree_sitter = TreeSitterParser::new().expect("parser");
    let native = Re2cParser::new();
    for (name, role, roster) in [
        ("a-code-with-no-role.cha", Role::Missing, Roster::One),
        ("code-name-and-role.cha", Role::Declared, Roster::One),
        (
            "named-participants-with-a-joined-multiword-unicode-name.cha",
            Role::Declared,
            Roster::Two,
        ),
        (
            "delete-the-second-participant-name-and-role.cha",
            Role::Missing,
            Roster::Two,
        ),
    ] {
        let source =
            std::fs::read_to_string(workspace_root().join(format!("spec/rules/E513/{name}")))
                .expect("authored E513 example");
        for ending in ["\n", "\r\n", "\r"] {
            let transported = source.replace('\n', ending);
            for offset in [0, 19] {
                check(&tree_sitter, role, roster, &transported, offset);
                check(&native, role, roster, &transported, offset);
            }
        }
    }
}

/// Missing ID metadata must not turn a declared speaker into an unknown speaker.
/// Guards: Declaration membership survives missing metadata while retaining genuine roster errors.
/// Kind: contract
/// Not a type: Declared-speaker views derive from current declaration headers and enrich from the
///   current ID join. Editing the raw model invalidates previous metadata assumptions, and current
///   JSON import grants no parser provenance. Obsolete injected participant-cache compatibility
///   projections have been removed; current source/import and missing-role policies remain. Both
///   authored E522 examples through both adapters and current JSON must retain declared membership,
///   report E522 exactly once (from validation, never from the parse sink) and only their expected
///   undeclared-speaker consequences.
/// State: [talkbank-parser-tests-declared-speakers-state]
/// Concurrency: [talkbank-parser-tests-declared-speakers-isolation]
#[test]
fn authored_roster_validation_does_not_use_the_metadata_join() {
    use talkbank_model::model::{ChatFile, SpeakerMembership, TranscriptName};
    use talkbank_model::{ChatParser, ErrorCode, ErrorCollector};
    use talkbank_parser_re2c::Re2cParser;
    use talkbank_parser_tests::repo_paths::spec_example;

    /// The two ways the roster and the speakers disagree (E522's page).
    #[derive(Clone, Copy)]
    enum Mismatch {
        /// An utterance by a speaker `@Participants` does not declare.
        UndeclaredSpeaker,
        /// A declared participant with no `@ID`.
        ParticipantWithoutId,
    }

    impl Mismatch {
        const fn example(self) -> &'static str {
            match self {
                Self::UndeclaredSpeaker => "rules/E522/undeclared-speaker.cha",
                Self::ParticipantWithoutId => "rules/E522/participant-without-id.cha",
            }
        }
    }

    fn check(parser: &impl ChatParser, mismatch: Mismatch) {
        let example = mismatch.example();
        let source = spec_example(example);
        let parse_errors = ErrorCollector::new();
        let file = parser
            .parse_chat_file(&source, 0, &parse_errors)
            .into_option()
            .expect("retained model");
        if let Mismatch::ParticipantWithoutId = mismatch {
            assert!(file.get_participant("CHI").is_none(), "missing ID metadata");
            // The join's finding is validation's alone; a parse-side copy
            // reported every E522 twice.
            assert!(
                !parse_errors
                    .into_vec()
                    .iter()
                    .any(|error| error.code == ErrorCode::SpeakerNotDefined)
            );
        }
        let decoded: ChatFile = talkbank_parser_tests::test_error::json_import(
            &(serde_json::to_value(&file).expect("wire")).to_string(),
        )
        .expect("import");
        for round_trip in
            talkbank_parser_tests::test_error::RoundTripFile::both(&file, Some(&decoded))
        {
            let document = round_trip.view();
            let errors = ErrorCollector::new();
            let context = document.validate_headers_only(&errors, TranscriptName::Anonymous);
            for declared in document.declared_speakers() {
                assert_eq!(
                    context
                        .shared()
                        .participant_roster()
                        .membership(declared.code()),
                    SpeakerMembership::Declared
                );
            }
            let errors = ErrorCollector::new();
            round_trip.report_copy(
                talkbank_model::validation::ReportCoverage::new(
                    talkbank_model::RuleSelection::new(),
                    talkbank_model::validation::AlignmentValidation::Structure,
                ),
                &errors,
                TranscriptName::Anonymous,
            );
            let findings = errors.into_vec();
            assert_eq!(
                findings
                    .iter()
                    .filter(|error| error.code == ErrorCode::SpeakerNotDefined)
                    .count(),
                1,
                "retain the genuine E522 declaration/metadata error exactly once: {findings:?}"
            );
            assert_eq!(
                findings
                    .iter()
                    .any(|error| error.code == ErrorCode::UndeclaredSpeaker),
                matches!(mismatch, Mismatch::UndeclaredSpeaker),
                "{} {example}: {findings:?}",
                parser.parser_name()
            );
        }
    }
    let tree_sitter = TreeSitterParser::new().expect("parser");
    let native = Re2cParser::new();
    for mismatch in [Mismatch::UndeclaredSpeaker, Mismatch::ParticipantWithoutId] {
        check(&tree_sitter, mismatch);
        check(&native, mismatch);
    }
}

/// Parses a file that is deliberately INVALID, keeping the model the parser
/// built rather than discarding it along with the diagnostics.
///
/// `strict_parse` is the right helper for fixtures expected to be clean; these
/// tests are about what the model holds when the file is not, which is what
/// `expect_built` gives: the model regardless of diagnostics.
fn parse_keeping_model(source: &str) -> Result<talkbank_model::model::LenientChatFile, TestError> {
    Ok(TreeSitterParser::new()?
        .parse_chat_file(source)
        .expect_built())
}

/// No `@Participants` header at all yields an empty iterator rather than a
/// panic or a fabricated roster.
/// Guards: Absent declaration headers cannot invent declared membership.
/// Kind: boundary
/// Not a type: Declared-speaker views derive from current declaration headers and enrich from the
///   current ID join. Editing the raw model invalidates previous metadata assumptions, and current
///   JSON import grants no parser provenance. Obsolete injected participant-cache compatibility
///   projections have been removed; current source/import and missing-role policies remain. The
///   supplied speech-only source must retain zero declared speakers despite its CHI utterance.
/// State: [talkbank-parser-tests-declared-speakers-state]
/// Concurrency: [talkbank-parser-tests-declared-speakers-isolation]
#[test]
fn no_participants_header_yields_no_declared_speakers() -> Result<(), TestError> {
    let source = "@UTF8\n@Begin\n*CHI:\thi .\n@End\n";
    let file = parse_keeping_model(source)?;
    assert_eq!(file.declared_speakers().count(), 0);
    Ok(())
}

/// Participant-specific payloads keep their identity through rename/drop and wire import.
/// Guards: Speaker mapping preserves or removes actual speaker-referencing personal headers
///   consistently.
/// Kind: journey
/// Not a type: Declared-speaker views derive from current declaration headers and enrich from the
///   current ID join. Editing the raw model invalidates previous metadata assumptions, and current
///   JSON import grants no parser provenance. Obsolete injected participant-cache compatibility
///   projections have been removed; current source/import and missing-role policies remain. The
///   embedded reference under all line endings both adapters and current model import must follow
///   the three exact rename/drop header populations, preserve comments and readmit rewritten
///   source.
/// State: [talkbank-parser-tests-declared-speakers-state]
/// Concurrency: [talkbank-parser-tests-declared-speakers-isolation]
#[test]
fn reference_speaker_mapping_reconciles_personal_headers() {
    use talkbank_model::{
        ChatParser, ErrorCollector, ErrorFreeChatFile, ParseProduct, TranscriptName, WriteChat,
    };
    use talkbank_transform::speaker_id::{apply_mapping_chat, parse_mapping_spec};
    fn check(parser: &impl ChatParser) {
        let original = include_str!("../../../../corpus/reference/core/headers-speaker-info.cha");
        for ending in ["\n", "\r\n", "\r"] {
            let source = original.replace('\n', ending);
            let errors = ErrorCollector::new();
            let file = parser
                .parse_chat_file(&source, 200, &errors)
                .into_option()
                .unwrap();
            assert!(!errors.has_errors(), "{}", parser.parser_name());
            // The offset parse is admitted through the same check as any
            // other, so the mapping receives a writer's input.
            let file = ErrorFreeChatFile::admit(ParseProduct::Built {
                file,
                diagnostics: errors.into_vec(),
            })
            .unwrap();
            let decoded = talkbank_model::validation::ValidChatFile::from_json(
                &serde_json::to_string(file.document()).unwrap(),
                TranscriptName::Anonymous,
            )
            .unwrap();
            for document in [
                talkbank_model::ErrorFreeDocument::error_free_ref(&valid_copy(&file)),
                talkbank_model::ErrorFreeDocument::error_free_ref(&decoded),
            ] {
                let before = serde_json::to_value(document.document()).unwrap();
                for (mapping, expected) in [
                    (
                        "CHI=INV:Investigator,MOT=ADU:Adult,F_A_T=PAR:Participant",
                        vec![
                            "@Birth of INV:\t28-JUN-2001",
                            "@Birth of ADU:\t15-MAR-1975",
                            "@Birthplace of ADU:\tTaipei, Taiwan",
                            "@L1 of PAR:\tara",
                        ],
                    ),
                    ("MOT=drop,F_A_T=drop", vec!["@Birth of CHI:\t28-JUN-2001"]),
                    (
                        "MOT=ADU:Adult",
                        vec![
                            "@Birth of CHI:\t28-JUN-2001",
                            "@Birth of ADU:\t15-MAR-1975",
                            "@Birthplace of ADU:\tTaipei, Taiwan",
                            "@L1 of F_A_T:\tara",
                        ],
                    ),
                ] {
                    let output =
                        apply_mapping_chat(&document, &parse_mapping_spec(mapping).unwrap())
                            .unwrap();
                    let actual: Vec<_> = output
                        .lines()
                        .filter(|line| {
                            line.starts_with("@Birth of ")
                                || line.starts_with("@Birthplace of ")
                                || line.starts_with("@L1 of ")
                        })
                        .collect();
                    assert_eq!(actual, expected, "{}: {mapping}", parser.parser_name());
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
                    assert!(
                        !errors.has_errors(),
                        "{}: {mapping}: {:?}",
                        parser.parser_name(),
                        errors.into_vec()
                    );
                    let unchanged_comments: Vec<_> = document
                        .headers()
                        .filter(|h| matches!(h, talkbank_model::Header::Comment { .. }))
                        .map(WriteChat::to_chat_string)
                        .collect();
                    let rewritten_comments: Vec<_> = rewritten
                        .headers()
                        .filter(|h| matches!(h, talkbank_model::Header::Comment { .. }))
                        .map(WriteChat::to_chat_string)
                        .collect();
                    assert_eq!(unchanged_comments, rewritten_comments);
                }
                assert_eq!(serde_json::to_value(document.document()).unwrap(), before);
            }
        }
    }
    check(&talkbank_parser::TreeSitterParser::new().unwrap());
    check(&talkbank_parser_re2c::Re2cParser::new());
}

/// Guards: Each authored qualified header survives syntax admission and
///   reports E524 at its own source location when its speaker is undeclared.
/// Kind: contract
/// Not a type: The participant join can only attach metadata to a declared
///   speaker. The committed invalid and legal source examples establish that
///   both native parsers carry each qualified header into semantic validation,
///   including the original locations and the declared-speaker control.
/// State: Committed generated specification examples and local parser/model owners.
/// Concurrency: Each backend invocation owns its parser outcome and diagnostics.
#[test]
fn qualified_headers_parse_before_roster_membership_is_checked() {
    use talkbank_model::model::{HeaderKind, QualifiedKind, TranscriptName};
    use talkbank_model::{ChatParser, ErrorCode, ErrorCollector, NullErrorSink, ParseOutcome};

    const UNDECLARED: &str =
        include_str!("../../../../spec/rules/E524/three-headers-for-an-undeclared-speaker.cha");
    const DECLARED: &str =
        include_str!("../../../../spec/rules/E524/three-headers-for-a-declared-speaker.cha");

    fn syntax(parser: &impl ChatParser, source: &str) -> talkbank_model::ChatFile {
        let findings = ErrorCollector::new();
        let ParseOutcome::Parsed(model) = parser.parse_chat_file(source, 0, &findings) else {
            panic!(
                "qualified-header syntax was refused: {:?}",
                findings.into_vec()
            );
        };
        assert!(!findings.has_errors(), "{:?}", findings.into_vec());
        model.into_editable().expect("clean fixture")
    }

    fn exercise(parser: &impl ChatParser) {
        let model = syntax(parser, UNDECLARED);
        let written = model
            .headers_with_locations()
            .filter_map(|(header, location)| match header.kind() {
                HeaderKind::Qualified(kind) => Some((kind, location)),
                HeaderKind::Fixed(_) | HeaderKind::Plain(_) | HeaderKind::Unknown => None,
            })
            .collect::<Vec<_>>();
        let [
            (QualifiedKind::Birth, birth),
            (QualifiedKind::Birthplace, birthplace),
            (QualifiedKind::L1Of, language),
        ] = written.as_slice()
        else {
            panic!("the parsed model must retain all qualified headers: {written:?}");
        };

        let failure = model
            .validate_construction(
                Default::default(),
                &NullErrorSink,
                TranscriptName::Anonymous,
            )
            .expect_err("undeclared references fail semantic admission");
        let findings = failure
            .diagnostics()
            .iter()
            .map(|finding| (finding.code, finding.location.span()))
            .collect::<Vec<_>>();
        assert_eq!(
            findings,
            [birth, birthplace, language]
                .map(|position| { (ErrorCode::UndeclaredQualifiedParticipant, position.span()) })
        );

        syntax(parser, DECLARED)
            .validate_construction(
                Default::default(),
                &NullErrorSink,
                TranscriptName::Anonymous,
            )
            .expect("declared qualified references pass semantic admission");
    }

    exercise(&TreeSitterParser::new().expect("native parser"));
    exercise(&talkbank_parser_re2c::Re2cParser::new());
}
