//! Contextual fragment semantics, complete-input obligations and original-source
//! diagnostics. Recovered models need not agree across parser architectures.
//! Checked-range arithmetic and whole-file validity retain their own receipts.

mod annotation_positions;
mod deck;
mod document_options;
mod text_endings;
mod word_context;

use super::model::{
    BackendReport, CaseReport, Detection, ExampleOrdinal, ParsingFindings, SpecLabel,
    ValidationFindings,
};
use deck::Api;
use talkbank_model::{
    ChatOptionFlag, ChatParser, ErrorCollector, FragmentSemanticContext, FragmentSource,
    KnownChatOptionFlag, ParseOutcome, SemanticEq, SpanShift, WordCategory,
};

#[derive(Clone, Copy, Debug)]
enum Options {
    Empty,
    NoAlign,
    Ca,
    CaNoAlign,
}

impl Options {
    fn context(self) -> FragmentSemanticContext {
        let flags = match self {
            Self::Empty => vec![],
            Self::NoAlign => vec![ChatOptionFlag::Known(KnownChatOptionFlag::NoAlign)],
            Self::Ca => vec![ChatOptionFlag::Known(KnownChatOptionFlag::Ca)],
            Self::CaNoAlign => vec![
                ChatOptionFlag::Known(KnownChatOptionFlag::Ca),
                ChatOptionFlag::Known(KnownChatOptionFlag::NoAlign),
            ],
        };
        FragmentSemanticContext::from_flags(&flags)
    }
}

#[derive(Clone, Copy, Debug)]
enum Invocation {
    Implicit,
    Explicit(Options),
}

impl Invocation {
    const fn ca(self) -> bool {
        matches!(self, Self::Explicit(Options::Ca | Options::CaNoAlign))
    }
}

const INVOCATIONS: [Invocation; 5] = [
    Invocation::Implicit,
    Invocation::Explicit(Options::Empty),
    Invocation::Explicit(Options::NoAlign),
    Invocation::Explicit(Options::Ca),
    Invocation::Explicit(Options::CaNoAlign),
];
const ORIGIN: usize = "@Comment:\tPréface café\n".len();

/// Retain the semantic facts needed after models are consumed by rebasing.
#[derive(Debug, PartialEq, Eq)]
enum ModelWitness {
    Rejected,
    Parsed,
    Word {
        category: Option<WordCategory>,
        shortenings: usize,
    },
    Text {
        continuations: usize,
    },
}

impl ModelWitness {
    const fn is_parsed(&self) -> bool {
        !matches!(self, Self::Rejected)
    }
}

enum CoordinateJudgment {
    Local,
    Rebased {
        models: [bool; 2],
        diagnostics: [bool; 2],
    },
}

struct Sample<'source> {
    source: FragmentSource<'source>,
    models: [ModelWitness; 2],
    same_meaning: bool,
    coordinates: CoordinateJudgment,
    reports: [BackendReport; 2],
}

impl Sample<'_> {
    const fn origin(&self) -> usize {
        self.source.whole_span().start()
    }

    fn parsed(&self) -> [bool; 2] {
        self.models.each_ref().map(ModelWitness::is_parsed)
    }
}

fn word_witness(word: &talkbank_model::Word) -> ModelWitness {
    ModelWitness::Word {
        category: word.category().cloned(),
        shortenings: word
            .content()
            .iter()
            .filter(|content| matches!(content, talkbank_model::WordContent::Shortening(_)))
            .count(),
    }
}

fn text_witness(content: &talkbank_model::BulletContent) -> ModelWitness {
    ModelWitness::Text {
        continuations: content
            .segments
            .iter()
            .filter(|segment| matches!(segment, talkbank_model::BulletContentSegment::Continuation))
            .count(),
    }
}

fn observe(sink: ErrorCollector) -> BackendReport {
    BackendReport::new(
        ParsingFindings::from_sink(sink),
        ValidationFindings::from_sink(ErrorCollector::new()),
    )
}

fn diagnostic_rebasing(base: &BackendReport, placed: &BackendReport) -> bool {
    let move_span = |span: talkbank_model::Span| {
        talkbank_model::Span::new(span.start() + ORIGIN, span.end() + ORIGIN)
    };
    let base = base.diagnostics().collect::<Vec<_>>();
    let placed = placed.diagnostics().collect::<Vec<_>>();
    base.len() == placed.len()
        && base.iter().zip(placed).all(|(base, placed)| {
            base.code == placed.code
                && base.severity() == placed.severity()
                && move_span(base.location.span().expect("located diagnostic"))
                    == placed.location.span().expect("located diagnostic")
                && base.context == placed.context
                && base.labels.len() == placed.labels.len()
                && base
                    .labels
                    .iter()
                    .zip(&placed.labels)
                    .all(|(base, placed)| move_span(base.span) == placed.span)
        })
}

