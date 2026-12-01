//! An `@ID` language list with an empty item is reported where it is born and
//! never reaches a transform.
//!
//! This public-source workflow is registered once in the canonical validation
//! family; it does not require identical recovery shapes from the peer parsers.

/// Guards: An `@ID` language list with an empty item (`eng,,ara`, `,`) is E510 at parse time
///   in the re2c backend (ruling of 2026-11-18), keeps the participant's `@ID` without an
///   undefined-speaker cascade, and is refused by every writer admission, on the model's
///   recovery state even when no diagnostic travels with it; the `@ID` fragment alone is refused.
/// Kind: boundary
/// Not a type: `IdLanguages::WithEmptyItems` makes the recovery visible on the model, so error-free
///   admission refuses it without the diagnostics; what remains is that the re2c lexer, header
///   lowering and trait fragment entry each turn these real bytes
///   into that state and report E510 once. Five comma and space forms across three line endings
///   are real lexical inputs; the legal control runs once first.
/// State: [spec-curated-inputs]
/// Concurrency: [spec-curated-isolation]
#[test]
fn native_id_language_empty_items_are_reported_and_refuse_writers() {
    use talkbank_model::{
        ChatParser, ErrorCode, ErrorCollector, ErrorFreeChatFile, Header, ParseOutcome,
        ParseProduct, ParseRefusal,
    };
    let parser = talkbank_parser_re2c::Re2cParser::new();
    let original = include_str!("../../../../spec/rules/E510/empty-language.cha");
    fn language_case(original: &str, languages: &str) -> String {
        let (before, after) = original
            .split_once("@ID:\t|")
            .expect("authored empty-language anchor");
        format!("{before}@ID:\t{languages}|{after}")
    }
    let control_source = language_case(original, "eng");
    let control = ErrorFreeChatFile::admit(ParseProduct::parse(&parser, &control_source))
        .expect("the control's @ID parses");
    let mapping =
        talkbank_transform::speaker_id::parse_mapping_spec("CHI=INV:Investigator").unwrap();
    assert!(
        talkbank_transform::speaker_id::apply_mapping_chat(
            &talkbank_parser_tests::test_error::valid_copy(&control),
            &mapping
        )
        .unwrap()
        .contains("*INV:")
    );
    for languages in ["eng,,ara", ",eng", "eng,", ",", "eng, ,ara"] {
        let original = language_case(original, languages);
        let raw = original
            .lines()
            .find(|line| line.starts_with("@ID:"))
            .unwrap();
        // The trait fragment reports E510 and refuses the recovered header.
        let errors = ErrorCollector::new();
        assert!(matches!(
            parser.parse_id_header(raw, 200, &errors),
            ParseOutcome::Rejected
        ));
        assert!(
            errors
                .into_vec()
                .iter()
                .any(|error| error.code == ErrorCode::EmptyIDLanguage),
            "{languages}"
        );
        for ending in ["\n", "\r\n", "\r"] {
            let source = original.replace('\n', ending);
            let errors = ErrorCollector::new();
            let file = parser
                .parse_chat_file(&source, 200, &errors)
                .into_option()
                .unwrap();
            let refusal = ErrorFreeChatFile::admit(ParseProduct::Built {
                file,
                diagnostics: errors.into_vec(),
            })
            .expect_err("an empty language item cannot enter a writer");
            let ParseRefusal::ParseErrors(refused) = refusal else {
                panic!("ordinary rejected ID diagnostics")
            };
            let ParseProduct::Built {
                file,
                diagnostics: findings,
            } = *refused.into_product()
            else {
                panic!("the @ID is still built")
            };
            assert!(
                findings
                    .iter()
                    .any(|error| error.code == ErrorCode::EmptyIDLanguage),
                "{languages}"
            );
            assert!(
                findings
                    .iter()
                    .all(|error| error.code != ErrorCode::SpeakerNotDefined)
            );
            assert!(file.headers().any(|header| matches!(header, Header::ID(_))));
            let unreported = ErrorFreeChatFile::admit(ParseProduct::Built {
                file,
                diagnostics: Vec::new(),
            })
            .expect_err("the model itself holds the empty item");
            assert!(matches!(unreported, ParseRefusal::UnreportedRecovery(_)));
        }
    }
    // A genuinely empty field is still represented as observed absence for E510.
    assert!(
        talkbank_parser_re2c::Re2cParser
            .parse_id_header(
                "@ID:\t|corpus|CHI|||||Target_Child|||",
                0,
                &talkbank_model::NullErrorSink
            )
            .into_option()
            .unwrap()
            .language
            .is_empty()
    );
}
