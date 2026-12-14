//! Isolated annotation-position faults must survive each public fragment route.

use super::{
    CaseReport, Detection, ExampleOrdinal, Invocation, SpecLabel, clean, deck::Api, parse_pair,
    source_findings,
};
use crate::fixture_utils::LineEnding;

#[derive(Clone, Copy)]
enum Expected {
    Clean,
    Error,
}

fn check(label: &str, sample: super::Sample<'_>, expected: Expected, failures: &mut Vec<String>) {
    source_findings(label, &sample, failures);
    match expected {
        Expected::Clean => clean(label, &sample, failures),
        Expected::Error => {
            let origin = sample.origin();
            let [tree_sitter, re2c] = sample.reports;
            let report = CaseReport {
                label: SpecLabel::new(label, ExampleOrdinal::from_zero_based(0)),
                tree_sitter,
                re2c,
            };
            if !matches!(report.detection(), Detection::BothRejected) {
                failures.push(format!("{label} at {}: {}", origin, report.detail()));
            }
        }
    }
}

/// Guards: Misplaced annotations retain errors through public fragment routes
/// Kind: contract
/// Not a type: The admitted specification population and private `SpecCorpus` construction
///   carry admitted names, examples and rule selection. Native parse findings remain associated
///   with the invocation until completion.  Authored orphan replacement annotations and a lexical
///   word with attached syntax must trigger the main utterance and standalone-word boundaries.
/// State: [spec-examples-reference]
/// Concurrency: [spec-examples-once]
#[test]
fn annotation_positions_are_not_silently_dropped_by_fragment_apis() -> Result<(), String> {
    // Each authored example (its page and file under `spec/rules`) isolates
    // one fault on one main tier. The first
    // is also the word control below.
    let examples = [
        (
            "E781/word-replacement-precedes-its-scoped-annotation.cha",
            Expected::Clean,
        ),
        (
            "E759/event-accepts-a-scoped-annotation.cha",
            Expected::Clean,
        ),
        (
            "E759/action-accepts-a-scoped-annotation.cha",
            Expected::Clean,
        ),
        (
            "E759/group-accepts-a-scoped-annotation.cha",
            Expected::Clean,
        ),
        (
            "E759/quotation-accepts-a-scoped-annotation.cha",
            Expected::Clean,
        ),
        (
            "E316/language-precode-precedes-content.cha",
            Expected::Clean,
        ),
        ("E783/postcode-follows-the-terminator.cha", Expected::Clean),
        ("E207/language-precode-after-word.cha", Expected::Error),
        (
            "E783/postcode-before-terminator-after-word.cha",
            Expected::Error,
        ),
        ("E207/language-precode-after-event.cha", Expected::Error),
        (
            "E783/postcode-before-terminator-after-event.cha",
            Expected::Error,
        ),
        ("E207/language-precode-after-action.cha", Expected::Error),
        (
            "E783/postcode-before-terminator-after-action.cha",
            Expected::Error,
        ),
        (
            "E207/language-precode-after-annotated-group.cha",
            Expected::Error,
        ),
        (
            "E783/postcode-before-terminator-after-annotated-group.cha",
            Expected::Error,
        ),
        ("E207/language-precode-after-quotation.cha", Expected::Error),
        (
            "E783/postcode-before-terminator-after-quotation.cha",
            Expected::Error,
        ),
        (
            "E781/replacement-cannot-attach-to-event.cha",
            Expected::Error,
        ),
        (
            "E781/replacement-cannot-attach-to-action.cha",
            Expected::Error,
        ),
        (
            "E781/replacement-cannot-attach-to-annotated-group.cha",
            Expected::Error,
        ),
        (
            "E781/replacement-cannot-attach-to-quotation.cha",
            Expected::Error,
        ),
        (
            "E781/replacement-cannot-follow-a-scoped-word-annotation.cha",
            Expected::Error,
        ),
        (
            "E781/a-word-cannot-carry-two-replacements.cha",
            Expected::Error,
        ),
        (
            "E757/a-glued-word-annotation-lacks-required-whitespace.cha",
            Expected::Error,
        ),
        (
            "E757/a-glued-replacement-lacks-required-whitespace.cha",
            Expected::Error,
        ),
        (
            "E757/a-glued-event-annotation-lacks-required-whitespace.cha",
            Expected::Error,
        ),
        (
            "E757/a-glued-action-annotation-lacks-required-whitespace.cha",
            Expected::Error,
        ),
        (
            "E757/a-glued-group-annotation-lacks-required-whitespace.cha",
            Expected::Error,
        ),
    ];
    let primary = talkbank_parser::TreeSitterParser::new().map_err(|error| error.to_string())?;
    let native = talkbank_parser_re2c::Re2cParser::new();
    let mut failures = Vec::new();
    let mut observed = 0;
    for (name, expected) in examples {
        let source = talkbank_parser_tests::repo_paths::spec_example(&format!("rules/{name}"));
        // This specification deliberately gives each isolated fault one main
        // tier. Select those exact source bytes, retaining the authored newline.
        let mut mains = source
            .split_inclusive('\n')
            .filter(|line| line.starts_with("*CHI:\t"));
        let main = mains.next().ok_or("missing authored main tier")?;
        if mains.next().is_some() {
            return Err("annotation position case must have one main tier".to_owned());
        }
        for ending in LineEnding::ALL {
            let input = ending.apply(main);
            for api in [Api::Main, Api::Utterance] {
                let label = format!("{name} {api:?} {ending:?}");
                for sample in parse_pair((&primary, &native), api, Invocation::Implicit, &input) {
                    check(&label, sample, expected, &mut failures);
                    observed += 1;
                }
            }
        }
    }
    // A legal word WITH attached syntax is still not a standalone lexical word.
    // Select both controls from the first authored example, not a new transcript.
    let source =
        talkbank_parser_tests::repo_paths::spec_example(&format!("rules/{}", examples[0].0));
    let line = source
        .split_inclusive('\n')
        .find(|line| line.starts_with("*CHI:\t"))
        .ok_or("word control missing")?;
    let attached = line
        .strip_prefix("*CHI:\t")
        .and_then(|body| body.strip_suffix(" .\n"))
        .ok_or("word control boundary changed")?;
    let (word, _) = attached
        .split_once(" [: ")
        .ok_or("word replacement control changed")?;
    for (input, expected) in [(word, Expected::Clean), (attached, Expected::Error)] {
        for sample in parse_pair((&primary, &native), Api::Word, Invocation::Implicit, input) {
            check(
                "standalone word excludes attached annotations",
                sample,
                expected,
                &mut failures,
            );
            observed += 1;
        }
    }
    assert!(
        observed > 4,
        "the annotation position population must be present"
    );
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}