/// Compare coordinates within one backend, not recovered models between them.
fn rebases<T: PartialEq + SpanShift>(
    base: ParseOutcome<T>,
    placed: &ParseOutcome<T>,
    source: FragmentSource<'_>,
) -> bool {
    match (base, placed) {
        (ParseOutcome::Parsed(base), ParseOutcome::Parsed(placed)) => {
            source.rebase(base).is_ok_and(|rebased| rebased == *placed)
        }
        (ParseOutcome::Rejected, ParseOutcome::Rejected) => true,
        (ParseOutcome::Parsed(_), ParseOutcome::Rejected)
        | (ParseOutcome::Rejected, ParseOutcome::Parsed(_)) => false,
    }
}

fn measure<T: SemanticEq + PartialEq + SpanShift>(
    input: &str,
    parse: impl Fn(usize, &ErrorCollector, &ErrorCollector) -> (ParseOutcome<T>, ParseOutcome<T>),
    witness: impl Fn(&T) -> ModelWitness,
) -> [Sample<'_>; 2] {
    let observe_model = |outcome: &ParseOutcome<T>| match outcome {
        ParseOutcome::Parsed(model) => witness(model),
        ParseOutcome::Rejected => ModelWitness::Rejected,
    };
    let left_sink = ErrorCollector::new();
    let right_sink = ErrorCollector::new();
    let (left, right) = parse(0, &left_sink, &right_sink);
    let first = Sample {
        source: FragmentSource::new(input, 0).expect("small local fixture range"),
        models: [observe_model(&left), observe_model(&right)],
        same_meaning: left.semantic_eq(&right),
        coordinates: CoordinateJudgment::Local,
        reports: [observe(left_sink), observe(right_sink)],
    };
    let left_sink = ErrorCollector::new();
    let right_sink = ErrorCollector::new();
    let (placed_left, placed_right) = parse(ORIGIN, &left_sink, &right_sink);
    let source = FragmentSource::new(input, ORIGIN).expect("small fixture range");
    let reports = [observe(left_sink), observe(right_sink)];
    let second = Sample {
        source,
        models: [observe_model(&placed_left), observe_model(&placed_right)],
        same_meaning: placed_left.semantic_eq(&placed_right),
        coordinates: CoordinateJudgment::Rebased {
            models: [
                rebases(left, &placed_left, source),
                rebases(right, &placed_right, source),
            ],
            diagnostics: [
                diagnostic_rebasing(&first.reports[0], &reports[0]),
                diagnostic_rebasing(&first.reports[1], &reports[1]),
            ],
        },
        reports,
    };
    [first, second]
}

fn parse_pair<'source>(
    (left, right): (&impl ChatParser, &impl ChatParser),
    api: Api,
    invocation: Invocation,
    input: &'source str,
) -> [Sample<'source>; 2] {
    macro_rules! invoke {
        ($ordinary:ident, $explicit:ident) => {
            invoke!($ordinary, $explicit, |_| ModelWitness::Parsed)
        };
        ($ordinary:ident, $explicit:ident, $witness:expr) => {
            measure(
                input,
                |origin, left_sink, right_sink| match invocation {
                    Invocation::Implicit => (
                        left.$ordinary(input, origin, left_sink),
                        right.$ordinary(input, origin, right_sink),
                    ),
                    Invocation::Explicit(options) => {
                        let context = options.context();
                        (
                            left.$explicit(input, origin, &context, left_sink),
                            right.$explicit(input, origin, &context, right_sink),
                        )
                    }
                },
                $witness,
            )
        };
    }
    match api {
        Api::Header => invoke!(parse_header, parse_header_with_context),
        Api::Id => invoke!(parse_id_header, parse_id_header_with_context),
        Api::Participant => invoke!(
            parse_participant_entry,
            parse_participant_entry_with_context
        ),
        Api::Utterance => invoke!(parse_utterance, parse_utterance_with_context),
        Api::Main => invoke!(parse_main_tier, parse_main_tier_with_context),
        Api::Word => invoke!(parse_word, parse_word_with_context, word_witness),
        Api::MorTier => invoke!(parse_mor_tier, parse_mor_tier_with_context),
        Api::MorWord => invoke!(parse_mor_word, parse_mor_word_with_context),
        Api::GraTier => invoke!(parse_gra_tier, parse_gra_tier_with_context),
        Api::GraRelation => invoke!(parse_gra_relation, parse_gra_relation_with_context),
        Api::PhoTier => invoke!(parse_pho_tier, parse_pho_tier_with_context),
        Api::PhoWord => invoke!(parse_pho_word, parse_pho_word_with_context),
        Api::Sin => invoke!(parse_sin_tier, parse_sin_tier_with_context),
        Api::Act => invoke!(parse_act_tier, parse_act_tier_with_context, |tier| {
            text_witness(&tier.content)
        }),
        Api::Cod => invoke!(parse_cod_tier, parse_cod_tier_with_context, |tier| {
            text_witness(tier.content())
        }),
        Api::Com => invoke!(parse_com_tier, parse_com_tier_with_context, |tier| {
            text_witness(&tier.content)
        }),
        Api::Exp => invoke!(parse_exp_tier, parse_exp_tier_with_context, |tier| {
            text_witness(&tier.content)
        }),
        Api::Add => invoke!(parse_add_tier, parse_add_tier_with_context, |tier| {
            text_witness(&tier.content)
        }),
        Api::Gpx => invoke!(parse_gpx_tier, parse_gpx_tier_with_context, |tier| {
            text_witness(&tier.content)
        }),
        Api::Int => invoke!(parse_int_tier, parse_int_tier_with_context, |tier| {
            text_witness(&tier.content)
        }),
        Api::Spa => invoke!(parse_spa_tier, parse_spa_tier_with_context, |tier| {
            text_witness(&tier.content)
        }),
        Api::Sit => invoke!(parse_sit_tier, parse_sit_tier_with_context, |tier| {
            text_witness(&tier.content)
        }),
        Api::Wor => invoke!(parse_wor_tier, parse_wor_tier_with_context),
        Api::Dependent => invoke!(parse_dependent_tier, parse_dependent_tier_with_context),
    }
}

