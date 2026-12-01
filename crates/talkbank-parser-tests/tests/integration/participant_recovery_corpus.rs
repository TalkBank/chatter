//! Rejected participant source retains identity refusal across transports.

use talkbank_model::model::ReadChatFile;
use talkbank_parser::TreeSitterParser;

/// Structural recovery cannot promote a fragmentary token to a speaker identity.
/// Guards: Rejected participant syntax retains exact declaration and indeterminate membership
///   without invented identity cascades
/// Kind: wire
/// Not a type: NativeCapture binds the exact input and origin to its immutable actual native model
///   and completed diagnostics. Replay encodes that model once and keeps the one import outcome,
///   ValidChatFile::from_json's acceptance or refusal, beside the native peer. ParticipantDeclaration and
///   SpeakerMembership already distinguish admitted entries rejected declaration and indeterminate
///   membership. Raw recovered ChatFile cannot satisfy the sealed writer input. Actual JSON
///   recovery admission checks that same structural-recovery boundary once.  Three authored
///   malformed declarations across both backends and three line endings must retain their actual
///   raw header or complete observed invalid code. JSON must preserve the same rejection and native
///   diagnostics must avoid undefined-speaker orphan-ID and empty-role cascades. Repeated native
///   reparsing and duplicate JSON admission inside immutable model views are removed.
/// State: [recovery-json-inputs]
/// Concurrency: [recovery-json-isolation]
#[test]
fn rejected_participant_syntax_survives_json_without_identity_cascades() {
    use talkbank_model::model::{Header, SpeakerCode, SpeakerMembership, TranscriptName};
    use talkbank_model::{ChatParser, ErrorCode, ErrorCollector};
    use talkbank_parser_re2c::Re2cParser;

    fn check(parser: &impl ChatParser, source: &str) {
        let captured = crate::source_capture::NativeCapture::observe(parser, source, 13).replay();
        let file = captured.native();
        // A declaration that did not parse makes the JSON a recovered file,
        // refused before validation; any other rejected declaration is a
        // validation refusal that keeps the model it decoded.
        let imported = match captured.imported() {
            Err(talkbank_model::validation::JsonImportRefusal::Recovered(_)) => {
                // A declaration no header production admitted at all is
                // kept as an unreadable line.
                assert!(
                    file.headers()
                        .any(|header| matches!(header, Header::UnparsedParticipants(_)))
                        || file.lines().iter().any(talkbank_model::Line::is_unreadable),
                    "only a declaration that did not parse is recovery"
                );
                None
            }
            Err(talkbank_model::validation::JsonImportRefusal::Rejected(failure)) => {
                Some(failure.document())
            }
            other => panic!("a rejected declaration cannot import: {other:?}"),
        };
        for round_trip in talkbank_parser_tests::test_error::RoundTripFile::both(file, imported) {
            let document = round_trip.view();
            let validation = ErrorCollector::new();
            round_trip.report_copy(
                talkbank_model::validation::ReportCoverage::new(
                    talkbank_model::RuleSelection::new(),
                    talkbank_model::validation::AlignmentValidation::Structure,
                ),
                &validation,
                TranscriptName::Anonymous,
            );
            let findings = validation.into_vec();
            assert!(findings.iter().any(|error| error.is_error()));
            assert!(
                findings.iter().all(|error| !matches!(
                    error.code,
                    ErrorCode::SpeakerNotDefined
                        | ErrorCode::OrphanIDHeader
                        | ErrorCode::EmptyParticipantRole
                )),
                "{}: {findings:?}",
                parser.parser_name()
            );
            for header in document.headers() {
                if let Header::UnparsedParticipants(raw) = header {
                    let original = source
                        .split(['\r', '\n'])
                        .find(|line| line.starts_with("@Participants:"))
                        .expect("header");
                    assert_eq!(raw.source().trim_end_matches(['\r', '\n']), original);
                    assert!(document.participant_declaration().is_err());
                    // A rejected declaration never reaches a speaker rewrite
                    // or the sanitizer: neither the parse nor its model JSON
                    // is admitted as a writer's input.
                    assert_eq!(document.declared_speakers().count(), 0);
                    let roster =
                        talkbank_model::model::ParticipantRoster::from_headers(document.headers());
                    assert_eq!(
                        roster.membership(&SpeakerCode::new("CH")),
                        SpeakerMembership::Indeterminate
                    );
                    assert!(
                        document
                            .unvalidated_text()
                            .into_unvalidated_string()
                            .contains(original)
                    );
                }
            }
            match document.participant_declaration() {
                Ok(entries) => {
                    // Lexical admission may retain the complete invalid code,
                    // but cannot erase the declaration or invent an identity.
                    assert!(!entries.is_empty());
                    for entry in entries {
                        assert!(["CHÎ", "子"].contains(&entry.speaker_code.as_str()));
                    }
                }
                Err(talkbank_model::model::ParticipantDeclarationError::Rejected) => {
                    assert!(
                        document
                            .headers()
                            .any(|header| { matches!(header, Header::UnparsedParticipants(_)) })
                    );
                }
                Err(other) => panic!("unexpected declaration state: {other:?}"),
            }
        }
        assert!(captured.diagnostics().iter().all(|error| !matches!(
            error.code,
            ErrorCode::SpeakerNotDefined
                | ErrorCode::OrphanIDHeader
                | ErrorCode::EmptyParticipantRole
        )));
    }
    let tree_sitter = TreeSitterParser::new().expect("parser");
    let native = Re2cParser::new();
    for source in [
        talkbank_parser_tests::repo_paths::spec_example(
            "rules/E307/accented-speaker-code-is-invalid.cha",
        ),
        talkbank_parser_tests::repo_paths::spec_example(
            "rules/E307/non-latin-speaker-code-is-invalid.cha",
        ),
        talkbank_parser_tests::repo_paths::spec_example(
            "rules/E506/doubled-comma-in-participants.cha",
        ),
    ] {
        for ending in ["\n", "\r\n", "\r"] {
            let source = source.replace('\n', ending);
            check(&tree_sitter, &source);
            check(&native, &source);
        }
    }
}
