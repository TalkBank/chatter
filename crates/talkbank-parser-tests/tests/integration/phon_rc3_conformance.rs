//! Phon conformance through Chatter-authored spec and reference fixtures.

use std::fmt;
use std::path::Path;

mod backend_agreement;
mod recovery;
mod source_evidence;

/// Guards: Cursor selection preserves byte spans of both IPA words across a physical continuation
///   and reports no word within indentation.
/// Kind: boundary
/// Not a type: PhonBody admits nonempty text and the scanner mints borrowed token positions.
///   The original multibyte and continuation bytes determine which ordinal and slice a cursor
///   selects. Admission alone cannot establish those source coordinates.
/// State: immutable authored reference bytes embedded in the executable.
/// Concurrency: none, inputs are immutable and scanner state is call-local.
#[test]
fn reference_phon_word_coordinates_preserve_ipa_continuation() -> Result<(), TestError> {
    use talkbank_model::dependent_tier::PhonBody;

    let source = include_str!("../../../../corpus/reference/tiers/phon-syllabification.cha");
    let (_, tier) = source
        .rsplit_once("%phosyl:\t")
        .ok_or_else(|| TestError::Failure("missing authored %phosyl control".into()))?;
    let (body, _) = tier
        .split_once("\n%phoaln:\t")
        .ok_or_else(|| TestError::Failure("missing companion boundary".into()))?;
    let body = PhonBody::new(body).map_err(|error| TestError::Failure(error.to_string()))?;
    let first = "ˈm:Oʉ:Ns:Ct:C";
    let second = "ˈj:Oɛ:N";
    let second_start = first.len() + "\n\t  ".len();
    let select = |offset| {
        body.word_at(offset)
            .map_err(|error| TestError::Failure(error.to_string()))
    };
    for (ordinal, expected, range) in [
        (0, first, 0..first.len()),
        (1, second, second_start..second_start + second.len()),
    ] {
        let word = select(range.end)?
            .ok_or_else(|| TestError::Failure(format!("no word at byte {}", range.end)))?;
        assert_eq!(word.index(), ordinal);
        assert_eq!(word.as_str(), expected);
        assert_eq!(word.span().to_range(), range);
    }
    assert!(select(first.len() + 2)?.is_none());
    Ok(())
}

use talkbank_model::{
    ChatParser, CompletedDiagnostics, DependentTier, ErrorCode, ErrorCollector, ParseError,
    ParseOutcome, TranscriptName,
};
use talkbank_parser_tests::repo_paths;
use talkbank_parser_tests::test_error::TestError;

use talkbank_model::dependent_tier::{PhonRule as Rule, PhonRuleCitation};

/// Which parser backend produced an observation. The two are peers; neither
/// is the reference for the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Backend {
    TreeSitter,
    Re2c,
}

impl Backend {
    /// Every backend, in the order tables and failure messages list them.
    const ALL: [Self; 2] = [Self::TreeSitter, Self::Re2c];

    /// The name used in assertion messages.
    fn name(self) -> &'static str {
        match self {
            Self::TreeSitter => "tree-sitter",
            Self::Re2c => "re2c",
        }
    }
}

impl fmt::Display for Backend {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

/// One value of the same type for each backend, in named fields so the two
/// can never be swapped by position.
struct PerBackend<T> {
    tree_sitter: T,
    re2c: T,
}

impl<T> PerBackend<T> {
    /// The value belonging to one backend.
    fn get(&self, backend: Backend) -> &T {
        match backend {
            Backend::TreeSitter => &self.tree_sitter,
            Backend::Re2c => &self.re2c,
        }
    }

    /// Each backend with its value, in [`Backend::ALL`] order.
    fn each(&self) -> [(Backend, &T); 2] {
        Backend::ALL.map(|backend| (backend, self.get(backend)))
    }

    /// The values alone, in [`Backend::ALL`] order, for tests that need not
    /// name the backend.
    fn into_array(self) -> [T; 2] {
        [self.tree_sitter, self.re2c]
    }
}

/// Both parser backends, built once per test and used to observe a source.
struct Backends {
    tree_sitter: talkbank_parser::TreeSitterParser,
    re2c: talkbank_parser_re2c::Re2cParser,
}

impl Backends {
    fn new() -> Result<Self, TestError> {
        Ok(Self {
            tree_sitter: talkbank_parser::TreeSitterParser::new()?,
            re2c: talkbank_parser_re2c::Re2cParser::new(),
        })
    }