fn source_findings(label: &str, sample: &Sample<'_>, failures: &mut Vec<String>) {
    let input = sample.source.input();
    let extent = sample.source.whole_span();
    for (backend, report) in ["tree-sitter", "re2c"].into_iter().zip(&sample.reports) {
        for finding in report.diagnostics() {
            let owns = |span: talkbank_model::Span| {
                span.start() >= extent.start() && span.end() <= extent.end()
            };
            if !owns(finding.location.span().expect("located diagnostic"))
                || finding.labels.iter().any(|label| !owns(label.span))
            {
                failures.push(format!(
                    "{label} at {}: {backend} diagnostic/label outside caller: {finding:?}",
                    sample.origin()
                ));
            }
            if let Some(context) = &finding.context
                && (!input.contains(context.source_text.as_str())
                    || !context.source_text.is_char_boundary(context.span.start())
                    || !context.source_text.is_char_boundary(context.span.end()))
            {
                failures.push(format!(
                    "{label} at {}: {backend} diagnostic context is not caller-owned: {finding:?}",
                    sample.origin()
                ));
            }
        }
    }
    if let CoordinateJudgment::Rebased {
        models,
        diagnostics,
    } = sample.coordinates
    {
        if models != [true, true] {
            failures.push(format!(
                "{label} at {}: model rebasing TS={} re2c={}",
                sample.origin(),
                models[0],
                models[1]
            ));
        }
        if diagnostics != [true, true] {
            failures.push(format!(
                "{label} at {}: diagnostic rebasing TS={} re2c={}",
                sample.origin(),
                diagnostics[0],
                diagnostics[1]
            ));
        }
    }
}

fn clean(label: &str, sample: &Sample<'_>, failures: &mut Vec<String>) {
    if sample.parsed() != [true, true]
        || !sample.same_meaning
        || sample
            .reports
            .iter()
            .any(|report| report.diagnostics().next().is_some())
    {
        failures.push(format!(
            "{label} at {}: clean semantic control TS={} re2c={} same meaning={}; TS {}; re2c {}",
            sample.origin(),
            sample.parsed()[0],
            sample.parsed()[1],
            sample.same_meaning,
            sample.reports[0],
            sample.reports[1]
        ));
    }
}

/// Whether a fragment mutation is invalid CHAT whatever its context, or only
/// measured.
#[derive(Clone, Copy)]
enum MutationValidity {
    /// Never valid CHAT (an embedded NUL, a forbidden control character):
    /// both backends must reject it.
    Invalid,
    /// Recorded as observed; acceptance is not a failure.
    Measured,
}

