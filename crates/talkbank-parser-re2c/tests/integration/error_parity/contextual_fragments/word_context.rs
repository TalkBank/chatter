use super::{Api, INVOCATIONS, ModelWitness, clean, parse_pair, source_findings};

/// The declared concrete word API already interprets CA context. Ordinary
/// words cannot detect a trait adapter that drops that information: retain
/// contextual shapes and independent category/content witnesses too.
/// Guards: Contextual word interpretation survives both native trait adapters
/// Kind: contract
/// Not a type: The admitted specification population and private `SpecCorpus` construction
///   carry admitted names, examples and rule selection. Native parse findings remain associated
///   with the invocation until completion. Closed `WordCase` values retain their semantic expectation
///   and `ModelWitness` carries each actual word category and shortening count.  Parenthesized UTF-8
///   CA words must retain their omission category and zero shortening nodes under explicit CA
///   contexts at both origins.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn word_context_preserves_declared_interpretation_and_coordinates() -> Result<(), String> {
    let left = talkbank_parser::TreeSitterParser::new().map_err(|error| error.to_string())?;
    let right = talkbank_parser_re2c::Re2cParser::new();
    let mut failures = Vec::new();
    enum WordCase {
        ContextualOmission,
        Ordinary,
    }
    let inputs = [
        ("(café)", WordCase::ContextualOmission),
        ("⌊(café)", WordCase::ContextualOmission),
        ("(be)cause", WordCase::Ordinary),
        ("0(café)", WordCase::Ordinary),
    ];
    let mut controls = 0;
    for invocation in INVOCATIONS {
        for (input, expected) in &inputs {
            for sample in parse_pair((&left, &right), Api::Word, invocation, input) {
                let label = format!("word interpretation {invocation:?} {input:?}");
                controls += 1;
                clean(&label, &sample, &mut failures);
                source_findings(&label, &sample, &mut failures);
                if invocation.ca() && matches!(expected, WordCase::ContextualOmission) {
                    for (backend, observed) in
                        ["tree-sitter", "re2c"].into_iter().zip(&sample.models)
                    {
                        let expected = ModelWitness::Word {
                            category: Some(talkbank_model::WordCategory::CAOmission),
                            shortenings: 0,
                        };
                        if *observed != expected {
                            failures.push(format!(
                                "{label}: {backend} expected spoken CA omission, got {observed:?}"
                            ));
                        }
                    }
                }
            }
        }
    }
    println!(
        "measured {controls} contextual word controls; {} failed observations",
        failures.len()
    );
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}
