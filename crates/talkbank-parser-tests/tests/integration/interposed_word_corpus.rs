//! Interposed lexical validation stays separate from the main speaker's alignment.

use talkbank_model::ReadChatFile as _;
use talkbank_model::alignment::helpers::{ContentItem, WordItem, walk_content, walk_words};
use talkbank_model::{ChatParser, ErrorCode, ErrorCollector, TranscriptName, WriteChat};

#[derive(Debug, Clone, Copy)]
enum Representation {
    Parsed,
    Json,
}

/// Guards: Interposed lexical words retain precise native spans raw wire admission and separate
///   main alignment membership
/// Kind: wire
/// Not a type: Private source capture retains the exact source origin immutable native model and
///   intrinsically completed findings. A consuming replay encodes and decodes that same held model
///   once. Raw replay exposes no writer admission. Accepted replay first consumes completed
///   diagnostics through ParseWarnings and actual recovery admission.  Twelve authored
///   interposed-word controls select digit validation independently from the main speaker word
///   count. Actual schema validation JSON location withdrawal redaction spelling and origin-43
///   event/word source slices remain distinct wire and semantic obligations for both backends.
/// State: [spec-curated-inputs]
/// Concurrency: [spec-curated-isolation]
#[test]
fn interposed_words_keep_lexical_validity_through_model_and_json() {
    let schema = serde_json::to_value(schemars::schema_for!(talkbank_model::ChatFile)).unwrap();
    let schema = jsonschema::validator_for(&schema).unwrap();
    /// Whether an interposed word's digits make the example invalid.
    #[derive(Clone, Copy)]
    enum Digits {
        Refused,
        Absent,
    }
    // The paired interposed-word examples of E220. The quotation,
    // phonological and sign controls are held until their CHECK
    // disagreement is ruled on.
    const EXAMPLES: [(&str, Digits); 9] = [
        ("root-violates.cha", Digits::Refused),
        ("root-legal.cha", Digits::Absent),
        ("angle-violates.cha", Digits::Refused),
        ("angle-legal.cha", Digits::Absent),
        ("quotation-violates.cha", Digits::Refused),
        ("phonological-violates.cha", Digits::Refused),
        ("sign-violates.cha", Digits::Refused),
        ("explicit-language-violates.cha", Digits::Refused),
        ("explicit-language-legal.cha", Digits::Absent),
    ];
    fn check(parser: &impl ChatParser, schema: &jsonschema::Validator) {
        for (name, digits) in EXAMPLES {
            let source =
                talkbank_parser_tests::repo_paths::spec_example(&format!("rules/E220/{name}"));
            let source = source.as_str();
            let invalid = matches!(digits, Digits::Refused);
            let captured = crate::source_capture::NativeCapture::observe(parser, source, 43);
            assert!(
                captured.diagnostics().is_empty(),
                "{:?}",
                captured.diagnostics()
            );
            let captured = captured.admit().replay();
            let file = captured.native();
            // The JSON imports exactly when the example is valid; an invalid
            // one is refused with the model it decoded.
            assert_eq!(
                captured.imported().is_ok(),
                !invalid,
                "{} example {name}",
                parser.parser_name()
            );
            let restored = match captured.imported() {
                Ok(valid) => valid.document(),
                Err(_) => captured.rejected().document(),
            };
            let wire: serde_json::Value = serde_json::from_slice(captured.json()).unwrap();
            let schema_errors: Vec<_> = schema
                .iter_errors(&wire)
                .map(|error| error.to_string())
                .collect();
            assert!(schema_errors.is_empty(), "{schema_errors:?}");
            let native_spelling = file.unvalidated_text().into_unvalidated_string();
            for (representation, retained) in [
                (Representation::Parsed, file.document()),
                (Representation::Json, restored),
            ] {
                let validation = ErrorCollector::new();
                retained.clone().report(
                    talkbank_model::validation::ReportCoverage::new(
                        talkbank_model::RuleSelection::new(),
                        talkbank_model::validation::AlignmentValidation::Structure,
                    ),
                    &validation,
                    TranscriptName::Anonymous,
                );
                let diagnostics = validation.into_vec();
                assert_eq!(
                    diagnostics
                        .iter()
                        .filter(|error| error.code == ErrorCode::IllegalDigits)
                        .count(),
                    usize::from(invalid),
                    "{} example {name}: {diagnostics:?}",
                    parser.parser_name()
                );
                assert!(
                    diagnostics
                        .iter()
                        .all(|error| error.code == ErrorCode::IllegalDigits)
                );
                if let (true, Representation::Parsed) = (diagnostics.is_empty(), representation) {
                    let sanitized = talkbank_transform::redact::sanitize(
                        file.clone()
                            .align()
                            .validated(
                                talkbank_model::RuleSelection::new(),
                                &talkbank_model::NullErrorSink,
                                talkbank_model::model::TranscriptName::Anonymous,
                            )
                            .expect("a parsed interposed word is valid"),
                        &talkbank_transform::redact::SanitizationPolicy::strict(),
                        &talkbank_model::NullErrorSink,
                    )
                    .unwrap();
                    assert!(sanitized.to_chat_string().contains("&*MOT:redacted"));
                }
                let main = &retained.utterances().next().unwrap().main;
                let mut words = Vec::new();
                walk_words(&main.content.content, None, &mut |item| {
                    if let WordItem::Word(word) = item {
                        words.push(word.raw_text());
                    }
                });
                assert_eq!(words, ["hello"]);
                let mut event_count = 0;
                walk_content(&main.content.content, None, &mut |item| {
                    if let ContentItem::OtherSpokenEvent(event) = item {
                        event_count += 1;
                        for (location, spelling) in [
                            (event.location, event.to_chat_string()),
                            (event.word().location, event.word().raw_text()),
                        ] {
                            match representation {
                                Representation::Parsed => {
                                    let span = location
                                        .span()
                                        .expect("source-derived event and word locations");
                                    assert_eq!(captured.native_text(span), Some(spelling.as_str()));
                                }
                                Representation::Json => assert!(location.span().is_none()),
                            }
                        }
                    }
                });
                assert_eq!(event_count, 1);
                if let Representation::Json = representation {
                    assert_eq!(
                        retained.unvalidated_text().into_unvalidated_string(),
                        native_spelling
                    );
                }
            }
        }
    }
    check(&talkbank_parser_re2c::Re2cParser::new(), &schema);
    check(&talkbank_parser::TreeSitterParser::new().unwrap(), &schema);
}