    /// Observe one source on both backends.
    fn observe(&self, source: &str, name: TranscriptName<'_>) -> PerBackend<ObservedFile> {
        PerBackend {
            tree_sitter: ObservedFile::observe(&self.tree_sitter, source, name),
            re2c: ObservedFile::observe(&self.re2c, source, name),
        }
    }
}

/// Every code a check on the Phon dependent tiers can report: the three
/// sections of the specification plus the shared source checks (presence,
/// group pause, D8 segmentation).
///
/// This is the suite's cascade detector and nothing else. A test that
/// expects one rule's finding filters a file's diagnostics by this list to
/// show that no other Phon check fired alongside it.
///
/// The list is the model's own (`PhonRule::phon_specific_codes`), derived
/// from its one table from rule to codes (`PhonRule::codes`), so a code
/// added to a rule there is in this list too and there is no second table
/// here to keep in step.
pub(crate) static PHON_TIER_FINDINGS: std::sync::LazyLock<Vec<ErrorCode>> =
    std::sync::LazyLock::new(Rule::phon_specific_codes);

/// Immutable access retains the completed model review; mutation requires consumption.
///
/// The parse's model JSON is written once, from the parse itself (with its
/// file-level record), before the review: the review's computed alignments
/// are presentation that import discards, so the JSON is the same model.
struct ReviewedFile {
    review: talkbank_model::validation::ModelReview<talkbank_model::LenientChatFile>,
    wire: String,
}

impl std::ops::Deref for ReviewedFile {
    type Target = talkbank_model::ReadOnlyChatFile;
    fn deref(&self) -> &Self::Target {
        self.review.document()
    }
}

impl ReviewedFile {
    /// The parse's model JSON.
    fn wire(&self) -> &str {
        &self.wire
    }
}

/// A built model plus both completed diagnostic phases. Internal faults can
/// never become a passing invalid-fixture verdict by matching an error code.
struct ObservedFile {
    file: ReviewedFile,
    parsed: CompletedDiagnostics,
}

impl ObservedFile {
    fn observe(parser: &impl ChatParser, source: &str, name: TranscriptName<'_>) -> Self {
        let errors = ErrorCollector::new();
        let outcome = parser.parse_chat_file(source, 0, &errors);
        let parsed = CompletedDiagnostics::admit(errors.into_vec()).expect("parser completed");
        let file = match outcome {
            ParseOutcome::Parsed(file) => file,
            ParseOutcome::Rejected => panic!("fixture lost its recovery model: {parsed:?}"),
        };
        let wire = serde_json::to_string(&file).expect("model JSON");
        let review = file
            .review_with_policy(talkbank_model::RuleSelection::new(), name)
            .expect("validator completed");
        Self {
            file: ReviewedFile { review, wire },
            parsed,
        }
    }

    fn validation_diagnostics(&self) -> &[ParseError] {
        self.file.review.diagnostics()
    }

    fn into_uncomputed(self) -> talkbank_model::LenientChatFile {
        self.file.review.into_uncomputed().0
    }

    /// Every diagnostic of the observation: parse diagnostics first, then
    /// validation. The one place the two phases are chained.
    fn diagnostics(&self) -> impl Iterator<Item = &ParseError> {
        self.parsed
            .diagnostics()
            .iter()
            .chain(self.validation_diagnostics())
    }

    fn codes(&self) -> Vec<ErrorCode> {
        self.diagnostics()
            .map(|diagnostic| diagnostic.code)
            .collect()
    }

