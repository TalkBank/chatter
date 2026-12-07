//! Native comparison retains independently admitted observations.
use talkbank_model::validation::ValidChatFile;
use talkbank_model::{
    DocumentParser, ErrorCollector, ErrorFreeChatFile, ErrorFreeUtterance, LenientChatFile,
    MainTier, ParseOutcome, ParseWarnings, RuleSelection, SemanticDiff, SemanticEq, SourceChatFile,
    SourceParseAttempt, TranscriptName, Utterance,
};

/// Only the native observation edge can issue a clean model.
struct CleanModel<T>(T);

impl<T> CleanModel<T> {
    fn observe(parse: impl FnOnce(&ErrorCollector) -> ParseOutcome<T>) -> Result<Self, String> {
        let errors = ErrorCollector::new();
        let outcome = parse(&errors);
        ParseWarnings::admit(errors.into_vec())
            .map_err(|refusal| format!("parse findings: {:?}", refusal.diagnostics()))?;
        match outcome {
            ParseOutcome::Parsed(model) => Ok(Self(model)),
            ParseOutcome::Rejected => Err("rejected without a model".to_owned()),
        }
    }
}

impl<T: SemanticEq + SemanticDiff> CleanModel<T> {
    fn against(&self, expected: &T) -> Result<(), String> {
        if expected.semantic_eq(&self.0) {
            Ok(())
        } else {
            Err(format!(
                "semantic mismatch: {}",
                expected.semantic_diff(&self.0).render()
            ))
        }
    }
}

/// Each parser runs once. Later judgments retain its original admission result.
pub(super) struct PairObservation<T> {
    left: Result<CleanModel<T>, String>,
    right: Result<CleanModel<T>, String>,
}

impl<T: SemanticEq + SemanticDiff> PairObservation<T> {
    pub(super) fn observe(
        left: impl FnOnce(&ErrorCollector) -> ParseOutcome<T>,
        right: impl FnOnce(&ErrorCollector) -> ParseOutcome<T>,
    ) -> Self {
        Self {
            left: CleanModel::observe(left),
            right: CleanModel::observe(right),
        }
    }

    pub(super) fn agreement(&self) -> Result<(), String> {
        match (&self.left, &self.right) {
            (Ok(left), Ok(right)) => right.against(&left.0),
            (Err(left), Err(right)) => Err(format!("tree-sitter {left}; re2c {right}")),
            (Err(left), Ok(_)) => Err(format!("tree-sitter {left}")),
            (Ok(_), Err(right)) => Err(format!("re2c {right}")),
        }
    }
}

impl PairObservation<MainTier> {
    pub(super) fn original_meaning(self, expected: ErrorFreeUtterance<'_>) -> Result<(), String> {
        self.right?.against(&expected.main)
    }
}

impl PairObservation<LenientChatFile> {
    /// Borrow the admitted primary model for source-derived fragment selection.
    pub(super) fn primary_model(&self) -> Result<&LenientChatFile, String> {
        self.left
            .as_ref()
            .map(|model| &model.0)
            .map_err(|failure| format!("tree-sitter {failure}"))
    }
}

/// The expected main tier can only come from an admitted full-file utterance.
pub(super) fn compare_main(
    expected: ErrorFreeUtterance<'_>,
    parse: impl FnOnce(&ErrorCollector) -> ParseOutcome<MainTier>,
) -> Result<(), String> {
    CleanModel::observe(parse)?.against(&expected.main)
}

/// Keep the full-file admission capability while comparing its borrowed utterance.
pub(super) fn compare_utterance(
    expected: ErrorFreeUtterance<'_>,
    parse: impl FnOnce(&ErrorCollector) -> ParseOutcome<Utterance>,
) -> Result<(), String> {
    CleanModel::observe(parse)?.against(expected.utterance())
}

/// A failure of exact model identity, classified by whether meaning differs.
fn model_identity(
    left: &talkbank_model::ChatFile,
    right: &talkbank_model::ChatFile,
) -> Result<(), String> {
    if left == right {
        return Ok(());
    }
    if !left.semantic_eq(right) {
        return Err(format!(
            "semantic mismatch: {}",
            left.semantic_diff(right).render()
        ));
    }
    Err(format!(
        "models agree semantically but differ in positions or spellings: {}",
        first_difference(left, right)
    ))
}

