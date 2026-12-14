//! Selected ID payload admission, recovery, policy and wire contracts over authored specs.

use talkbank_model::ReadChatFile as _;
use talkbank_model::model::{ChatFile, Header, Line, SemanticEq, TranscriptName};
use talkbank_model::{ChatParser, CompletedDiagnostics, ErrorCode, ErrorCollector, ParseOutcome};
use talkbank_parser::TreeSitterParser;
use talkbank_parser::generated_views::{AsRawNode, IdContentsNode, IdHeaderNode};
use talkbank_parser_tests::test_error::strict_parse;

use talkbank_parser_tests::repo_paths::spec_example;

/// Guards: Populated ID payloads retain exact field values, source authority and JSON trust limits.
/// Kind: wire
/// Not a type: Optional generated field sequences exclude duplicate fields and own their trailing
///   padding. Native English and Unicode spellings must still lower to the declared values, survive
///   normalization and remain provenance-incomplete after JSON decoding.
/// State: Read-only E514 fixture files supply the current authored bytes. Local native trees,
///   source-bound range proofs, decoded models and validation outcomes establish the full wire path.
/// Concurrency: Each parser, source owner, diagnostic collector and candidate belongs to this test.
#[test]
fn structured_id_populated_fields_survive_range_admission_and_wire() {
    let parser = TreeSitterParser::new().expect("parser");
    for (name, education, custom) in [
        ("rules/E514/all-fields-populated.cha", "College", "extended"),
        (
            "rules/E514/unicode-optional-fields.cha",
            "Études supérieures",
            "café α",
        ),
    ] {
        let source = spec_example(name);
        let errors = ErrorCollector::new();
        let file = parser.parse_chat_file_streaming(&source, &errors);
        assert!(errors.is_empty(), "{name}: {:?}", errors.to_vec());
        let ids: Vec<_> = file.id_headers().collect();
        assert_eq!(ids.len(), 1);
        let id = ids[0];
        assert_eq!(
            id.language
                .iter()
                .map(|code| code.as_str())
                .collect::<Vec<_>>(),
            vec!["eng"]
        );
        assert_eq!(id.corpus.as_written(), "corpus");
        assert_eq!(id.speaker.as_written(), "CHI");
        assert_eq!(id.role.as_written(), "Target_Child");
        assert_eq!(id.age.as_ref().expect("age").as_str(), "3;06.02");
        assert_eq!(id.sex, Some(talkbank_model::model::Sex::Female));
        assert_eq!(id.group.as_ref().expect("group").as_str(), "TD");
        assert!(id.ses.is_some());
        assert_eq!(
            id.education.as_ref().expect("education").as_str(),
            education
        );
        assert_eq!(id.custom_field.as_ref().expect("custom").as_str(), custom);
        let wire: ChatFile = talkbank_parser_tests::test_error::json_import(
            &serde_json::to_string(&file).expect("wire"),
        )
        .expect("wire admission");
        assert!(file.lines().semantic_eq(wire.lines()));
        let errors = ErrorCollector::new();
        let valid = file
            .into_editable()
            .expect("clean fixture")
            .validate_construction(
                talkbank_model::RuleSelection::new(),
                &errors,
                TranscriptName::Anonymous,
            )
            .expect("fully populated ID is valid");
        assert!(errors.is_empty());
        let canonical = valid
            .document()
            .unvalidated_text()
            .into_unvalidated_string();
        let reparsed = strict_parse(parser.parse_chat_file(&canonical)).expect("canonical parse");
        assert!(valid.document().semantic_eq(&reparsed));
        assert_eq!(
            reparsed.unvalidated_text().into_unvalidated_string(),
            canonical,
            "normalization is a fixed point"
        );
    }
}

