//! Authored dependency edges retain their diagnostic meaning across backends.

use talkbank_model::model::TranscriptName;
use talkbank_model::{ChatParser, ErrorCode, ErrorCollector};

#[derive(Clone, Copy)]
enum ExpectedGraph {
    Cycle,
    Valid,
    CycleWithIndexFault,
    IndexFault,
}

impl ExpectedGraph {
    fn codes(self) -> (&'static [ErrorCode], &'static [ErrorCode]) {
        use ErrorCode::{
            GraCircularDependency as Cycle, GraMultipleRoots as Roots, GraNoRoot as NoRoot,
            GraNonSequentialIndex as Index,
        };
        match self {
            Self::Cycle => (&[Cycle], &[NoRoot, Index]),
            Self::Valid => (&[], &[Cycle, NoRoot, Index, Roots]),
            Self::CycleWithIndexFault => (&[Cycle, Index], &[NoRoot]),
            Self::IndexFault => (&[Index], &[Cycle, NoRoot, Roots]),
        }
    }
}

/// Guards: Dependency graphs retain independent cycle and index findings
/// Kind: policy
/// Not a type: ExpectedGraph closes the four authored graph outcomes and derives required/forbidden
///   codes together, excluding contradictory case setup. Native and decoded documents each consume
///   into a ModelReview retaining their original model, alignment and intrinsically completed
///   findings. Ten E724 specimens must preserve cycle and nonsequential-index diagnostics
///   independently across both native backends and JSON, with native GRA spans located and imported
///   spans absent.
/// State: Committed dependency specimens are immutable. Each backend and decoded model owns its
///   review and findings.
/// Concurrency: Source bytes are shared read-only between peers. Every native parser and review is
///   locally owned.
#[test]
fn gra_cycle_specs_preserve_all_edges_and_independent_index_findings() {
    use ExpectedGraph::{Cycle, CycleWithIndexFault, IndexFault, Valid};
    let cases = [
        ("rules/E724/two-word-cycle.cha", Cycle),
        ("rules/E724/cycle-through-a-comma.cha", Cycle),
        ("rules/E724/root-headed-by-a-word.cha", Cycle),
        ("rules/E724/chain-to-the-root-control.cha", Valid),
        ("rules/E724/self-headed-root-control.cha", Valid),
        ("rules/E724/self-headed-non-root.cha", Cycle),
        (
            "rules/E724/repeated-index-root-first.cha",
            CycleWithIndexFault,
        ),
        (
            "rules/E724/repeated-index-cycle-first.cha",
            CycleWithIndexFault,
        ),
        ("rules/E724/repeated-acyclic-edges.cha", IndexFault),
        ("rules/E724/cycle-beside-a-root.cha", Cycle),
    ];

    fn check(parser: &impl ChatParser, source: &str, example: &str, expected: ExpectedGraph) {
        let errors = ErrorCollector::new();
        let file = parser
            .parse_chat_file(source, 41, &errors)
            .into_option()
            .unwrap();
        assert!(
            errors.is_empty(),
            "{} example {}: {:?}",
            parser.parser_name(),
            example,
            errors.to_vec()
        );
        let review = file
            .review_with_policy(
                talkbank_model::RuleSelection::new(),
                TranscriptName::Anonymous,
            )
            .expect("native GRA review completes");
        let findings = review.diagnostics();
        let (required, forbidden) = expected.codes();
        for code in required {
            let matching = findings
                .iter()
                .filter(|error| error.code == *code)
                .collect::<Vec<_>>();
            assert_eq!(
                matching.len(),
                1,
                "{} example {} {code}: {findings:?}",
                parser.parser_name(),
                example
            );
            let span = matching[0].location.span().unwrap();
            assert!(span.start() >= 41 && span.end() <= 41 + source.len());
            assert!(source[span.start() - 41..].starts_with("%gra:"));
        }
        for code in forbidden {
            assert!(
                !findings.iter().any(|error| error.code == *code),
                "{} example {} {code}: {findings:?}",
                parser.parser_name(),
                example
            );
        }
        // The parse's own wire; its computed alignments are presentation the
        // import discards, so the uncomputed parse writes the same model.
        let rules = review.rules();
        let (parse, _) = review.into_uncomputed();
        let wire = serde_json::to_value(&parse).unwrap();
        let restored: talkbank_model::model::ChatFile =
            talkbank_parser_tests::test_error::json_import(&(wire).to_string()).unwrap();
        let restored = restored
            .review_with_policy(rules, TranscriptName::Anonymous)
            .expect("imported GRA review completes");
        let findings = restored.diagnostics();
        for code in required {
            let matching = findings
                .iter()
                .filter(|error| error.code == *code)
                .collect::<Vec<_>>();
            assert_eq!(
                matching.len(),
                1,
                "JSON example {} {code}: {findings:?}",
                example
            );
            assert!(matching[0].location.span().is_none());
        }
        for code in forbidden {
            assert!(
                !findings.iter().any(|error| error.code == *code),
                "JSON example {} {code}: {findings:?}",
                example
            );
        }
    }

    let primary = talkbank_parser::TreeSitterParser::new().unwrap();
    let native = talkbank_parser_re2c::Re2cParser::new();
    for (example, expected) in cases {
        let source = talkbank_parser_tests::repo_paths::spec_example(example);
        check(&primary, &source, example, expected);
        check(&native, &source, example, expected);
    }
}
