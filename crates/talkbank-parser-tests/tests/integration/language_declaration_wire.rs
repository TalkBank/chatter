//! Raw JSON declaration admission and its actual validation findings.

use talkbank_model::CompletedDiagnostics;
use talkbank_model::model::{ChatFile, LanguageDeclarationError, TranscriptName};
use talkbank_model::{ErrorCode, ErrorCollector};

/// Guards: Empty and absent JSON language declarations retain their actual admission refusal.
/// Kind: wire
/// Not a type: Frozen file facts own one declaration and derive its default. External JSON can
///   still contain an empty code array or no declaration. The actual decoder and header validator
///   must preserve Empty or Absent and emit E507 for the explicitly empty array.
/// State: none. Raw JSON bytes, decoded models and diagnostic collectors are local values.
/// Concurrency: none
#[test]
fn imported_language_declarations_retain_empty_and_absent_refusals() {
    for (wire, expected) in [
        (
            r#"{"lines":[{"line_type":"header","header":{"type":"languages","codes":[]}}]}"#,
            LanguageDeclarationError::Empty,
        ),
        (r#"{"lines":[]}"#, LanguageDeclarationError::Absent),
    ] {
        let file: ChatFile =
            talkbank_parser_tests::test_error::json_import(wire).expect("raw declaration wire");
        assert_eq!(file.language_declaration(), Err(expected));
        let errors = ErrorCollector::new();
        let context = file.validate_headers_only(&errors, TranscriptName::Anonymous);
        assert_eq!(context.shared().language_declaration(), Err(expected));
        let findings = CompletedDiagnostics::admit(errors.into_vec()).expect("header observation");
        if expected == LanguageDeclarationError::Empty {
            assert!(
                findings
                    .diagnostics()
                    .iter()
                    .any(|finding| finding.code == ErrorCode::EmptyLanguagesHeader)
            );
        }
    }
}

/// Guards: Public JSON derives language assignments by authored word order and
///   an imported analysis field cannot override an authored word marker.
/// Kind: wire
/// Not a type: The valid JSON view ties the authored utterance to a completed
///   analysis. The reference bytes decide the scope of the outer Hindi marker
///   and the priority of the first word's English marker. External JSON may
///   still supply a different, well-formed derived assignment.
/// State: Committed CHAT source, two local native parsers and in-memory JSON.
/// Concurrency: Each execution owns its parser outputs and JSON values.
#[test]
fn exported_word_language_assignments_follow_authored_markers() {
    use talkbank_model::validation::ValidChatFile;
    use talkbank_model::{ChatParser, NullErrorSink, ParseOutcome, RuleSelection};

    const SOURCE: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../corpus/reference/languages/code-switch-spans.cha"
    ));

    fn exercise(parser: &impl ChatParser) {
        let errors = ErrorCollector::new();
        let ParseOutcome::Parsed(document) = parser.parse_chat_file(SOURCE, 0, &errors) else {
            panic!("authored code-switch source was refused");
        };
        assert!(!errors.has_errors(), "{:?}", errors.into_vec());
        let file = document
            .into_editable()
            .expect("clean fixture")
            .validate_construction(
                RuleSelection::default(),
                &NullErrorSink,
                TranscriptName::Anonymous,
            )
            .expect("admit reference model");
        let mut wire = serde_json::to_value(file).expect("serialize valid JSON");
        let lines = wire["lines"].as_array_mut().expect("file lines");
        let nested_switch = lines
            .iter_mut()
            .filter(|line| line["line_type"] == "utterance")
            .nth(2)
            .expect("authored nested switch");
        let assignments = &mut nested_switch["language_analysis"]["word_languages"];
        let languages = assignments
            .as_array()
            .expect("word assignments")
            .iter()
            .map(|word| word["languages"]["Single"].as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            languages,
            [Some("eng"), Some("hin"), Some("hin"), Some("hin")]
        );
        let expected = assignments.clone();
        assignments[0]["languages"]["Single"] = "fra".into();

        let imported = ValidChatFile::from_json(&wire.to_string(), TranscriptName::Anonymous)
            .expect("admit authored content after reading derived fields");
        let reexported = serde_json::to_value(imported).expect("serialize imported document");
        let nested_switch = reexported["lines"]
            .as_array()
            .expect("file lines")
            .iter()
            .filter(|line| line["line_type"] == "utterance")
            .nth(2)
            .expect("authored nested switch");
        assert_eq!(
            nested_switch["language_analysis"]["word_languages"],
            expected
        );
    }

    exercise(&talkbank_parser::TreeSitterParser::new().expect("native parser"));
    exercise(&talkbank_parser_re2c::Re2cParser::new());
}