/// Guards: readable invalid ID fields retain their specific diagnostics after JSON import
/// Kind: wire
/// Not a type: Structured field types preserve rejected text, while six authored field values must still produce their intended semantic codes under both source and imported provenance.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn structured_id_readable_invalid_fields_remain_invalid_after_wire() {
    let parser = TreeSitterParser::new().expect("parser");
    for (name, source, code) in [
        (
            "rules/E510/empty-language",
            spec_example("rules/E510/empty-language.cha"),
            ErrorCode::EmptyIDLanguage,
        ),
        (
            "rules/E514/empty-corpus",
            spec_example("rules/E514/empty-corpus.cha"),
            ErrorCode::EmptyIDCorpus,
        ),
        (
            "rules/E517/one-digit-month-no-period",
            spec_example("rules/E517/one-digit-month-no-period.cha"),
            ErrorCode::InvalidAgeFormat,
        ),
        (
            "rules/E542/unsupported-sex",
            spec_example("rules/E542/unsupported-sex.cha"),
            ErrorCode::UnsupportedSex,
        ),
        (
            "rules/E546/unsupported-value",
            spec_example("rules/E546/unsupported-value.cha"),
            ErrorCode::UnsupportedSesValue,
        ),
        (
            "rules/E519/id-language-not-declared",
            spec_example("rules/E519/id-language-not-declared.cha"),
            ErrorCode::InvalidLanguageCode,
        ),
    ] {
        let file = strict_parse(parser.parse_chat_file(&source))
            .expect("invalidity is not syntax recovery");
        let wire: ChatFile = talkbank_parser_tests::test_error::json_import(
            &serde_json::to_string(file.document()).expect("wire"),
        )
        .expect("wire admission is not validity");
        assert!(file.semantic_eq(&wire));
        assert!(file.headers().any(|header| matches!(header, Header::ID(_))));
        let source = file.align().observe_validation(
            talkbank_model::RuleSelection::new(),
            &talkbank_model::NullErrorSink,
            TranscriptName::Anonymous,
        );
        let wire = wire
            .validate_construction(
                talkbank_model::RuleSelection::new(),
                &talkbank_model::NullErrorSink,
                TranscriptName::Anonymous,
            )
            .expect_err("no wire validity proof");
        for refusal in [
            source
                .validation_result()
                .expect_err("no source validity proof"),
            &wire,
        ] {
            assert!(
                !refusal.has_internal_failure(),
                "authored invalidity is not a producer failure"
            );
            assert!(
                refusal.diagnostics().iter().any(|error| error.code == code),
                "{name}: authored invalidity remains visible"
            );
        }
    }
}

