//! GRA source lowering and lexical admission; graph validity remains separate.

use talkbank_model::model::{ChatFile, GraTier, GrammaticalRelation, TranscriptName, WriteChat};
use talkbank_model::{ChatParser, ErrorCode, ErrorCollector};

// Test concurrency talkbank-parser-tests-gra-label-corpus-isolation: both peers borrow immutable
// fixture snapshots. Their parsers, counts and completed diagnostics are independently owned.

// Test state talkbank-parser-tests-gra-label-corpus-state: committed spec and corpus bytes are
// form the source inventory. Native parses and JSON imports are local.

/// Guards: GRA wire and schema reject empty tiers and malformed labels while
///   preserving the spelling of admitted relations.
/// Kind: wire
/// Not a type: A constructed GRA tier already has at least one relation.
///   The JSON array and label bytes still pass through independent schema
///   and serde readers. They must agree on empty, malformed, and valid inputs.
/// State: In-memory JSON and generated schema exercise the two wire readers.
/// Concurrency: none
#[test]
fn grammatical_relation_wire_and_schema_refuse_token_boundaries() {
    let schema = serde_json::to_value(schemars::schema_for!(GraTier)).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    let empty = serde_json::json!({"tier_type": "Gra", "relations": []});
    assert!(!validator.is_valid(&empty));
    assert!(serde_json::from_value::<GraTier>(empty).is_err());
    let complete = serde_json::json!({
        "tier_type": "Gra",
        "relations": [{"index": 1, "head": 0, "relation": "ROOT"}],
    });
    assert!(validator.is_valid(&complete));
    let tier: GraTier = serde_json::from_value(complete.clone()).unwrap();
    assert_eq!(serde_json::to_value(tier).unwrap(), complete);

    let schema = serde_json::to_value(schemars::schema_for!(GrammaticalRelation)).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    for invalid in [
        serde_json::json!(null),
        serde_json::json!(true),
        serde_json::json!(1),
        serde_json::json!([]),
        serde_json::json!({}),
        serde_json::json!(""),
        serde_json::json!("ROOT-X\n@End"),
        serde_json::json!("ROOT-X|2|1|DEP"),
        serde_json::json!("ROOT-X Y"),
        serde_json::json!("ROOT-X\tY"),
        serde_json::json!("ROOT-X\rY"),
        serde_json::json!("ROOT-X\0Y"),
        serde_json::json!("ROOTé"),
        serde_json::json!("ROOT_"),
        serde_json::json!("1ROOT"),
        serde_json::json!("-ROOT"),
    ] {
        let wire = serde_json::json!({"index": 1, "head": 0, "relation": invalid});
        assert!(!validator.is_valid(&wire), "schema admitted {wire}");
        assert!(
            serde_json::from_value::<GrammaticalRelation>(wire.clone()).is_err(),
            "wire admitted {wire}"
        );
    }
    for text in [
        "ROOT",
        "root",
        "ROOT-x",
        "NSUBJ-CUSTOM-PART",
        "NSUBJJ",
        "A--B",
        "CUSTOM42-",
    ] {
        let wire = serde_json::json!({"index": 1, "head": 0, "relation": text});
        assert!(validator.is_valid(&wire), "schema refused token {text}");
        let relation: GrammaticalRelation = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(relation.relation().as_str(), text);
        assert_eq!(relation.to_chat_string(), format!("1|0|{text}"));
        assert_eq!(serde_json::to_value(relation).unwrap(), wire);
    }
}