/// Guards: Both parser peers keep every damaged interposed event as one unreadable stretch
///   holding its bytes, report it once over those bytes, retain its independent
///   neighbors, and taint only the recovered turn's main tier.
/// Kind: boundary
/// Not a type: `UnreadableContent` holds the bytes, but which bytes a parser's recovery
///   takes is decided by each grammar over actual UTF-8: the stretch must be the whole
///   event, no more (neighboring events, words and pauses stay their own items, and the
///   next turn is kept) and no less (writing the model back restores the event).
/// State: Owned parsers, authored files, and in-memory line-ending variants.
/// Concurrency: Each variant owns its source and findings.
#[test]
fn interposed_recovery_retains_the_surrounding_turns() {
    use crate::source_capture::NativeCapture;
    use talkbank_model::model::ParseHealthTier;

    let cases = [
        include_str!(
            "../../../../spec/rules/E316/interposed-speech-has-one-delimiter-before-its-word.cha"
        ),
        include_str!(
            "../../../../spec/rules/E316/one-colon-introduces-a-contiguous-interposed-word.cha"
        ),
        include_str!(
            "../../../../spec/rules/E316/a-following-interposed-event-belongs-to-its-own-speaker.cha"
        ),
        include_str!(
            "../../../../spec/rules/E316/consecutive-damaged-interposed-events-keep-separate-delimite.cha"
        ),
        include_str!(
            "../../../../spec/rules/E316/a-nonword-event-keeps-its-source-after-a-damaged-interposed.cha"
        ),
        include_str!(
            "../../../../spec/rules/E316/a-pause-remains-a-separate-item-after-a-damaged-interposed-w.cha"
        ),
    ];

    fn check(parser: &impl ChatParser, cases: &[&str]) {
        for ending in ["\n", "\r\n", "\r"] {
            for case in cases {
                let source = case.replace('\n', ending);
                let observed = NativeCapture::observe(parser, &source, 43);
                let located: Vec<_> = observed
                    .diagnostics()
                    .iter()
                    .map(|finding| {
                        assert_eq!(finding.code, ErrorCode::UnparsableContent);
                        let span = finding
                            .location
                            .span()
                            .expect("a stretch has a source span");
                        let text = observed
                            .native_text(span)
                            .expect("the span is the source's");
                        assert!(text.starts_with("&*MOT::"), "{text:?}");
                        span.start()
                    })
                    .collect();
                let expected: Vec<_> = source
                    .match_indices("::")
                    .map(|(at, _)| 43 + at - "&*MOT".len())
                    .collect();
                assert_eq!(located, expected, "{source:?}");
                let mut turns = observed.document().utterances();
                let first = turns.next().expect("surrounding host words survived");
                let last = turns.next().expect("following turn survived");
                assert!(turns.next().is_none());
                // The writer gives the line back as written: a damaged event
                // is kept as its bytes, never repaired or dropped.
                let written = case.lines().find(|line| line.starts_with("*CHI:"));
                assert_eq!(Some(first.main.to_chat_string().trim_end()), written);
                assert_eq!(last.main.to_chat_string().trim_end(), "*MOT:\tall right .");
                // Removed content withdraws the recovered turn's main-tier
                // alignment trust on both peers; a legal control and the
                // clean following turn keep it.
                assert_eq!(
                    first.parse_health().is_tier_tainted(ParseHealthTier::Main),
                    !expected.is_empty(),
                    "{} {source:?}",
                    std::any::type_name_of_val(parser)
                );
                assert!(
                    last.parse_health().is_tier_clean(ParseHealthTier::Main),
                    "{} {source:?}",
                    std::any::type_name_of_val(parser)
                );
            }
        }
    }

    check(
        &talkbank_parser::TreeSitterParser::new().expect("grammar"),
        &cases,
    );
    check(&talkbank_parser_re2c::Re2cParser::new(), &cases);
}