/// Guards: Required ID field deletion retains readable invalid payload and exact semantic findings.
/// Kind: contract
/// Not a type: The single-field carriers retain source identity and kind admission. Deleting actual
///   speaker or role bytes requires fresh native admission. Those deletions must reproduce the
///   authored E511/E515 inputs and findings, then agree with fragments at two explicit origins.
/// State: Read-only authored fixtures supply the seed and exact deletion goldens. Local source
///   owners identify the byte ranges, and ModelReview retains each rejected candidate with findings.
/// Concurrency: Each parser, source, edited string and diagnostic collector is locally owned.
///   Fragment comparisons borrow the same retained candidate through both origin checks.
#[test]
fn structured_id_required_field_deletions_preserve_invalid_fragment_payloads() {
    let parser = TreeSitterParser::new().expect("parser");
    let source = spec_example("rules/E514/all-fields-populated.cha");
    let errors = ErrorCollector::new();
    let (file, parsed) = parser.parse_chat_file_with_source(&source, &errors);
    assert!(errors.is_empty());
    let parsed = parsed.expect("source owner");
    let contents = parsed
        .root()
        .expect("root")
        .descendants()
        .map(|node| node.expect("source range"))
        .find_map(|node| node.typed::<IdContentsNode>())
        .expect("ID payload");
    use talkbank_parser::generated_views::SourceMember;
    let mut cursor = contents.raw_node().walk();
    let children =
        talkbank_parser::generated_views::id_contents::SourceView::of(contents, &mut cursor)
            .expect("ID placement");
    let SourceMember::Present(speaker) = children.body().id_speaker() else {
        panic!("seed speaker")
    };
    let SourceMember::Present(role) = children.body().id_role() else {
        panic!("seed role")
    };
    let line_span = file
        .lines()
        .iter()
        .find_map(|line| {
            let Line::Header(header) = line else {
                return None;
            };
            matches!(header.as_ref(), Header::ID(_)).then_some(header.location())
        })
        .expect("ID line source range");
    let line_start = line_span.span().expect("located").start();
    let original = source
        .get(line_start..line_span.span().expect("located").end())
        .expect("original ID line");
    for (name, range, code) in [
        (
            "rules/E511/empty-speaker-in-full-id.cha",
            speaker.raw_node().byte_range(),
            ErrorCode::EmptyIDSpeaker,
        ),
        (
            "rules/E515/empty-role-in-full-id.cha",
            role.raw_node().byte_range(),
            ErrorCode::EmptyIDRole,
        ),
    ] {
        let mut mutated = source.clone();
        mutated.replace_range(range.clone(), "");
        assert_eq!(
            mutated,
            spec_example(name),
            "authored case is precisely one selected-field deletion"
        );
        let errors = ErrorCollector::new();
        let document = parser.parse_chat_file_streaming(&mutated, &errors);
        CompletedDiagnostics::admit(errors.into_vec())
            .expect("readable rejected fields produce data findings");
        let review = document
            .review_with_policy(
                talkbank_model::RuleSelection::new(),
                TranscriptName::Anonymous,
            )
            .expect("semantic review completed");
        assert!(review.diagnostics().iter().any(|error| error.code == code));
        let expected = review
            .document()
            .id_headers()
            .next()
            .expect("empty token is readable syntax, not structural omission");
        let mut fragment = original.to_owned();
        fragment.replace_range(range.start - line_start..range.end - line_start, "");
        for origin in [0, 25] {
            let errors = ErrorCollector::new();
            let ParseOutcome::Parsed(actual) =
                ChatParser::parse_id_header(&parser, &fragment, origin, &errors)
            else {
                panic!("{name}: fragment parsing must preserve the invalid but readable payload");
            };
            assert!(
                errors.is_empty(),
                "{name}: fragment parsing is not semantic validation"
            );
            assert!(actual.semantic_eq(expected));
        }
    }
}

/// Guards: Structurally truncated IDs retain source errors without admitting an ID carrier
/// Kind: contract
/// Not a type: Source-bound generated slots admit selected ID ranges, and a completed ModelReview
///   retains an invalid candidate and its findings together before fragment comparison; JSON does
///   not restore parser provenance. Three E505 sources must have an actual CST error, no typed ID
///   node/model header and completed UnparsableContent findings.
/// State: Canonical immutable ID specs supply real native CST ranges and exact field-deletion
///   goldens. Parsed/decoded models and ModelReview artifacts remain owned in memory; source files
///   are never rewritten.
/// Concurrency: Each test owns parser, producing source and candidate review. Fragment consumers
///   borrow the same retained candidate and source during each explicit origin comparison.
#[test]
fn structured_id_truncated_specs_do_not_fabricate_typed_headers() {
    let parser = TreeSitterParser::new().expect("parser");
    for name in [
        "rules/E505/id-with-two-fields.cha",
        "rules/E505/id-with-trailing-separators.cha",
        "rules/E505/id-with-four-fields.cha",
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(name);
        let errors = ErrorCollector::new();
        let (file, parsed) = parser.parse_chat_file_with_source(&source, &errors);
        let parsed = parsed.expect("source remains available after recovery");
        assert!(parsed.root_node().node().has_error());
        assert!(
            !parsed
                .root()
                .expect("root")
                .descendants()
                .map(|node| node.expect("source range"))
                .any(|node| node.typed::<IdHeaderNode>().is_some()),
            "{name}: no typed ID carrier"
        );
        assert!(
            !file
                .headers()
                .any(|header| matches!(header, Header::ID(_) | Header::Unknown { .. }))
        );
        let completed =
            CompletedDiagnostics::admit(errors.into_vec()).expect("source producer completed");
        assert!(
            completed
                .diagnostics()
                .iter()
                .any(|error| error.code == ErrorCode::UnparsableContent)
        );
    }
}