    /// A companion line that never became a parsed tier. Each backend owns
    /// its lexical rejection point (re2c's digit-only bullet token rejects a
    /// signed offset before tier lowering) and reports that damage while
    /// parsing. The Phon grammar rule itself is reported by validation, after
    /// source presence and group pause, as E601 naming the rule.
    fn has_foundational_rejection(&self) -> bool {
        self.validation_diagnostics().iter().any(|diagnostic| {
            diagnostic.code == ErrorCode::InvalidDependentTier
                && diagnostic.message.contains(PhonRuleCitation::PREFIX)
        })
    }
}

// Test concurrency talkbank-parser-tests-phon-rc3-conformance-isolation: independent parser/model
// owners; authored specifications are immutable.

// Test state talkbank-parser-tests-phon-rc3-conformance-state: read-only Chatter specifications;
// each backend observation owns one source parse and completed model review.

/// The authored `spec/rules/` example witnessing each numbered rule.
const fn rule_witness(rule: Rule) -> &'static str {
    // An example file under spec/rules/, by its path there.
    macro_rules! rule {
        ($path:literal) => {
            include_str!(concat!("../../../../spec/rules/", $path))
        };
    }
    match rule {
        Rule::SylGrammar => rule!("E735/unit-with-no-phone.cha"),
        Rule::SylCode => rule!("E736/unknown-code.cha"),
        Rule::SylReconstruction => rule!("E737/modsyl-phones-differ-from-mod.cha"),
        Rule::SylCount => rule!("E726/phosyl-missing-a-word.cha"),
        Rule::SylSource => {
            rule!("E771/missing-syllabification-source-precedes-malformed-units.cha")
        }
        Rule::SylGroupPause => {
            rule!("E772/syllabification-group-pause-precedes-malformed-units.cha")
        }
        Rule::AlignmentGrammar => rule!("E601/malformed-phoaln.cha"),
        Rule::AlignmentNullPair => rule!("E739/malformed-pair.cha"),
        Rule::AlignmentModel => rule!("E740/model-phones-differ-from-mod.cha"),
        Rule::AlignmentActual => rule!("E741/actual-phones-differ-from-pho.cha"),
        Rule::AlignmentCount => rule!("E727/alignment-word-missing-after-a-pause.cha"),
        Rule::AlignmentSources => {
            rule!("E771/missing-alignment-sources-precede-an-empty-pair-side.cha")
        }
        Rule::AlignmentGroupPause => {
            rule!("E772/alignment-group-pause-precedes-an-empty-pair-side.cha")
        }
        Rule::AlignmentPausePosition => {
            rule!("E774/a-pause-on-pho-alone-before-the-first-word.cha")
        }
        Rule::IntervalGrammar => rule!("E601/malformed-phoint.cha"),
        Rule::IntervalElements => rule!("E745/phone-missing-from-phoint.cha"),
        Rule::IntervalDuration => rule!("E742/interval-ends-before-it-starts.cha"),
        Rule::IntervalOrder => rule!("E743/interval-starts-before-the-previous-ends.cha"),
        Rule::IntervalBounds => rule!("E744/starts-two-milliseconds-early.cha"),
        Rule::IntervalCount => rule!("E746/one-group-for-two-words.cha"),
        Rule::IntervalSource => rule!("E771/missing-interval-source-precedes-a-missing-bullet.cha"),
        Rule::IntervalGroupPause => {
            rule!("E772/interval-group-pause-precedes-a-missing-bullet.cha")
        }
        Rule::SourceWords => rule!("E773/a-character-outside-the-phon-inventory.cha"),
    }
}

/// Guards: Each numbered Phon rule is reported once at the model boundary
///   through both parser backends on an authored witness, without a Phon cascade.
/// Kind: contract
/// Not a type: The exhaustive rule-to-source match covers every rule variant,
///   and ObservedFile retains completed findings from both phases. Only the
///   authored CHAT and real validators establish which rule actually fires.
/// State: [talkbank-parser-tests-phon-rc3-conformance-state]
/// Concurrency: [talkbank-parser-tests-phon-rc3-conformance-isolation]
#[test]
fn every_phon_rule_has_an_authored_witness() -> Result<(), TestError> {
    let backends = Backends::new()?;
    for &rule in Rule::ALL {
        let citation = rule.citation().to_string();
        for (backend, observed) in backends
            .observe(rule_witness(rule), TranscriptName::Anonymous)
            .each()
        {
            let findings = observed.validation_diagnostics();
            let mut phon = findings.iter().filter(|finding| {
                PHON_TIER_FINDINGS.contains(&finding.code)
                    || finding.message.contains(PhonRuleCitation::PREFIX)
            });
            let finding = phon.next().expect("numbered Phon finding");
            assert!(
                rule.codes().contains(&finding.code)
                    && finding.message.contains(&citation)
                    && phon.next().is_none(),
                "{backend} {citation}: {findings:?}",
            );
        }
    }
    Ok(())
}