fn check_gra_label_contracts(
    parser: &impl ChatParser,
    directory: &talkbank_parser_tests::example_claims::ExampleDirectory,
) {
    for entry in directory.sources() {
        let (row, text) = entry.unwrap();
        let errors = ErrorCollector::new();
        let source = text.as_str();
        let mut file = parser
            .parse_chat_file(source, 37, &errors)
            .into_option()
            .unwrap();
        assert!(
            errors.is_empty(),
            "{}: {:?}",
            parser.parser_name(),
            errors.to_vec()
        );
        let mut witnessed = 0;
        for utterance in file.utterances() {
            let gra = utterance.gra_tier().unwrap();
            for relation in gra.relations() {
                let spelling = relation.to_chat_string();
                assert!(source.contains(&spelling));
                let fragment = parser
                    .parse_gra_relation(&spelling, 73, &errors)
                    .into_option()
                    .unwrap();
                assert_eq!(&fragment, relation);
                assert_eq!(
                    serde_json::to_value(relation.relation()).unwrap(),
                    relation.relation().as_str()
                );
                witnessed += 1;
            }
        }
        assert!(witnessed > 0);
        assert!(
            errors.is_empty(),
            "{}: {:?}",
            parser.parser_name(),
            errors.to_vec()
        );
        file.report(
            talkbank_model::validation::ReportCoverage::complete(),
            &errors,
            TranscriptName::Anonymous,
        );
        // As many E761 findings as the example's claim lists.
        let expected = row
            .claim()
            .decided()
            .filter(|decided| decided.code == ErrorCode::GraRelationHeadNotUniversal)
            .count();
        let completed = talkbank_model::CompletedDiagnostics::admit(errors.into_vec())
            .expect("GRA label validation completes");
        let findings: Vec<_> = completed
            .diagnostics()
            .iter()
            .filter(|error| error.code == ErrorCode::GraRelationHeadNotUniversal)
            .collect();
        assert_eq!(
            findings.len(),
            expected,
            "{} {}",
            parser.parser_name(),
            row.file().display()
        );
        if source.contains("NSUBJJ-CUSTOM-PART") {
            let finding = findings.first().expect("the authored nonuniversal head");
            let tier = file
                .utterances()
                .next()
                .and_then(talkbank_model::Utterance::gra_tier)
                .expect("authored subtype tier");
            assert_eq!(finding.location.span(), tier.location.span());
            assert!(finding.message.contains("1|2|NSUBJJ-CUSTOM-PART"));
            assert!(finding.message.contains("(head \"NSUBJJ\")"));
        }

        let mut restored: ChatFile = talkbank_parser_tests::test_error::json_import(
            &(serde_json::to_value(&file).unwrap()).to_string(),
        )
        .unwrap();
        let errors = ErrorCollector::new();
        restored.report(
            talkbank_model::validation::ReportCoverage::complete(),
            &errors,
            TranscriptName::Anonymous,
        );
        let completed = talkbank_model::CompletedDiagnostics::admit(errors.into_vec())
            .expect("GRA label validation completes");
        let findings: Vec<_> = completed
            .diagnostics()
            .iter()
            .filter(|error| error.code == ErrorCode::GraRelationHeadNotUniversal)
            .collect();
        assert_eq!(
            findings.len(),
            expected,
            "JSON {} {}",
            parser.parser_name(),
            row.file().display()
        );
    }
}

fn check_dependent_tier_order(parser: &impl ChatParser) {
    use talkbank_model::RuleSelection;

    let source = include_str!(
        "../../../../spec/rules/E401/duplicate-gra-with-independent-tier-findings.cha"
    );
    let checked =
        crate::source_capture::AdmittedReview::parse(parser, source, RuleSelection::new());
    let actual: Vec<_> = checked
        .findings()
        .map(|(finding, _)| {
            (
                finding.code,
                finding.location.span().expect("native tier span").start(),
            )
        })
        .collect();
    let expected = [
        (
            ErrorCode::DuplicateDependentTier,
            "%gra:\t1|2|DET 2|0|ROOT 3|2|PUNCT\n",
        ),
        (
            ErrorCode::GraRelationHeadNotUniversal,
            "%gra:\t1|2|DET 2|0|ROOT 3|2|PUNCTT",
        ),
        (ErrorCode::GraWithoutMor, "*CHI:"),
        (ErrorCode::CommentedStandardTier, "%xmor:"),
        (ErrorCode::InvalidTimTierFormat, "%tim:"),
        (ErrorCode::UnsupportedDependentTier, "%foo:"),
    ]
    .map(|(code, anchor)| (code, source.find(anchor).expect("authored tier")));
    assert_eq!(actual, expected, "{}", parser.parser_name());
}

/// Guards: GRA spelling and vocabulary findings survive native and wire
///   lowering, including the exact subtype and offending relation. Tier
///   findings preserve their order and anchors across validation phases.
/// Kind: contract
/// Not a type: The tier inventory carries actual labels and syntax trust.
///   The authored nonuniversal head and the mixed tier sequence still decide
///   which findings are emitted, their order and their source positions.
///   Rebased fragments and JSON independently cross transport boundaries.
/// State: [talkbank-parser-tests-gra-label-corpus-state]
/// Concurrency: [talkbank-parser-tests-gra-label-corpus-isolation]
#[test]
fn authored_gra_labels_preserve_source_wire_and_vocabulary_in_both_backends() {
    let directory = talkbank_parser_tests::example_claims::ExampleDirectory::rule(
        ErrorCode::GraRelationHeadNotUniversal,
    )
    .expect("authored GRA label controls");
    let tree = talkbank_parser::TreeSitterParser::new().unwrap();
    let native = talkbank_parser_re2c::Re2cParser::new();
    check_gra_label_contracts(&tree, &directory);
    check_gra_label_contracts(&native, &directory);
    check_dependent_tier_order(&tree);
    check_dependent_tier_order(&native);
}