/// Every row is measured, including mutations with no error antecedent. Do not
/// reinterpret their observed parsing behavior as whole-file validity.
/// Guards: Contextual fragments preserve meaning detection and source ownership
/// Kind: contract
/// Not a type: The admitted specification population and private `SpecCorpus` construction
///   carry admitted names, examples and rule selection. Native parse findings remain associated
///   with the invocation until completion. `ModelWitness` has separate rejected, parsed, word and
///   text payloads. It retains native semantic facts before consuming model rebasing.  Exact empty
///   delimiter NUL vertical-tab trailing-source and CA shorthand bytes exercise all 24 real APIs at
///   two origins and five context invocations.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn contextual_matrix_preserves_meaning_detection_and_source_ownership() -> Result<(), String> {
    let left = talkbank_parser::TreeSitterParser::new().map_err(|error| error.to_string())?;
    let right = talkbank_parser_re2c::Re2cParser::new();
    let mut failures = Vec::new();
    let mut controls = 0;
    let mut required = 0;
    let mut not_required = 0;
    for invocation in INVOCATIONS {
        for (index, (api, control, structural_fault)) in deck::BASE.iter().enumerate() {
            let label = format!("{api:?} {invocation:?}");
            for sample in parse_pair((&left, &right), *api, invocation, control) {
                controls += 1;
                clean(&format!("{label} control"), &sample, &mut failures);
                source_findings(&label, &sample, &mut failures);
            }
            // Inside the line, before any final newline, so the byte is
            // judged as content rather than as trailing source.
            let inside = |byte: &str| match control.strip_suffix('\n') {
                Some(line) => format!("{line}{byte}\n"),
                None => format!("{control}{byte}"),
            };
            let nul = inside("\0ignored");
            let vertical_tab = inside("\u{b}");
            let trailing = format!("{control}\n@Comment:\textra\n");
            // A NUL or vertical tab is never valid CHAT, so both backends
            // must reject those mutations; the other mutations are measured.
            for (kind, input, invalid) in [
                ("empty", "", MutationValidity::Measured),
                ("structural", *structural_fault, MutationValidity::Measured),
                ("embedded NUL", nul.as_str(), MutationValidity::Invalid),
                (
                    "forbidden control",
                    vertical_tab.as_str(),
                    MutationValidity::Invalid,
                ),
                (
                    "trailing source",
                    trailing.as_str(),
                    MutationValidity::Measured,
                ),
            ] {
                for sample in parse_pair((&left, &right), *api, invocation, input) {
                    let label = format!("{label} {kind}");
                    source_findings(&label, &sample, &mut failures);
                    let origin = sample.origin();
                    let [tree_sitter, re2c] = sample.reports;
                    let case = CaseReport {
                        label: SpecLabel::new(
                            "contextual-fragment-deck",
                            ExampleOrdinal::from_zero_based(index),
                        ),
                        tree_sitter,
                        re2c,
                    };
                    match (case.detection(), invalid) {
                        (Detection::BothRejected, _) => required += 1,
                        (Detection::BothAccepted, MutationValidity::Measured) => {
                            not_required += 1;
                        }
                        (Detection::BothAccepted, MutationValidity::Invalid) => {
                            failures.push(format!(
                                "{label} at {origin}: invalid input accepted by both backends"
                            ));
                        }
                        (Detection::Disagreement { .. } | Detection::ToolFailure { .. }, _) => {
                            failures.push(format!("{label} at {}: {}", origin, case.detail()));
                        }
                    }
                }
            }
        }
        for (api, input) in deck::OMISSIONS {
            let label = format!("{api:?} {invocation:?} contextual omission");
            for sample in parse_pair((&left, &right), *api, invocation, input) {
                source_findings(&label, &sample, &mut failures);
                if invocation.ca() {
                    controls += 1;
                    clean(&label, &sample, &mut failures);
                } else {
                    for (backend, report) in
                        ["tree-sitter", "re2c"].into_iter().zip(&sample.reports)
                    {
                        if !report.diagnostics().any(|finding| finding.is_error()) {
                            failures.push(format!(
                                "{label} at {}: {backend} missing required context refusal",
                                sample.origin()
                            ));
                        }
                    }
                }
            }
        }
        for (api, control) in deck::NOTATION {
            let label = format!("{api:?} {invocation:?} independent notation");
            for sample in parse_pair((&left, &right), *api, invocation, control) {
                controls += 1;
                clean(&label, &sample, &mut failures);
                source_findings(&label, &sample, &mut failures);
            }
            // CRLF is a distinct caller source, not a normalization before parsing.
            let crlf = control.replace('\n', "\r\n");
            for sample in parse_pair((&left, &right), *api, invocation, &crlf) {
                controls += 1;
                clean(&format!("{label} CRLF"), &sample, &mut failures);
                source_findings(&label, &sample, &mut failures);
            }
        }
    }
    println!(
        "measured {controls} clean semantic controls; {required} detected obligations; {not_required} mutations without a parse-error antecedent; {} failed observations",
        failures.len()
    );
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}
