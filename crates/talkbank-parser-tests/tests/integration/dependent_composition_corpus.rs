//! Finite native/document/fragment recovery policies composed with intact tiers.
//! The spec owns every specimen; private edit capabilities bind its admitted
//! control, tier identity and checked body range. These are observable policies,
//! not tests of construction invariants or fabricated source/CST pairs.
#![allow(clippy::expect_used, clippy::panic)]

use talkbank_model::model::{DependentTier, DependentTierEntry, ParseHealthTier};
use talkbank_model::{
    ChatParser, ErrorCode, ErrorCollector, ParseOutcome, SemanticEq, Span, TranscriptName,
    Utterance,
};
use talkbank_parser::TreeSitterParser;
use talkbank_parser::generated_views::{
    AsRawNode, ComDependentTierNode, EngDependentTierNode, GraDependentTierNode, MainTierNode,
    MorDependentTierNode, XDependentTierNode,
};

const CONTROL: &str = include_str!("../../../../corpus/reference/tiers/dependent-composition.cha");
const MIDDLE: usize = 1;
const TURN_COUNT: usize = 3;
const TIERS_PER_TURN: usize = 5;

/// The media-bullet delimiter (U+0015) that an unreadable body's one E316
/// points at.
const NAK: &str = "\u{15}";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tier {
    Mor,
    Gra,
    Com,
    Eng,
    Xnote,
}

impl Tier {
    /// Whether `entry` is this tier: parsed, retained as recovery, or (for a
    /// free-text tier) the marker an unreadable body leaves in its place.
    fn matches(self, entry: &DependentTierEntry) -> bool {
        let unreadable = |label: &str| matches!(&entry.tier, DependentTier::UnreadableText(marker) if marker.label() == label);
        match self {
            Self::Mor => matches!(
                entry.tier,
                DependentTier::Mor(_) | DependentTier::UnparsedMor(_)
            ),
            Self::Gra => matches!(
                entry.tier,
                DependentTier::Gra(_) | DependentTier::UnparsedGra(_)
            ),
            Self::Com => matches!(entry.tier, DependentTier::Com(_)) || unreadable("com"),
            Self::Eng => matches!(entry.tier, DependentTier::Eng(_)) || unreadable("eng"),
            Self::Xnote => {
                matches!(&entry.tier, DependentTier::UserDefined(t) if t.label.as_str() == "xnote")
                    || unreadable("xnote")
            }
        }
    }
}

/// The child module alone issues edits; parents cannot construct a body range
/// or candidate independently of the successfully admitted source and model.
#[path = "dependent_composition_admission.rs"]
mod admitted;

#[derive(Clone, Copy, Debug)]
enum TextTier {
    Com,
    Eng,
    Xnote,
}

