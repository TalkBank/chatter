//! Timing projections are all-or-nothing over the complete authored tier.

use talkbank_model::model::dependent_tier::TimSegment;
use talkbank_model::model::{DependentTier, TranscriptName, ValidationTagged};
use talkbank_model::{ChatParser, ErrorCode, ErrorCollector};

/// Guards: Rejected timing range endpoints retain raw text and release no partial prefix
/// Kind: boundary
/// Not a type: Expected is a closed complete/unsupported policy choice. TimTier privately parses
///   its complete raw body and retains either all segments or an explicit unsupported projection.
///   Wire reconstruction uses that same checked constructor.  Three authored E603 controls through
///   both native backends and real TimTier JSON must preserve exact source spelling. Only the
///   complete time/range form can expose its precise two segments; either malformed endpoint must
///   yield no projection and exactly E603.
/// State: three committed E603 examples, a time-and-range control and its two invalid ranges,
///   each read once and parsed by both backends into locally owned models; no file is written.
/// Concurrency: none
#[test]
fn range_endpoint_rejection_preserves_text_without_partial_segments() {
    enum Expected {
        Complete,
        Unsupported,
    }
    fn check(parser: &impl ChatParser, source: &str, expected: &Expected) {
        let errors = ErrorCollector::new();
        let mut file = parser
            .parse_chat_file(source, 19, &errors)
            .into_option()
            .unwrap();
        assert!(errors.is_empty());
        let tiers: Vec<_> = file
            .utterances()
            .flat_map(|utterance| &utterance.dependent_tiers)
            .collect();
        let [entry] = tiers.as_slice() else {
            panic!("expected one timing tier");
        };
        let DependentTier::Tim(tier) = &entry.tier else {
            panic!("expected timing model");
        };
        let raw = source
            .lines()
            .find_map(|line| line.strip_prefix("%tim:\t"))
            .unwrap();
        assert_eq!(tier.as_str(), raw);
        let decoded = serde_json::from_value::<talkbank_model::model::dependent_tier::TimTier>(
            serde_json::to_value(tier).unwrap(),
        )
        .unwrap();
        assert_eq!(decoded.as_str(), raw);
        assert_eq!(decoded.segments(), tier.segments());
        for value in [tier, &decoded] {
            match expected {
                Expected::Complete => {
                    assert!(!value.has_validation_issue());
                    let [TimSegment::Single(single), TimSegment::Range { start, end }] =
                        value.segments()
                    else {
                        panic!("expected complete two-segment projection");
                    };
                    assert_eq!((single.hours, single.minutes, single.seconds), (0, 7, 55));
                    assert_eq!((start.hours, start.minutes, start.seconds), (0, 1, 30));
                    assert_eq!((end.hours, end.minutes, end.seconds), (0, 2, 0));
                }
                Expected::Unsupported => {
                    assert!(value.has_validation_issue());
                    assert!(value.segments().is_empty(), "no valid prefix may escape");
                }
            }
        }
        let findings = ErrorCollector::new();
        file.report(
            talkbank_model::validation::ReportCoverage::new(
                talkbank_model::RuleSelection::new(),
                talkbank_model::validation::AlignmentValidation::Structure,
            ),
            &findings,
            TranscriptName::Anonymous,
        );
        let codes: Vec<_> = findings
            .into_vec()
            .into_iter()
            .map(|finding| finding.code)
            .collect();
        match expected {
            Expected::Complete => assert!(codes.is_empty(), "{codes:?}"),
            Expected::Unsupported => assert_eq!(codes, [ErrorCode::InvalidTimTierFormat]),
        }
    }
    let tree = talkbank_parser::TreeSitterParser::new().unwrap();
    let native = talkbank_parser_re2c::Re2cParser::new();
    for (example, expected) in [
        ("rules/E603/time-and-range.cha", Expected::Complete),
        (
            "rules/E603/range-start-not-a-time.cha",
            Expected::Unsupported,
        ),
        ("rules/E603/range-end-not-a-time.cha", Expected::Unsupported),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(example);
        check(&tree, &source, &expected);
        check(&native, &source, &expected);
    }
}