/// The first line where the two models' debug renderings differ, with the
/// lines before it for context.
fn first_difference(left: &impl std::fmt::Debug, right: &impl std::fmt::Debug) -> String {
    let (left, right) = (format!("{left:#?}"), format!("{right:#?}"));
    let (left, right): (Vec<&str>, Vec<&str>) = (left.lines().collect(), right.lines().collect());
    match left.iter().zip(&right).position(|(a, b)| a != b) {
        Some(index) => format!(
            "after `{}`: tree-sitter `{}`, re2c `{}`",
            left[index.saturating_sub(3)..index]
                .iter()
                .map(|line| line.trim())
                .collect::<Vec<_>>()
                .join(" "),
            left[index].trim(),
            right[index].trim()
        ),
        None => format!(
            "one rendering is a prefix of the other ({} and {} lines)",
            left.len(),
            right.len()
        ),
    }
}

/// Compare the parsed and completely validated models, including alignment.
pub(super) fn compare_identical(
    tree_sitter: &impl DocumentParser,
    re2c: &impl DocumentParser,
    source: &str,
    rules: RuleSelection,
    name: TranscriptName<'_>,
) -> Result<(), String> {
    observe_identical(tree_sitter, re2c, source, rules, name).map(|_| ())
}

/// Model and wire evidence retained from a successful comparison.
pub(super) struct AgreedTranscript {
    pub(super) model: ValidChatFile,
    pub(super) json: Vec<u8>,
}

type SourceParse = ErrorFreeChatFile<SourceChatFile>;

/// Admit both parses and establish exact parsed-model identity before validation.
pub(super) fn admit_source_pair(
    tree_sitter: &impl DocumentParser,
    re2c: &impl DocumentParser,
    source: &str,
) -> Result<(SourceParse, SourceParse), String> {
    let left = SourceParseAttempt::parse(tree_sitter, source).admit();
    let right = SourceParseAttempt::parse(re2c, source).admit();
    let (left, right) = match (left, right) {
        (Ok(left), Ok(right)) => (left, right),
        (Err(left), Err(right)) => return Err(format!("tree-sitter {left:?}; re2c {right:?}")),
        (Err(left), Ok(_)) => return Err(format!("tree-sitter {left:?}")),
        (Ok(_), Err(right)) => return Err(format!("re2c {right:?}")),
    };
    model_identity(left.document(), right.document())?;
    Ok((left, right))
}

pub(super) fn observe_identical(
    tree_sitter: &impl DocumentParser,
    re2c: &impl DocumentParser,
    source: &str,
    rules: RuleSelection,
    name: TranscriptName<'_>,
) -> Result<AgreedTranscript, String> {
    let (left, right) = admit_source_pair(tree_sitter, re2c, source)?;
    let left: ValidChatFile = left
        .align()
        .validate(rules, &talkbank_model::NullErrorSink, name)
        .map_err(|failure| format!("tree-sitter validation: {:?}", failure.diagnostics()))?;
    let right: ValidChatFile = right
        .align()
        .validate(rules, &talkbank_model::NullErrorSink, name)
        .map_err(|failure| format!("re2c validation: {:?}", failure.diagnostics()))?;
    model_identity(left.document(), right.document())
        .map_err(|error| format!("validated models: {error}"))?;
    let json = serde_json::to_vec(&left).map_err(|error| error.to_string())?;
    let right = serde_json::to_vec(&right).map_err(|error| error.to_string())?;
    if json == right {
        return Ok(AgreedTranscript { model: left, json });
    }
    let first_difference = json
        .iter()
        .zip(&right)
        .position(|(a, b)| a != b)
        .unwrap_or_else(|| json.len().min(right.len()));
    Err(format!(
        "validated JSON differs at byte {first_difference}: tree-sitter {:?}, re2c {:?}",
        json.get(first_difference),
        right.get(first_difference)
    ))
}

pub(super) fn compare_parses<T: SemanticEq + SemanticDiff>(
    left: impl FnOnce(&ErrorCollector) -> ParseOutcome<T>,
    right: impl FnOnce(&ErrorCollector) -> ParseOutcome<T>,
) -> Result<(), String> {
    PairObservation::observe(left, right).agreement()
}

/// Retain the whole failure inventory and refuse an empty observation set.
#[derive(Default)]
pub(super) struct ComparisonBatch {
    observed: usize,
    failures: Vec<String>,
}

impl ComparisonBatch {
    pub(super) fn record(&mut self, label: String, comparison: Result<(), String>) {
        self.observed += 1;
        if let Err(failure) = comparison {
            self.failures.push(format!("{label}: {failure}"));
        }
    }

