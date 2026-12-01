//! Empty and malformed header boundaries over canonical specs and JSON replay.

use talkbank_model::model::ReadChatFile;
use talkbank_parser::TreeSitterParser;

/// Which header a specimen holds, by the model's own kind: written with
/// content, or written with nothing after its colon.
#[derive(Clone, Copy)]
enum HeaderField {
    Content(talkbank_model::model::HeaderKind),
    Empty(talkbank_model::model::HeaderKind),
}

impl HeaderField {
    fn matches(self, header: &talkbank_model::model::Header) -> bool {
        use talkbank_model::model::Header;
        match (self, header) {
            (Self::Empty(kind), Header::EmptyContent(empty)) => empty.kind() == kind,
            (Self::Empty(_), _) | (Self::Content(_), Header::EmptyContent(_)) => false,
            (Self::Content(kind), header) => header.kind() == kind,
        }
    }
}

/// These are established model/validation policies, independent of which
/// lexical alternative supplies the preserved header value.
/// Guards: Empty versus malformed header values retain exact kind source bytes and findings through
///   native and JSON models
/// Kind: wire
/// Not a type: HeaderField carries the actual modeled header kind and explicit empty/content
///   expectation. Existing ErrorFreeChatFile admission consumes the actual ParseProduct and retains
///   its refusal model and findings together. The test borrows that owner through every
///   observation.  Eleven authored date birth duration and start-time specimens require distinct
///   lexical classification and rule outcomes. HeaderField uses the existing closed HeaderKind
///   vocabulary while raw syntax and serialized value meaning remain external to that type.
/// State: [spec-curated-inputs]
/// Concurrency: [spec-curated-isolation]
#[test]
fn header_empty_and_suffix_specs_preserve_values_and_validation() {
    use talkbank_model::ErrorCollector;
    use talkbank_model::model::{
        ChatFile, HeaderKind, PlainKind, QualifiedKind, TextKind, TranscriptName,
    };
    let text = |kind| HeaderKind::Plain(PlainKind::Text(kind));
    let (date, birth) = (
        text(TextKind::Date),
        HeaderKind::Qualified(QualifiedKind::Birth),
    );
    let (duration, start) = (text(TextKind::TimeDuration), text(TextKind::TimeStart));
    use HeaderField::{Content, Empty};

    let parser = TreeSitterParser::new().expect("parser");
    use talkbank_parser_tests::repo_paths::spec_example;
    for (specimen, source, field, expected) in [
        (
            "rules/E518/january",
            spec_example("rules/E518/january.cha"),
            Content(date),
            None,
        ),
        (
            "rules/E518/letter-after-date",
            spec_example("rules/E518/letter-after-date.cha"),
            Content(date),
            Some("E518"),
        ),
        (
            "rules/E553/empty-date",
            spec_example("rules/E553/empty-date.cha"),
            Empty(date),
            Some("E553"),
        ),
        (
            "rules/E545/day-month-year",
            spec_example("rules/E545/day-month-year.cha"),
            Content(birth),
            None,
        ),
        (
            "rules/E553/empty-birth-of",
            spec_example("rules/E553/empty-birth-of.cha"),
            Empty(birth),
            Some("E553"),
        ),
        (
            "rules/E540/last-second-of-day",
            spec_example("rules/E540/last-second-of-day.cha"),
            Content(duration),
            None,
        ),
        (
            "rules/E540/empty",
            spec_example("rules/E540/empty.cha"),
            Empty(duration),
            Some("E553"),
        ),
        (
            "rules/E540/letter-after-time",
            spec_example("rules/E540/letter-after-time.cha"),
            Content(duration),
            Some("E540"),
        ),
        (
            "rules/E541/valid-23-59-59",
            spec_example("rules/E541/valid-23-59-59.cha"),
            Content(start),
            None,
        ),
        (
            "rules/E541/empty",
            spec_example("rules/E541/empty.cha"),
            Empty(start),
            Some("E553"),
        ),
        (
            "rules/E541/letter-after-time",
            spec_example("rules/E541/letter-after-time.cha"),
            Content(start),
            Some("E541"),
        ),
    ] {
        let parse_errors = ErrorCollector::new();
        let file = parser.parse_chat_file_streaming(&source, &parse_errors);
        assert!(
            parse_errors.is_empty(),
            "{specimen}: {:?}",
            parse_errors.to_vec()
        );
        let wire: ChatFile = talkbank_parser_tests::test_error::json_import(
            &serde_json::to_string(&file).expect("header wire output"),
        )
        .expect("header wire admission");
        for round_trip in talkbank_parser_tests::test_error::RoundTripFile::both(&file, Some(&wire))
        {
            let model = round_trip.view();
            assert_eq!(
                model
                    .headers()
                    .filter(|header| field.matches(header))
                    .count(),
                1,
                "header must not disappear: {specimen}"
            );
            assert_eq!(
                model.unvalidated_text().into_unvalidated_string(),
                source,
                "no invented/truncated value: {specimen}"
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
            let codes: Vec<_> = errors
                .into_vec()
                .into_iter()
                .map(|error| error.code.to_string())
                .collect();
            assert_eq!(
                codes,
                expected.into_iter().collect::<Vec<_>>(),
                "{specimen}"
            );
        }
    }
}

/// Grammar recognition must not manufacture a modeled header or certify a
/// document containing an unsupported header. Recovery retains following speech.
/// Guards: Unsupported header produces one exact located refusal while retaining following speech
/// Kind: boundary
/// Not a type: HeaderField carries the actual modeled header kind and explicit empty/content
///   expectation. Existing ErrorFreeChatFile admission consumes the actual ParseProduct and retains
///   its refusal model and findings together. The test borrows that owner through every
///   observation.  The actual refused ParseProduct owns the native recovered model and original
///   diagnosis. Thumbnail bytes must produce one E525 error with its complete source range and
///   preserve the control speech. Retained refusal replaces reparsing and a comparison of copied
///   diagnostics.
/// State: [spec-curated-inputs]
/// Concurrency: [spec-curated-isolation]
#[test]
fn unsupported_thumbnail_spec_refuses_admission_without_losing_speech() {
    use talkbank_model::ErrorCode;
    use talkbank_model::model::SemanticEq;
    use talkbank_parser_tests::test_error::strict_parse;

    let control_source =
        talkbank_parser_tests::repo_paths::spec_example("rules/E525/comment-header.cha");
    let source = talkbank_parser_tests::repo_paths::spec_example("rules/E525/thumbnail-header.cha");
    let parser = TreeSitterParser::new().expect("parser");
    let control =
        strict_parse(parser.parse_chat_file(&control_source)).expect("comment control admitted");
    let refusal = talkbank_model::ErrorFreeChatFile::admit(parser.parse_chat_file(&source))
        .expect_err("unsupported header refuses writer admission");
    let talkbank_model::ParseRefusal::ParseErrors(refused) = refusal else {
        panic!("ordinary authored header rejection")
    };
    let talkbank_model::ParseProduct::Built {
        file: recovered,
        diagnostics,
    } = refused.product()
    else {
        panic!("recovery retains the following speech")
    };
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    let diagnostic = &diagnostics[0];
    assert_eq!(diagnostic.code, ErrorCode::UnknownHeader);
    assert_eq!(diagnostic.message, "Unsupported @Thumbnail header");
    let span = diagnostic.location.span().expect("located diagnostic");
    assert_eq!(
        source.get(span.start()..span.end()),
        Some("@Thumbnail:\tanything at all\n"),
        "diagnostic covers the actual unsupported declaration"
    );
    assert_eq!(recovered.utterances().count(), control.utterances().count());
    assert_eq!(control.utterances().count(), 1);
    for (actual, expected) in recovered.utterances().zip(control.utterances()) {
        assert!(
            actual.semantic_eq(expected),
            "recovery must preserve following speech"
        );
    }
}