/// Guards: Each Phon rule example's Phon-tier findings are exactly the
///   Phon-tier codes its claim lists, on both backends
/// Kind: policy
/// Not a type: The example harness checks that every claimed code is reported
///   at its claimed line, and allows further diagnostics on that line; a later
///   Phon rule firing beside the claimed one would pass it. This contract
///   closes that gap for the Phon section, where rules are ordered and one
///   mistake must yield one finding. Which findings a source produces is a
///   property of the bytes and both grammars, not of any type.
/// State: [talkbank-parser-tests-phon-rc3-conformance-state]
/// Concurrency: [talkbank-parser-tests-phon-rc3-conformance-isolation]
#[test]
fn phon_examples_report_exactly_their_claimed_phon_findings() -> Result<(), TestError> {
    use talkbank_parser_tests::example_claims::ExampleDirectory;
    let backends = Backends::new()?;
    // Every Phon rule's code, from the rules themselves: a new Phon rule
    // is covered as soon as it exists, and one without examples fails here.
    for code in PHON_TIER_FINDINGS.iter() {
        let directory =
            ExampleDirectory::rule(*code).map_err(|error| TestError::Failure(error.to_string()))?;
        for entry in directory.sources() {
            let (row, source) = entry.map_err(|error| TestError::Failure(error.to_string()))?;
            let path = row.path();
            let mut claimed: Vec<&str> = row
                .claim()
                .decided()
                .map(|decided| decided.code)
                .filter(|code| PHON_TIER_FINDINGS.contains(code))
                .map(|code| code.as_str())
                .collect();
            claimed.sort_unstable();
            for (backend, observed) in backends
                .observe(&source, TranscriptName::for_path(path))
                .each()
            {
                let mut found: Vec<&str> = observed
                    .validation_diagnostics()
                    .iter()
                    .map(|diagnostic| diagnostic.code)
                    .filter(|code| PHON_TIER_FINDINGS.contains(code))
                    .map(|code| code.as_str())
                    .collect();
                found.sort_unstable();
                assert_eq!(found, claimed, "{backend} {}", path.display());
            }
        }
    }
    Ok(())
}

/// Guards: E601's Phon-tier grammar failures are rejected foundationally and cause no Phon
///   finding cascade on either backend
/// Kind: policy
/// Not a type: The example harness holds each E601 example to its claimed code and place, but
///   tolerates further findings on a claimed line; whether a grammar failure suppresses the
///   section-level Phon rules is a separate priority policy over the real backends.
/// State: the committed E601 Phon-tier examples, each read once and observed by both backends
///   into locally owned reviews; no file is written.
/// Concurrency: none
#[test]
fn phon_grammar_failures_do_not_cascade_into_section_findings() -> Result<(), TestError> {
    let backends = Backends::new()?;
    let page = talkbank_parser_tests::example_claims::ExampleDirectory::rule(
        talkbank_model::ErrorCode::InvalidDependentTier,
    )
    .map_err(|error| TestError::Failure(error.to_string()))?;
    let mut observed_examples = 0;
    for row in page.examples() {
        let source = row
            .read()
            .map_err(|error| TestError::Failure(error.to_string()))?;
        // E601's Phon-tier examples; its %mor examples are another family.
        let phon = ["%modsyl:", "%phosyl:", "%phoaln:", "%phoint:"]
            .iter()
            .any(|label| source.contains(label));
        if !phon || !row.claim().invalidates() {
            continue;
        }
        observed_examples += 1;
        for (backend, observed) in backends.observe(&source, TranscriptName::Anonymous).each() {
            let name = row.file().display();
            assert!(observed.has_foundational_rejection(), "{backend} {name}");
            let cascade: Vec<_> = observed
                .validation_diagnostics()
                .iter()
                .map(|diagnostic| diagnostic.code)
                .filter(|code| PHON_TIER_FINDINGS.contains(code))
                .collect();
            assert!(
                cascade.is_empty(),
                "{backend} {name}: grammar failure cascaded into {cascade:?}"
            );
        }
    }
    assert!(observed_examples > 0, "E601 has Phon-tier grammar examples");
    Ok(())
}
