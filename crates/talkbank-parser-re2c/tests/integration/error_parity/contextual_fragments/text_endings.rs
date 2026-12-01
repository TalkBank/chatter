//! Endings and continuations applied to the retained text-tier boundary controls.

use super::{
    CaseReport, Detection, ExampleOrdinal, INVOCATIONS, ModelWitness, SpecLabel, clean, deck,
    parse_pair, source_findings,
};
use deck::Api;

/// Guards: Rejected text never becomes genuine empty source content
/// Kind: boundary
/// Not a type: The admitted specification population and private `SpecCorpus` construction
///   carry admitted names, examples and rule selection. Native parse findings remain associated
///   with the invocation until completion. `ModelWitness` retains actual continuation counts and the
///   existing matrix consumes those facts.  Blank endings unclosed bullets and embedded NUL must
///   reject with completed ordinary errors while actual empty bytes construct an empty tier.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn text_failure_is_distinct_from_genuine_empty_source_content() {
    let (_, control, structural_fault) = deck::BASE
        .iter()
        .find(|(api, _, _)| matches!(api, Api::Com))
        .unwrap();
    for invalid in [
        format!("{control}\n\n"),
        (*structural_fault).to_owned(),
        format!("{control}\0ignored"),
    ] {
        let errors = talkbank_model::ErrorCollector::new();
        let result = talkbank_model::ChatParser::parse_act_tier(
            &talkbank_parser_re2c::Re2cParser,
            &invalid,
            0,
            &errors,
        );
        let completed = talkbank_model::CompletedDiagnostics::admit(errors.into_vec())
            .expect("completed text refusal");
        assert!(result.is_rejected());
        assert!(
            completed
                .diagnostics()
                .iter()
                .any(|finding| finding.is_error())
        );
    }

    let errors = talkbank_model::ErrorCollector::new();
    let empty = talkbank_model::ChatParser::parse_act_tier(
        &talkbank_parser_re2c::Re2cParser,
        "",
        0,
        &errors,
    )
    .into_option()
    .expect("actual source emptiness is representable");
    assert!(empty.content.segments.is_empty());
    assert!(errors.into_vec().is_empty());
}

/// Where a refused blank line sits after a text tier's body.
#[derive(Clone, Copy, Debug)]
enum BlankLine {
    /// The body's ending, then an empty line.
    AtTheEnd,
    /// The body's ending, an empty line, then a tab-led line that would be a
    /// continuation if the blank line were not there.
    BeforeATabLedLine,
}

/// Guards: Text tiers retain exact continuations and refuse blank lines, at the end and before
///   a tab-led line (a continuation never absorbs a blank line)
/// Kind: contract
/// Not a type: The admitted specification population and private `SpecCorpus` construction
///   carry admitted names, examples and rule selection. Native parse findings remain associated
///   with the invocation until completion. `ModelWitness` retains actual continuation counts and the
///   existing matrix consumes those facts.  Nine text routes must preserve independently specified
///   zero or one continuation segments across 630 controls and reject 540 blank-line
///   observations.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn text_tier_bodies_retain_continuations_but_do_not_erase_blank_endings() -> Result<(), String> {
    let primary = talkbank_parser::TreeSitterParser::new().map_err(|error| error.to_string())?;
    let native = talkbank_parser_re2c::Re2cParser::new();
    let mut failures = Vec::new();
    let mut routes = 0;
    let mut controls = 0;
    let mut required = 0;
    for (index, (api, control, _)) in deck::BASE.iter().enumerate() {
        match api {
            Api::Act
            | Api::Cod
            | Api::Com
            | Api::Exp
            | Api::Add
            | Api::Gpx
            | Api::Int
            | Api::Spa
            | Api::Sit => {}
            Api::Header
            | Api::Id
            | Api::Participant
            | Api::Utterance
            | Api::Main
            | Api::Word
            | Api::MorTier
            | Api::MorWord
            | Api::GraTier
            | Api::GraRelation
            | Api::PhoTier
            | Api::PhoWord
            | Api::Sin
            | Api::Wor
            | Api::Dependent => continue,
        }
        routes += 1;
        for invocation in INVOCATIONS {
            for (input, continuations) in [
                ((*control).to_owned(), 0),
                (format!("{control}\n"), 0),
                (format!("{control}\r\n"), 0),
                (format!("{control}\r"), 0),
                (format!("{control}\n\t{control}\n"), 1),
                (format!("{control}\r\n\t{control}\r\n"), 1),
                (format!("{control}\r\t{control}\r"), 1),
            ] {
                for sample in parse_pair((&primary, &native), *api, invocation, &input) {
                    controls += 1;
                    let label = format!("{api:?} {invocation:?} legal ending/continuation");
                    clean(&label, &sample, &mut failures);
                    source_findings(&label, &sample, &mut failures);
                    let expected = ModelWitness::Text { continuations };
                    for (backend, observed) in
                        ["tree-sitter", "re2c"].into_iter().zip(&sample.models)
                    {
                        if *observed != expected {
                            failures.push(format!(
                                "{label}: {backend} expected {expected:?}, got {observed:?}"
                            ));
                        }
                    }
                }
            }
            // A blank line, at the end or before a tab-led line: a
            // continuation is one line ending and its tab, so it never
            // absorbs a blank line (E747).
            for (ending, shape) in ["\n", "\r\n", "\r"].into_iter().flat_map(|ending| {
                [BlankLine::AtTheEnd, BlankLine::BeforeATabLedLine].map(|shape| (ending, shape))
            }) {
                let input = match shape {
                    BlankLine::AtTheEnd => format!("{control}{ending}{ending}"),
                    BlankLine::BeforeATabLedLine => {
                        format!("{control}{ending}{ending}\t{control}{ending}")
                    }
                };
                for sample in parse_pair((&primary, &native), *api, invocation, &input) {
                    let label =
                        format!("{api:?} {invocation:?} extra blank ending {ending:?} {shape:?}");
                    source_findings(&label, &sample, &mut failures);
                    let origin = sample.origin();
                    let [tree_sitter, re2c] = sample.reports;
                    let case = CaseReport {
                        label: SpecLabel::new(
                            "text-tier-endings",
                            ExampleOrdinal::from_zero_based(index),
                        ),
                        tree_sitter,
                        re2c,
                    };
                    match case.detection() {
                        Detection::BothRejected => required += 1,
                        Detection::BothAccepted
                        | Detection::Disagreement { .. }
                        | Detection::ToolFailure { .. } => {
                            failures.push(format!("{label} at {}: {}", origin, case.detail()));
                        }
                    }
                }
            }
        }
    }
    if routes != 9 || controls != 630 || required != 540 {
        failures.push(format!("incomplete ending inventory: {routes} routes, {controls} clean controls, {required} detections"));
    }
    eprintln!(
        "text-tier endings: {routes} routes, {controls} clean semantic/source controls, {required} required detections, {} failures",
        failures.len()
    );
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}
