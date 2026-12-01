//! Same-verdict error detection over original-source retained spec headers.

use super::{
    model::{
        BackendReport, CaseReport, Detection, ExampleOrdinal, ParsingFindings, SpecLabel,
        ValidationFindings,
    },
    spec_corpus::load_spec_corpus,
};
use crate::fixture_utils::LineEnding;
use std::collections::{BTreeMap, BTreeSet};
use talkbank_model::SpanShift;
use talkbank_model::validation::{Validate, ValidationContext};
use talkbank_model::{
    ChatParser, CompletedDiagnostics, ErrorCollector, FragmentSemanticContext, FragmentSource,
    Line, ParseOutcome,
};

/// A retained header's original bytes and document origin, admitted together.
struct HeaderFragment<'source> {
    input: &'source str,
    origin: usize,
}

impl<'source> HeaderFragment<'source> {
    fn admit(source: &'source str, location: talkbank_model::Location) -> Result<Self, String> {
        let span = location
            .span()
            .ok_or("retained header has no source extent")?;
        let input = source
            .get(span.to_range())
            .filter(|text| !text.is_empty())
            .ok_or_else(|| format!("invalid retained header extent {span:?}"))?;
        Ok(Self {
            input,
            origin: span.start(),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Invocation {
    Implicit,
    Explicit,
}

/// The complete input to an observation under the fixed header-validation
/// policy. Repeated source occurrences reuse it without dropping any distinct
/// bytes, origin or public API invocation.
struct HeaderProbe<'source> {
    source: FragmentSource<'source>,
    invocation: Invocation,
}

fn measure(parser: &impl ChatParser, probe: &HeaderProbe<'_>) -> Result<BackendReport, String> {
    let input = probe.source.input();
    let extent = probe.source.whole_span();
    let origin = extent.start();
    let invocation = probe.invocation;
    let errors = ErrorCollector::new();
    let outcome = match invocation {
        Invocation::Implicit => parser.parse_header(input, origin, &errors),
        Invocation::Explicit => parser.parse_header_with_context(
            input,
            origin,
            &FragmentSemanticContext::new(),
            &errors,
        ),
    };
    if matches!(outcome, ParseOutcome::Rejected) && !errors.has_errors() {
        return Err(format!(
            "{invocation:?} header rejection has no error: {input:?}"
        ));
    }
    let validation = ErrorCollector::new();
    if let ParseOutcome::Parsed(header) = outcome {
        let header = header.try_map_spans(&mut |span: talkbank_model::Span| {
            if span.start() >= origin && span.end() <= extent.end() {
                Ok(span)
            } else {
                Err(format!("header payload span {span:?} escapes {extent:?}"))
            }
        })?;
        header.validate(&ValidationContext::default(), &validation);
    }
    Ok(BackendReport::new(
        ParsingFindings::from_sink(errors),
        ValidationFindings::from_sink(validation),
    ))
}

/// Guards: Retained source headers preserve each distinct error obligation
/// Kind: contract
/// Not a type: The admitted specification population and private `SpecCorpus` construction
///   carry admitted names, examples and rule selection. Native parse findings remain associated
///   with the invocation until completion. `HeaderProbe` borrows one admitted `FragmentSource` and
///   carries its representable extent to both backends. Completed byte origin and invocation
///   identities are deduplicated before source allocation.  Actual spec header extents still
///   require native recognition payload containment and the same-verdict error policy under both context
///   overloads.
/// State: [spec-examples-reference]
/// Concurrency: [spec-examples-once]
#[test]
fn retained_spec_headers_preserve_error_detection_through_fragment_apis() -> Result<(), String> {
    let corpus = load_spec_corpus()?;
    let primary = talkbank_parser::TreeSitterParser::new().map_err(|error| error.to_string())?;
    let native = talkbank_parser_re2c::Re2cParser::new();
    let mut failures = Vec::new();
    let mut probes: BTreeMap<(usize, Invocation), BTreeSet<String>> = BTreeMap::new();
    let mut headers = 0;
    let mut required = 0;
    let mut comparisons = 0;
    let mut requested = 0;
    for case in corpus.cases() {
        for ending in LineEnding::ALL {
            let input = case.input.with_line_ending(ending);
            let errors = ErrorCollector::new();
            let document = primary.parse_chat_file_streaming(input.text(), &errors);
            CompletedDiagnostics::admit(errors.into_vec()).map_err(|error| error.to_string())?;
            for (index, line) in document.lines().iter().enumerate() {
                let Line::Header(header) = line else {
                    continue;
                };
                let fragment = HeaderFragment::admit(input.text(), header.location())?;
                headers += 1;
                for origin in [0, fragment.origin] {
                    for invocation in [Invocation::Implicit, Invocation::Explicit] {
                        requested += 1;
                        let observed = probes.entry((origin, invocation)).or_default();
                        if observed.contains(fragment.input) {
                            continue;
                        }
                        let probe = HeaderProbe {
                            source: FragmentSource::new(fragment.input, origin)
                                .map_err(|error| error.to_string())?,
                            invocation,
                        };
                        let label = format!(
                            "{} header {} {ending:?} {invocation:?} origin {origin}",
                            case.label,
                            index + 1
                        );
                        let report = CaseReport {
                            label: SpecLabel::new(&label, ExampleOrdinal::from_zero_based(0)),
                            tree_sitter: measure(&primary, &probe)?,
                            re2c: measure(&native, &probe)?,
                        };
                        observed.insert(fragment.input.to_owned());
                        comparisons += 1;
                        match report.detection() {
                            Detection::BothRejected => required += 1,
                            Detection::BothAccepted => {}
                            Detection::Disagreement { .. } => failures.push(report.detail()),
                            Detection::ToolFailure { finding, .. } => {
                                failures.push(format!("{}: {}", report.detail(), finding.message));
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(
        headers > 0 && required > 0,
        "header error population must not be empty"
    );
    println!(
        "{headers} retained source headers, {comparisons} distinct comparisons, {} identical observations reused, {required} required detections",
        requested - comparisons,
    );
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}
