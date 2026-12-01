//! Numeric phonology pauses from the authored E737/E738 controls.

use super::comparison::PairObservation;
use super::{ComparisonBatch, both_parsers, compare_parses};
use crate::fixture_utils::LineEnding;
use talkbank_model::model::{DependentTier, TranscriptName};
use talkbank_model::{ChatParser, ErrorCollector, LenientChatFile, ParseOutcome, RuleSelection};
use talkbank_parser_tests::repo_paths::spec_example;

fn validated(
    parser: &impl ChatParser,
    input: &str,
    origin: usize,
    rules: RuleSelection,
    name: TranscriptName<'_>,
    errors: &ErrorCollector,
) -> ParseOutcome<LenientChatFile> {
    match parser.parse_chat_file(input, origin, errors) {
        ParseOutcome::Parsed(mut file) => {
            file.report(
                talkbank_model::validation::ReportCoverage::new(
                    rules,
                    talkbank_model::validation::AlignmentValidation::IncludeTierAlignment,
                ),
                errors,
                name,
            );
            ParseOutcome::Parsed(file)
        }
        ParseOutcome::Rejected => ParseOutcome::Rejected,
    }
}

/// Guards: Numeric phonology pauses retain validated semantic agreement
/// Kind: contract
/// Not a type: `PairObservation` retains both actual admitted parse-and-validation outcomes. Its
///   primary-model borrow preserves the computation used by peer comparison, while source bytes
///   names and rules remain held by the authored example.  E737 and E738 numeric pause controls
///   retain source names rule profiles all transports and original tier extents. `PairObservation`
///   lends its admitted primary model for fragment selection so two whole-file reparses disappear.
/// State: [spec-examples-reference]
/// Concurrency: [spec-examples-once]
#[test]
fn authored_numeric_phonology_pauses_agree() -> Result<(), String> {
    let (ts, re2c) = both_parsers();
    let mut batch = ComparisonBatch::default();
    let mut tier_witnesses = 0;
    // Each control holds every pause form on its source tier and its
    // syllabification: %mod and %modsyl, then %pho and %phosyl.
    for filename in [
        "rules/E737/every-pause-form-control.cha",
        "rules/E738/every-pause-form-control.cha",
    ] {
        let source = spec_example(filename);
        let name = || TranscriptName::for_path(std::path::Path::new(filename));
        for ending in LineEnding::ALL {
            let input = ending.apply(&source);
            for origin in [0, 97] {
                let pair = PairObservation::observe(
                    |errors| validated(&ts, &input, origin, RuleSelection::new(), name(), errors),
                    |errors| validated(&re2c, &input, origin, RuleSelection::new(), name(), errors),
                );
                batch.record(
                    format!("{filename} {ending:?} origin={origin}"),
                    pair.agreement(),
                );
                if matches!(ending, LineEnding::Authored) && origin == 0 {
                    let file = pair.primary_model()?;
                    for utterance in file.utterances() {
                        for entry in &utterance.dependent_tiers {
                            if !matches!(&entry.tier, DependentTier::Pho(_) | DependentTier::Mod(_))
                            {
                                continue;
                            }
                            let span = entry.content_span().expect("authored tier geometry");
                            let input = source.get(span.to_range()).expect("source-bound tier");
                            tier_witnesses += 1;
                            for origin in [0, span.start()] {
                                batch.record(
                                    format!("{filename} phonology tier origin={origin}"),
                                    compare_parses(
                                        |errors| {
                                            ChatParser::parse_pho_tier(&ts, input, origin, errors)
                                        },
                                        |errors| re2c.parse_pho_tier(input, origin, errors),
                                    ),
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    // The same original numeric spelling appears in both selected examples.
    for origin in [0, 97] {
        batch.record(
            format!("authored phonology word origin={origin}"),
            compare_parses(
                |errors| ChatParser::parse_pho_word(&ts, "(1:02.5)", origin, errors),
                |errors| re2c.parse_pho_word("(1:02.5)", origin, errors),
            ),
        );
    }
    assert_eq!(
        tier_witnesses, 2,
        "both authored phonology tiers were exercised"
    );
    batch.finish()
}