    pub(super) fn finish(self) -> Result<(), String> {
        eprintln!(
            "{} comparisons; {} failures",
            self.observed,
            self.failures.len()
        );
        if self.observed == 0 {
            Err("no comparisons were observed".to_owned())
        } else if self.failures.is_empty() {
            Ok(())
        } else {
            Err(self.failures.join("\n"))
        }
    }
}

/// Guards: Comparison policy refuses mismatches rejected models and intrinsic faults
/// Kind: policy
/// Not a type: `ParseWarnings` admits each producer batch before `CleanModel` construction.
///   `PairObservation` retains each completed outcome for agreement and consuming original-meaning
///   checks. Expected source models arrive through `ErrorFreeUtterance` capabilities; the policy
///   matrix uses a closed Meaning effect double. The pure side matrix supplies distinct semantic
///   meanings, ordinary errors, internal findings, warnings and empty or failed
///   comparison populations at the actual admission edge.
/// State: Closed in-memory Meaning double and local diagnostic collectors. Native parser resources
///   belong to the source-backed comparison contracts.
/// Concurrency: Each observation owns its diagnostics and result; no global state or external
///   resource is used.
#[test]
fn planted_mismatches_rejections_and_errors_cannot_pass() {
    use talkbank_model::model::{SemanticDiffContext, SemanticDiffReport, SemanticPath};
    use talkbank_model::{ErrorCode, ErrorSink, ParseError};

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Meaning {
        Plain,
        Compound,
    }
    impl Meaning {
        fn label(self) -> &'static str {
            match self {
                Self::Plain => "plain",
                Self::Compound => "compound",
            }
        }
    }
    impl SemanticEq for Meaning {
        fn semantic_eq(&self, other: &Self) -> bool {
            self == other
        }
    }
    impl SemanticDiff for Meaning {
        fn semantic_diff_into(
            &self,
            other: &Self,
            path: &mut SemanticPath,
            report: &mut SemanticDiffReport,
            context: &mut SemanticDiffContext,
        ) {
            self.label()
                .semantic_diff_into(other.label(), path, report, context);
        }
    }
    let accepted = || ParseOutcome::Parsed(Meaning::Plain);
    assert!(compare_parses(|_| accepted(), |_| accepted()).is_ok());
    enum Side {
        Primary,
        Native,
    }
    for side in [Side::Primary, Side::Native] {
        let changed = || ParseOutcome::Parsed(Meaning::Compound);
        let mismatch = match side {
            Side::Primary => compare_parses(|_| changed(), |_| accepted()),
            Side::Native => compare_parses(|_| accepted(), |_| changed()),
        };
        assert!(mismatch.is_err());
        let rejected = match side {
            Side::Primary => compare_parses(|_| ParseOutcome::Rejected, |_| accepted()),
            Side::Native => compare_parses(|_| accepted(), |_| ParseOutcome::Rejected),
        };
        assert!(rejected.is_err());
        for code in [ErrorCode::UnparsableContent, ErrorCode::InternalError] {
            let diagnosed = |errors: &ErrorCollector| {
                errors.report(ParseError::at_location(
                    code,
                    talkbank_model::Location::Unlocated,
                    "planted finding",
                ));
                accepted()
            };
            let result = match side {
                Side::Primary => compare_parses(diagnosed, |_| accepted()),
                Side::Native => compare_parses(|_| accepted(), diagnosed),
            };
            assert!(result.is_err(), "{code:?}");
        }
    }
    assert!(
        compare_parses::<Meaning>(|_| ParseOutcome::Rejected, |_| ParseOutcome::Rejected,).is_err()
    );
    // Warning identity is deliberately not the backend contract.
    assert!(
        compare_parses(
            |errors| {
                errors.report(ParseError::at_location(
                    ErrorCode::MediaFilenameNonCanonicalUnicode,
                    talkbank_model::Location::Unlocated,
                    "planted warning",
                ));
                accepted()
            },
            |_| accepted()
        )
        .is_ok()
    );
    assert!(ComparisonBatch::default().finish().is_err());
    let mut batch = ComparisonBatch::default();
    batch.record("valid control".to_owned(), Ok(()));
    batch.record(
        "planted mismatch".to_owned(),
        Err("different models".to_owned()),
    );
    assert!(batch.finish().is_err());
}