impl TextTier {
    fn tier(self) -> Tier {
        match self {
            Self::Com => Tier::Com,
            Self::Eng => Tier::Eng,
            Self::Xnote => Tier::Xnote,
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum GraFault {
    IndexDeletion,
    Structural,
    ZeroIndex,
    OversizedIndex,
}

impl GraFault {
    fn carrier(self) -> Carrier {
        match self {
            Self::IndexDeletion | Self::Structural => Carrier::Recovery,
            Self::ZeroIndex | Self::OversizedIndex => Carrier::Healthy,
        }
    }
    fn native_code(self) -> ErrorCode {
        match self {
            Self::IndexDeletion | Self::OversizedIndex => ErrorCode::MalformedGrammarRelation,
            Self::Structural => ErrorCode::UnparsableContent,
            Self::ZeroIndex => ErrorCode::InvalidGrammarIndex,
        }
    }
    fn document_code(self) -> ErrorCode {
        match self {
            Self::IndexDeletion | Self::Structural => ErrorCode::UnparsableContent,
            Self::ZeroIndex | Self::OversizedIndex => self.native_code(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Policy {
    Mor,
    Gra(GraFault),
    TextRecovery(TextTier),
    EmptyText(TextTier),
}

impl Policy {
    fn tier(self) -> Tier {
        match self {
            Self::Mor => Tier::Mor,
            Self::Gra(_) => Tier::Gra,
            Self::TextRecovery(tier) | Self::EmptyText(tier) => tier.tier(),
        }
    }
}

struct Case {
    replacement: &'static str,
    fixture: &'static str,
    policy: Policy,
}

/// One `spec/rules/E330/` example file, by name.
macro_rules! specimen {
    ($name:literal) => {
        include_str!(concat!("../../../../spec/rules/E330/", $name))
    };
}

fn entry(utterance: &Utterance, tier: Tier) -> Option<&DependentTierEntry> {
    utterance
        .dependent_tiers
        .iter()
        .find(|entry| tier.matches(entry))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Carrier {
    Healthy,
    Recovery,
}

struct NativeObservation {
    carrier: Carrier,
    healthy_tiers: Vec<Span>,
}

struct ParsedCandidate<'a, 'control> {
    candidate: &'a admitted::Candidate<'control>,
    file: talkbank_model::LenientChatFile,
    source: talkbank_parser::generated_views::ParsedSource<'a>,
    diagnostics: talkbank_model::CompletedDiagnostics,
}

struct ReviewedCandidate<'a, 'control> {
    candidate: &'a admitted::Candidate<'control>,
    review: talkbank_model::validation::ModelReview<talkbank_model::LenientChatFile>,
    diagnostics: talkbank_model::CompletedDiagnostics,
    native: NativeObservation,
}

impl<'a, 'control> ParsedCandidate<'a, 'control> {
    fn observe(parser: &TreeSitterParser, candidate: &'a admitted::Candidate<'control>) -> Self {
        let errors = ErrorCollector::new();
        let (file, source) = parser.parse_chat_file_with_source(candidate.source(), &errors);
        let diagnostics = talkbank_model::CompletedDiagnostics::admit(errors.into_vec())
            .expect("candidate parse completed");
        Self {
            candidate,
            file,
            source: source.expect("candidate producing source"),
            diagnostics,
        }
    }
    fn review(self, case: &Case, failures: &mut Vec<String>) -> ReviewedCandidate<'a, 'control> {
        let native = native_contract(&self, case, failures);
        let review = self
            .file
            .review_with_policy(
                talkbank_model::RuleSelection::new(),
                TranscriptName::Anonymous,
            )
            .expect("candidate model review completed");
        ReviewedCandidate {
            candidate: self.candidate,
            review,
            diagnostics: self.diagnostics,
            native,
        }
    }
}

/// Inspect the actual source-bound native carrier before making retention claims.
/// No tier/source pair, reconstructed CST or independently chosen range enters.
fn native_contract(
    observed: &ParsedCandidate<'_, '_>,
    case: &Case,
    failures: &mut Vec<String>,
) -> NativeObservation {
    let candidate = observed.candidate;
    let root = observed.source.root().expect("native root");
    let span = candidate.span();
    let mut selected = None;
    let mut healthy_mains = Vec::new();
    let mut healthy_tiers = Vec::new();
    for node in root.descendants() {
        let node = node.expect("bound descendant");
        let raw = node.raw_node();
        let range = Span::new(raw.start_byte(), raw.end_byte());
        if selected.is_none() && range == span {
            selected = Some(node);
        }
        if !raw.has_error() {
            if node.typed::<MainTierNode>().is_some() {
                healthy_mains.push(range);
            }
            if node.typed::<MorDependentTierNode>().is_some()
                || node.typed::<GraDependentTierNode>().is_some()
                || node.typed::<ComDependentTierNode>().is_some()
                || node.typed::<EngDependentTierNode>().is_some()
                || node.typed::<XDependentTierNode>().is_some()
            {
                healthy_tiers.push(range);
            }
        }
    }
    let selected = selected.expect("selected native tier has its own range");
    let raw = selected.raw_node();
    let carrier = if raw.has_error() {
        Carrier::Recovery
    } else {
        Carrier::Healthy
    };
    match case.policy {
        Policy::Mor => {
            selected
                .typed::<MorDependentTierNode>()
                .expect("native MOR identity");
            // A recovery carrier never enters the typed MOR parser (its
            // admission is crate-private and refuses one by type); the
            // document path reports the tier and keeps its source, which the
            // whole-file checks below observe.
            if carrier != Carrier::Recovery {
                failures.push("MOR mutation must be a native recovery".into());
            }
        }
        Policy::Gra(fault) => {
            selected
                .typed::<GraDependentTierNode>()
                .expect("native GRA identity");
            // The tier's refusal and its code are observed on the whole-file
            // parse below (`fault.document_code()`).
            assert_eq!(carrier, fault.carrier());
        }
        Policy::TextRecovery(TextTier::Com) | Policy::EmptyText(TextTier::Com) => {
            selected
                .typed::<ComDependentTierNode>()
                .expect("native comment identity");
        }
        Policy::TextRecovery(TextTier::Eng) | Policy::EmptyText(TextTier::Eng) => {
            selected
                .typed::<EngDependentTierNode>()
                .expect("native translation identity");
        }
        Policy::TextRecovery(TextTier::Xnote) | Policy::EmptyText(TextTier::Xnote) => {
            selected
                .typed::<XDependentTierNode>()
                .expect("native x identity");
        }
    }
    if matches!(case.policy, Policy::TextRecovery(_)) && carrier != Carrier::Recovery {
        failures.push("bare bullet must retain native body recovery".into());
    }
    if matches!(case.policy, Policy::EmptyText(_)) && carrier != Carrier::Healthy {
        failures.push("optional empty content is not native recovery".into());
    }
    for expected in candidate.control().file().utterances() {
        let expected_span = candidate.translated(expected.main.location);
        if !healthy_mains.contains(&expected_span) {
            failures.push(format!(
                "unchanged main carrier is not healthy: {expected_span:?}"
            ));
        }
    }
    NativeObservation {
        carrier,
        healthy_tiers,
    }
}

fn observe(control: &admitted::Control, case: Case, failures: &mut Vec<String>) {
    let input = control
        .edit(case.policy.tier())
        .replace(case.replacement, case.fixture);
    let parser = TreeSitterParser::new().expect("parser");
    let observation = ParsedCandidate::observe(&parser, &input).review(&case, failures);
    let candidate = observation.candidate;
    let native = &observation.native;
    let carrier = native.carrier;
    let file = observation.review.document();
    let diagnostics = observation.diagnostics.diagnostics();
    let findings = observation.review.diagnostics();
    let expected_code = match case.policy {
        Policy::Mor => Some(ErrorCode::InvalidMorphologyFormat),
        Policy::Gra(fault) => Some(fault.document_code()),
        Policy::TextRecovery(_) => Some(ErrorCode::UnparsableContent),
        Policy::EmptyText(_) => None,
    };
    if matches!(case.policy, Policy::TextRecovery(_)) {
        let unreadable: Vec<_> = diagnostics
            .iter()
            .filter(|error| error.code == ErrorCode::UnparsableContent)
            .collect();
        match unreadable.as_slice() {
            [error] => {
                let span = error.location.span().expect("located diagnostic");
                if candidate.source().get(span.start()..span.end()) != Some(NAK) {
                    failures.push(format!(
                        "E316 does not point at the unreadable NAK: {error:?}"
                    ));
                }
            }
            _ => failures.push(format!("expected exactly one E316: {diagnostics:?}")),
        }
        if diagnostics
            .iter()
            .any(|error| error.code == ErrorCode::TreeParsingError)
        {
            failures.push(format!(
                "unreadable text also reported E330: {diagnostics:?}"
            ));
        }
    }
    if let Some(code) = expected_code {
        if !diagnostics.iter().any(|error| {
            error.code == code
                && error.location.span().expect("located diagnostic").start()
                    >= candidate.span().start()
                && error.location.span().expect("located diagnostic").end()
                    <= candidate.span().end()
        }) {
            failures.push(format!(
                "missing fault-local parse {code:?}: {diagnostics:?}"
            ));
        }
    } else if !diagnostics.is_empty() {
        failures.push(format!("unexpected parse diagnostic: {diagnostics:?}"));
    }
    for error in diagnostics.iter().chain(findings) {
        let span = error.location.span().expect("located diagnostic");
        if candidate.source().get(span.start()..span.end()).is_none() {
            failures.push(format!("diagnostic escapes caller UTF-8 source: {error:?}"));
        }
        for label in &error.labels {
            let span = label.span;
            if candidate.source().get(span.start()..span.end()).is_none() {
                failures.push(format!("label escapes caller UTF-8 source: {label:?}"));
            }
        }
    }
    if file.utterances().count() != TURN_COUNT {
        failures.push("changed utterance count".into());
    }
    for (index, expected) in control.file().utterances().enumerate() {
        let main_span = candidate.translated(expected.main.location);
        let Some(actual) = file.utterances().find(|utterance| {
            utterance.main.location == talkbank_model::Location::Located(main_span)
        }) else {
            failures.push(format!(
                "lost healthy source-owned main tier {index}: {main_span:?}"
            ));
            continue;
        };
        if !actual.main.semantic_eq(&expected.main) {
            failures.push(format!("changed main tier {index}"));
        }
        if actual.dependent_tiers.windows(2).any(|pair| {
            pair[0].location().span().expect("located").end()
                > pair[1].location().span().expect("located").start()
        }) {
            failures.push(format!(
                "dependent attachment lost native source order in utterance {index}"
            ));
        }
        if index != MIDDLE && (!actual.semantic_eq(expected) || !actual.parse_health().is_clean()) {
            failures.push(format!(
                "changed healthy neighboring utterance {index}: {:?}",
                actual.parse_health()
            ));
        }
        for expected_entry in &expected.dependent_tiers {
            if index == MIDDLE && case.policy.tier().matches(expected_entry) {
                continue;
            }
            let span = candidate.translated(expected_entry.location());
            if !native.healthy_tiers.contains(&span) {
                failures.push(format!("independent native tier is not healthy: {span:?}"));
            }
            let Some(retained) = actual
                .dependent_tiers
                .iter()
                .find(|tier| tier.location() == talkbank_model::Location::Located(span))
            else {
                failures.push(format!(
                    "lost independent tier {}: {span:?}",
                    expected_entry.kind()
                ));
                continue;
            };
            if !retained.semantic_eq(expected_entry) {
                failures.push(format!(
                    "changed independent tier {}: {span:?}",
                    expected_entry.kind()
                ));
            }
        }
    }
    let middle = file
        .utterances()
        .nth(MIDDLE)
        .expect("retained middle utterance");
    let health = middle.parse_health();
    if !health.is_tier_clean(ParseHealthTier::Main) {
        failures.push("dependent fault tainted intact main tier".into());
    }
    let damaged = match case.policy {
        Policy::Mor => Some(ParseHealthTier::Mor),
        Policy::Gra(_) => Some(ParseHealthTier::Gra),
        Policy::EmptyText(_) | Policy::TextRecovery(_) => None,
    };
    for tier in [
        ParseHealthTier::Mor,
        ParseHealthTier::Gra,
        ParseHealthTier::Pho,
        ParseHealthTier::Mod,
        ParseHealthTier::Wor,
        ParseHealthTier::Sin,
    ] {
        // Damage stays with the tier it is in. A text or custom tier has no
        // alignment domain, so its recovery taints none of these: until
        // 0.35.0 this backend tainted all of them for `Policy::TextRecovery`.
        let should_taint = damaged == Some(tier);
        if health.is_tier_tainted(tier) != should_taint
            || health.is_tier_clean(tier) == should_taint
        {
            failures.push(format!("incorrect tier-specific health {tier:?}: {health:?}, policy={:?}, carrier={carrier:?}", case.policy));
        }
    }
    match case.policy {
        Policy::Mor => {
            if middle.mor_tier().is_some()
                || !entry(middle, Tier::Mor)
                    .is_some_and(|entry| matches!(entry.tier, DependentTier::UnparsedMor(_)))
            {
                failures.push("document MOR recovery must preserve an unparsed tier slot".into());
            }
            assert!(
                middle.gra_tier().is_some(),
                "MOR recovery retains healthy GRA"
            );
        }
        Policy::Gra(_) => {
            assert!(
                middle.gra_tier().is_none(),
                "recovery cannot expose a graph"
            );
            let retained = entry(middle, Tier::Gra).expect("retained raw GRA slot");
            let DependentTier::UnparsedGra(raw) = &retained.tier else {
                panic!("expected explicit GRA recovery");
            };
            assert_eq!(raw.source(), candidate.tier_input());
        }
        Policy::TextRecovery(_) => {
            let retained = entry(middle, case.policy.tier());
            // The unreadable line leaves a marker at the tier: its
            // label and where the line is, no body text.
            match retained.map(|entry| &entry.tier) {
                Some(DependentTier::UnreadableText(marker))
                    if marker.location() == talkbank_model::Location::Located(candidate.span()) => {
                }
                other => failures.push(format!(
                    "unreadable text body must leave a marker at the tier: {other:?}"
                )),
            }
            if findings
                .iter()
                .any(|error| error.code == ErrorCode::UnparsableContent)
            {
                failures.push("validation reported the unreadable body again".into());
            }
            if findings
                .iter()
                .any(|error| error.code == ErrorCode::EmptyDependentTier)
            {
                failures.push("body rejection manufactured empty-tier validation".into());
            }
            assert!(
                middle.gra_tier().is_some(),
                "text recovery retains intact GRA"
            );
        }
        Policy::EmptyText(_) => {
            let retained = entry(middle, candidate.tier()).expect("empty text tier is retained");
            if retained.location() != talkbank_model::Location::Located(candidate.span())
                || !health.is_clean()
            {
                failures.push(
                    "empty optional content lost its slot or manufactured parse recovery".into(),
                );
            }
            if !findings.iter().any(|error| {
                error.code == ErrorCode::EmptyDependentTier
                    && error.location.span().expect("located diagnostic").start()
                        >= candidate.span().start()
                    && error.location.span().expect("located diagnostic").end()
                        <= candidate.span().end()
            }) {
                failures.push(format!(
                    "missing fault-local empty-content validation: {findings:?}"
                ));
            }
        }
    }
    if let Some(retained) = entry(middle, case.policy.tier())
        && retained.location() != talkbank_model::Location::Located(candidate.span())
    {
        failures.push("edited tier lost its slot provenance".into());
    }
    // Full validation's tier-pair count errors: a tainted domain is
    // skipped, so a damaged tier is not reported again as a count.
    let alignments: Vec<_> = findings
        .iter()
        .filter(|error| MAIN_TIER_COUNT_CODES.contains(&error.code))
        .collect();
    if !alignments.is_empty() {
        failures.push(format!(
            "file alignment validation must skip tainted domains: {alignments:?}"
        ));
    }
    // No case here withholds an alignment: a `%mor` fault removes the
    // parsed `%mor`, a `%gra` fault removes the parsed `%gra` and taints
    // nothing else, and a text fault taints no alignment domain (all checked
    // above), so recovered provenance must not surface as W600. Where a
    // parsed tier IS tainted, W600 is covered by
    // `a_gra_taint_suppresses_only_the_gra_alignment` and
    // `a_main_taint_keeps_the_mor_gra_alignment` (utterance metadata) and by
    // `spec/rules/W600/doubled-percent-on-tier.cha`.
    if middle
        .alignment_errors()
        .any(|error| error.code == ErrorCode::AlignmentNotChecked)
    {
        failures.push(format!(
            "recovered provenance manufactured a withheld-alignment warning: {:?}",
            middle.alignment_errors().collect::<Vec<_>>()
        ));
    }
    // Reuse the existing coordinate contract, including inverse diagnostic
    // translation. A strict tier fragment never certifies a recovery placeholder.
    let path = std::path::Path::new("E330_dependent_composition.md");
    for input in [
        candidate.tier_input(),
        candidate.tier_input().trim_end_matches('\n'),
    ] {
        super::assert_fragment_rebases(path, input, |offset, errors| {
            ChatParser::parse_dependent_tier(&parser, input, offset, errors)
        });
        let fragment_errors = ErrorCollector::new();
        let fragment = ChatParser::parse_dependent_tier(
            &parser,
            input,
            candidate.span().start(),
            &fragment_errors,
        );
        let reject = expected_code.is_some() || carrier == Carrier::Recovery;
        if matches!(fragment, ParseOutcome::Rejected) != reject {
            failures.push(format!("document/native/strict fragment distinction: {fragment:?}, {:?}, carrier={carrier:?}", fragment_errors.to_vec()));
        }
        if let ParseOutcome::Parsed(actual) = fragment {
            let retained =
                entry(middle, case.policy.tier()).expect("accepted fragment's document tier");
            let supplied = Span::new(
                candidate.span().start(),
                candidate.span().start() + input.len(),
            );
            if !actual.semantic_eq(&retained.tier)
                || actual.location() != talkbank_model::Location::Located(supplied)
            {
                failures.push("accepted fragment changed the validation-only tier".into());
            }
        }
    }
    // A file holding a line that did not parse has no import; any other
    // decodes, accepted or refused by validation, without parser trust. The
    // wire is the parse's own, with its file-level record; computed
    // alignments are presentation the import discards, so the uncomputed
    // parse writes the same model.
    let (parse, _) = observation.review.into_uncomputed();
    match talkbank_parser_tests::test_error::json_import(
        &serde_json::to_string(&parse).expect("wire encode"),
    ) {
        Ok(decoded) => {
            if !decoded.lines().semantic_eq(parse.lines())
                || decoded
                    .utterances()
                    .any(|utterance| !utterance.parse_health().is_unknown())
            {
                failures.push("wire import changed semantics or fabricated parser trust".into());
            }
        }
        Err(talkbank_model::validation::JsonImportRefusal::Recovered(_)) => {}
        Err(other) => failures.push(format!("wire import was not CHAT model JSON: {other}")),
    }
}

fn run(cases: impl IntoIterator<Item = Case>) {
    let control = admitted::Control::shared();
    let mut failures = Vec::new();
    for case in cases {
        observe(control, case, &mut failures);
    }
    assert!(
        failures.is_empty(),
        "complete interaction failure inventory:\n{}",
        failures.join("\n")
    );
}

// Test concurrency talkbank-parser-tests-dependent-composition-corpus-isolation: all five policy
// families share one immutable admitted control per process. Each case owns its candidate, parser,
// source/CST bundle and completed review; computed findings are borrowed rather than revalidated.

// Test state talkbank-parser-tests-dependent-composition-corpus-state: immutable authored E330
// cases are admitted as exact control-owned edits. One native parse/CST and consuming model review
// provide actual grammar, source bounds, recovery and alignment facts; no mutable files, caches or
// external processes are created.

/// Guards: MOR recovery retains healthy neighbors and taints only its actual MOR domain
/// Kind: contract
/// Not a type: Closed Policy/GraFault/TextTier payloads derive the selected tier and forbid
///   contradictory setup. ParsedCandidate owns one producing model/CST/findings bundle, then
///   consumes it into ReviewedCandidate retaining native facts and ModelReview computations. The
///   two E330 malformed MOR bodies must retain an unparsed slot while preserving independent
///   GRA/text tiers and exact source-local refusal behavior.
/// State: [talkbank-parser-tests-dependent-composition-corpus-state]
/// Concurrency: [talkbank-parser-tests-dependent-composition-corpus-isolation]
#[test]
fn morphology_recovery_keeps_healthy_tiers_and_only_mor_taint() {
    run([
        Case {
            replacement: "middle .",
            fixture: specimen!("a-mor-item-without-its-pos-separator-between-healthy-tiers.cha"),
            policy: Policy::Mor,
        },
        Case {
            replacement: "co| .",
            fixture: specimen!("a-mor-item-without-its-stem-between-healthy-tiers.cha"),
            policy: Policy::Mor,
        },
    ]);
}

/// Guards: Structural GRA recovery preserves source and distinguishes native versus document
///   diagnostics
/// Kind: contract
/// Not a type: Closed Policy/GraFault/TextTier payloads derive the selected tier and forbid
///   contradictory setup. ParsedCandidate owns one producing model/CST/findings bundle, then
///   consumes it into ReviewedCandidate retaining native facts and ModelReview computations. The
///   missing/nonnumeric E330 indices must have actual native recovery, explicit raw document
///   retention and the expected strict-fragment rejection.
/// State: [talkbank-parser-tests-dependent-composition-corpus-state]
/// Concurrency: [talkbank-parser-tests-dependent-composition-corpus-isolation]
#[test]
fn structural_gra_recovery_distinguishes_native_document_and_fragment() {
    run([
        Case {
            replacement: "|0|ROOT 2|1|PUNCT",
            fixture: specimen!("a-missing-gra-index-beside-healthy-mor.cha"),
            policy: Policy::Gra(GraFault::IndexDeletion),
        },
        Case {
            replacement: "bad|0|ROOT 2|1|PUNCT",
            fixture: specimen!("a-nonnumeric-gra-index-creates-native-error-recovery.cha"),
            policy: Policy::Gra(GraFault::Structural),
        },
    ]);
}

/// Guards: Lexically invalid GRA indices retain later relations without exposing a partial graph
/// Kind: contract
/// Not a type: Closed Policy/GraFault/TextTier payloads derive the selected tier and forbid
///   contradictory setup. ParsedCandidate owns one producing model/CST/findings bundle, then
///   consumes it into ReviewedCandidate retaining native facts and ModelReview computations. The
///   zero/oversized E330 index bytes must preserve their healthy native carrier, exact index code
///   and GRA-only taint while rejecting graph construction.
/// State: [talkbank-parser-tests-dependent-composition-corpus-state]
/// Concurrency: [talkbank-parser-tests-dependent-composition-corpus-isolation]
#[test]
fn lexical_gra_rejection_keeps_later_relation_and_only_gra_taint() {
    run([
        Case {
            replacement: "0|0|ROOT 2|1|PUNCT",
            fixture: specimen!("a-zero-gra-index-followed-by-an-intact-relation.cha"),
            policy: Policy::Gra(GraFault::ZeroIndex),
        },
        Case {
            replacement: "99999999999999999999999|0|ROOT 2|1|PUNCT",
            fixture: specimen!("an-overflowing-gra-index-followed-by-an-intact-relation.cha"),
            policy: Policy::Gra(GraFault::OversizedIndex),
        },
    ]);
}

/// Guards: Unreadable COM ENG and user text retain source markers without alignment taint
/// Kind: contract
/// Not a type: Closed Policy/GraFault/TextTier payloads derive the selected tier and forbid
///   contradictory setup. ParsedCandidate owns one producing model/CST/findings bundle, then
///   consumes it into ReviewedCandidate retaining native facts and ModelReview computations. The
///   three actual NAK-prefixed E330 bodies must emit exactly one fault-local E316, preserve
///   neighboring tiers and avoid duplicate semantic or empty-tier findings.
/// State: [talkbank-parser-tests-dependent-composition-corpus-state]
/// Concurrency: [talkbank-parser-tests-dependent-composition-corpus-isolation]
#[test]
fn free_text_recovery_preserves_independent_tiers_and_taints_no_alignment_domain() {
    run([
        Case {
            replacement: "\u{15}middle comment",
            fixture: specimen!("a-comment-body-beginning-with-a-bare-bullet-opener.cha"),
            policy: Policy::TextRecovery(TextTier::Com),
        },
        Case {
            replacement: "\u{15}middle translation",
            fixture: specimen!("a-translation-body-beginning-with-a-bare-bullet-opener.cha"),
            policy: Policy::TextRecovery(TextTier::Eng),
        },
        Case {
            replacement: "\u{15}middle café",
            fixture: specimen!("a-user-defined-body-beginning-with-a-bare-bullet-opener.cha"),
            policy: Policy::TextRecovery(TextTier::Xnote),
        },
    ]);
}

/// Guards: Empty optional text retains its source slot and semantic empty-content diagnosis
/// Kind: contract
/// Not a type: Closed Policy/GraFault/TextTier payloads derive the selected tier and forbid
///   contradictory setup. ParsedCandidate owns one producing model/CST/findings bundle, then
///   consumes it into ReviewedCandidate retaining native facts and ModelReview computations. The
///   COM/user E330 empty bodies must remain syntactically healthy, preserve their slots and yield
///   source-local EmptyDependentTier without recovery taint.
/// State: [talkbank-parser-tests-dependent-composition-corpus-state]
/// Concurrency: [talkbank-parser-tests-dependent-composition-corpus-isolation]
#[test]
fn empty_text_is_retained_for_validation_without_parse_taint() {
    run([
        Case {
            replacement: "",
            fixture: specimen!("an-empty-comment-keeps-parsed-provenance-until-validation.cha"),
            policy: Policy::EmptyText(TextTier::Com),
        },
        Case {
            replacement: "",
            fixture: specimen!("an-empty-user-defined-tier-keeps-its-label-until-validation.cha"),
            policy: Policy::EmptyText(TextTier::Xnote),
        },
    ]);
}

/// The count checks of the five tier pairs the removed
/// `ChatFile::validate_alignments` gate ran (main tier to `%mor`, `%mor` to
/// `%gra`, main tier to `%pho`, `%mod` and `%sin`), as full validation
/// reports them.
const MAIN_TIER_COUNT_CODES: [talkbank_model::ErrorCode; 9] = [
    talkbank_model::ErrorCode::MorCountMismatchTooFew,
    talkbank_model::ErrorCode::MorCountMismatchTooMany,
    talkbank_model::ErrorCode::MorGraCountMismatch,
    talkbank_model::ErrorCode::PhoCountMismatchTooFew,
    talkbank_model::ErrorCode::PhoCountMismatchTooMany,
    talkbank_model::ErrorCode::ModCountMismatchTooFew,
    talkbank_model::ErrorCode::ModCountMismatchTooMany,
    talkbank_model::ErrorCode::SinCountMismatchTooFew,
    talkbank_model::ErrorCode::SinCountMismatchTooMany,
];
