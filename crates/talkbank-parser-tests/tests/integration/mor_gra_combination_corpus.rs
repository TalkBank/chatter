//! Finite repeated-clitic combinations through admitted public CHAT workflows.
//! Source-owned edits distinguish item/chunk/relation spaces without fabricated ASTs.
#![allow(clippy::expect_used, clippy::panic)]

use talkbank_model::model::{DependentTier, DependentTierEntry, ParseHealthTier};
use talkbank_model::{
    ChatFile, ChatParser, ErrorCode, ErrorCollector, FragmentSemanticContext, ParseOutcome,
    SemanticEq, Span, TranscriptName, Utterance,
};
use talkbank_parser::TreeSitterParser;
use talkbank_parser::generated_views::{AsRawNode, MorDependentTierNode};
use talkbank_parser_tests::repo_paths::spec_example;

const CONTROL: &str = include_str!("../../../../corpus/reference/tiers/mor-gra-combinations.cha");
const MOR: &str = "pron:pers|we-Nom-S1~aux|have-Tense=Past~aux|have-Mood=Ind verb|find-Past noun|café-Case=Acc noun|ice_cream-PronType=Int,Rel .";
const GRA: &str = "1|4|NSUBJ 2|4|AUX 3|2|AUX 4|0|ROOT 5|4|OBJ 6|4|OBJ 7|4|PUNCT";

#[derive(Clone, Copy, Debug)]
enum Layout {
    Lf,
    CrLf,
}
impl Layout {
    fn source(self, source: &str) -> String {
        match self {
            Self::Lf => source.to_owned(),
            Self::CrLf => talkbank_parser_tests::line_ending::re_ended(source, "\r\n"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tier {
    Mor,
    Gra,
}
fn entry(turn: &Utterance, tier: Tier) -> Option<&DependentTierEntry> {
    turn.dependent_tiers.iter().find(|entry| match tier {
        Tier::Mor => matches!(entry.tier, DependentTier::Mor(_)),
        Tier::Gra => matches!(entry.tier, DependentTier::Gra(_)),
    })
}

#[path = "mor_gra_combination_admission.rs"]
mod admitted;

/// One example file under `spec/`, in the given line-ending layout.
fn specimen(example: &str, layout: Layout) -> String {
    layout.source(&spec_example(example))
}

fn require(condition: bool, message: impl Into<String>, failures: &mut Vec<String>) {
    if !condition {
        failures.push(message.into());
    }
}

fn finish(failures: Vec<String>) {
    assert!(
        failures.is_empty(),
        "complete combination failure inventory:\n{}",
        failures.join("\n")
    );
}

struct ObservedCombination<'a> {
    file: talkbank_model::LenientChatFile,
    source: talkbank_parser::generated_views::ParsedSource<'a>,
    parse: talkbank_model::CompletedDiagnostics,
    findings: talkbank_model::CompletedDiagnostics,
}

fn parse(source: &str) -> ObservedCombination<'_> {
    let parser = TreeSitterParser::new().expect("parser");
    let errors = ErrorCollector::new();
    let (mut file, native) = parser.parse_chat_file_with_source(source, &errors);
    let parse = talkbank_model::CompletedDiagnostics::admit(errors.into_vec())
        .expect("parse completes without intrinsic fault");
    let errors = ErrorCollector::new();
    file.report(
        talkbank_model::validation::ReportCoverage::complete(),
        &errors,
        TranscriptName::Anonymous,
    );
    let findings = talkbank_model::CompletedDiagnostics::admit(errors.into_vec())
        .expect("validation completes without intrinsic fault");
    ObservedCombination {
        file,
        source: native.expect("producing source"),
        parse,
        findings,
    }
}

fn preserve_neighbors(
    candidate: &admitted::Candidate<'_>,
    file: &talkbank_model::ReadOnlyChatFile,
    failures: &mut Vec<String>,
) {
    require(file.utterances().count() == 3, "turn count", failures);
    for (index, expected) in candidate.control().file().utterances().enumerate() {
        let span = candidate.translated(expected.main.location);
        let Some(actual) = file
            .utterances()
            .find(|turn| turn.main.location == talkbank_model::Location::Located(span))
        else {
            failures.push(format!("lost healthy main {index}: {span:?}"));
            continue;
        };
        require(
            actual.main.semantic_eq(&expected.main),
            format!("changed main {index}"),
            failures,
        );
        require(
            actual.parse_health().is_tier_clean(ParseHealthTier::Main),
            "main taint",
            failures,
        );
        if index != 1 {
            require(
                actual.semantic_eq(expected) && actual.parse_health().is_clean(),
                format!("changed neighboring turn {index}"),
                failures,
            );
        }
        for expected_entry in &expected.dependent_tiers {
            if index == 1
                && entry(expected, candidate.tier())
                    .is_some_and(|selected| std::ptr::eq(selected, expected_entry))
            {
                continue;
            }
            let span = candidate.translated(expected_entry.location());
            require(
                actual.dependent_tiers.iter().any(|actual| {
                    actual.location() == talkbank_model::Location::Located(span)
                        && actual.semantic_eq(expected_entry)
                }),
                format!("lost independent {}: {span:?}", expected_entry.kind()),
                failures,
            );
        }
    }
}

/// The model the file's JSON imports as, after checking it kept the file's
/// semantics and gained no parser trust; `None` when the file holds a line
/// that did not parse, which has no import.
fn wire_contract(
    file: &talkbank_model::LenientChatFile,
    failures: &mut Vec<String>,
) -> Option<ChatFile> {
    let decoded = match talkbank_parser_tests::test_error::json_import(
        &serde_json::to_string(file).expect("wire output"),
    ) {
        Ok(decoded) => decoded,
        Err(talkbank_model::validation::JsonImportRefusal::Recovered(_)) => return None,
        Err(other) => {
            failures.push(format!("wire input: {other}"));
            return None;
        }
    };
    require(
        decoded.lines().semantic_eq(file.lines()),
        "wire semantics",
        failures,
    );
    require(
        decoded
            .utterances()
            .all(|turn| turn.parse_health().is_unknown()),
        "wire fabricated parse health",
        failures,
    );
    require(
        decoded
            .utterances()
            .flat_map(|turn| &turn.dependent_tiers)
            .all(|entry| entry.content_span().is_none()),
        "wire fabricated body provenance",
        failures,
    );
    Some(decoded)
}

// Test concurrency talkbank-parser-tests-mor-gra-combination-corpus-isolation: onceLock admits
// each newline control once. Every candidate and native revision chain is test-owned.

// Test state talkbank-parser-tests-mor-gra-combination-corpus-state: committed CHAT/specimen bytes
// are read-only. Native parser state is local. Shared admitted controls are immutable.

/// Guards: Canonical clitic combinations preserve ordered chunks and fragment coordinates
/// Kind: contract
/// Not a type: Private Control admission binds immutable source and aligned model per newline
///   layout. Consuming Edit issues each candidate from that owner. ObservedCombination retains the
///   producing CST, model and intrinsically completed parse and validation findings. The authored
///   pronoun, repeated auxiliaries, café and ice_cream bytes must produce seven ordered chunks
///   through native parsing, independent fragment entry points and JSON.
/// State: [talkbank-parser-tests-mor-gra-combination-corpus-state]
/// Concurrency: [talkbank-parser-tests-mor-gra-combination-corpus-isolation]
#[test]
fn mor_gra_combinations_preserve_order_counts_and_public_fragments() {
    let mut failures = Vec::new();
    for layout in [Layout::Lf, Layout::CrLf] {
        let control = admitted::Control::shared(layout);
        let middle = control.middle();
        let mor = middle.mor_tier().expect("mor");
        require(
            middle.mor_alignable_word_count().get() == 4
                && mor.len() == 4
                && mor.count_chunks() == 7,
            "distinct main/item/chunk spaces",
            &mut failures,
        );
        require(
            mor.items()[0].post_clitics.len() == 2,
            "repeated post-clitics",
            &mut failures,
        );
        require(
            mor.items()[0].main.pos.category() == "pron"
                && mor.items()[0].main.pos.subcategories().eq(["pers"]),
            "POS subcategory",
            &mut failures,
        );
        let chunks: Vec<_> = mor.chunks().collect();
        let lemmas: Vec<_> = chunks.iter().map(|chunk| chunk.lemma()).collect();
        require(
            lemmas
                == [
                    Some("we"),
                    Some("have"),
                    Some("have"),
                    Some("find"),
                    Some("café"),
                    Some("ice_cream"),
                    None,
                ],
            "chunk/Unicode/compound ordering",
            &mut failures,
        );
        let host = &mor.items()[0].main.features;
        let clitic = &mor.items()[0].post_clitics[1].features;
        require(
            host.flat().iter().map(|f| f.as_str()).eq(["Nom", "S1"])
                && host.keyed().is_none()
                && clitic.flat().is_empty()
                && clitic
                    .keyed()
                    .is_some_and(|f| (f.key(), f.value()) == ("Mood", "Ind")),
            "ordered flat features and a keyed clitic feature",
            &mut failures,
        );
        let multivalue = &mor.items()[3].main.features;
        require(
            multivalue.flat().is_empty()
                && multivalue
                    .keyed()
                    .is_some_and(|f| (f.key(), f.value()) == ("PronType", "Int,Rel")),
            "one multivalue feature",
            &mut failures,
        );
        let parser = TreeSitterParser::new().expect("parser");
        for tier in [Tier::Mor, Tier::Gra] {
            let expected = entry(middle, tier).expect("tier");
            let span = expected.location();
            let input = &control.source()
                [span.span().expect("located").start()..span.span().expect("located").end()];
            let path = std::path::Path::new("corpus/reference/tiers/mor-gra-combinations.cha");
            super::assert_fragment_rebases(path, input, |offset, errors| {
                ChatParser::parse_dependent_tier(&parser, input, offset, errors)
            });
            super::assert_fragment_rebases(path, input, |offset, errors| {
                ChatParser::parse_dependent_tier_with_context(
                    &parser,
                    input,
                    offset,
                    &FragmentSemanticContext::new(),
                    errors,
                )
            });
            for offset in [
                0,
                span.span().expect("located").start(),
                span.span().expect("located").start() + 25,
            ] {
                let errors = ErrorCollector::new();
                let actual = ChatParser::parse_dependent_tier(&parser, input, offset, &errors);
                require(
                    matches!(actual, ParseOutcome::Parsed(ref actual) if actual.semantic_eq(&expected.tier)),
                    format!("standalone {tier:?}: {actual:?}"),
                    &mut failures,
                );
                require(
                    errors.is_empty(),
                    format!("fragment diagnostics {:?}", errors.to_vec()),
                    &mut failures,
                );
                let errors = ErrorCollector::new();
                let actual = ChatParser::parse_dependent_tier_with_context(
                    &parser,
                    input,
                    offset,
                    &FragmentSemanticContext::new(),
                    &errors,
                );
                require(
                    matches!(actual, ParseOutcome::Parsed(ref actual) if actual.semantic_eq(&expected.tier)),
                    "contextual tier",
                    &mut failures,
                );
                require(errors.is_empty(), "contextual errors", &mut failures);
            }
        }
        wire_contract(control.file(), &mut failures);
    }
    finish(failures);
}

/// Guards: Independent count spaces select their specified semantic diagnostics
/// Kind: policy
/// Not a type: Private Control admission binds immutable source and aligned model per newline
///   layout. Consuming Edit issues each candidate from that owner. ObservedCombination retains the
///   producing CST, model and intrinsically completed parse and validation findings. Five authored
///   MOR/GRA body replacements change item, chunk and relation counts differently and must select
///   E705, E706 or E720 without damaging neighbors.
/// State: [talkbank-parser-tests-mor-gra-combination-corpus-state]
/// Concurrency: [talkbank-parser-tests-mor-gra-combination-corpus-isolation]
#[test]
fn mor_gra_combinations_distinguish_items_from_word_chunks() {
    let mut failures = Vec::new();
    for layout in [Layout::Lf, Layout::CrLf] {
        let control = admitted::Control::shared(layout);
        for (code, example, tier, replacement, expected_items, expected_chunks, expected_code) in [
            (
                "E705",
                "rules/E705/item-joined-as-a-post-clitic.cha",
                Tier::Mor,
                MOR.replace(" verb|find-Past noun|café", " verb|find-Past~noun|café"),
                3,
                7,
                ErrorCode::MorCountMismatchTooFew,
            ),
            (
                "E706",
                "rules/E706/post-clitic-split-off.cha",
                Tier::Mor,
                MOR.replace("~aux|have-Tense=Past", " aux|have-Tense=Past"),
                5,
                7,
                ErrorCode::MorCountMismatchTooMany,
            ),
            (
                "E720",
                "rules/E720/post-clitic-removed-relation-kept.cha",
                Tier::Mor,
                MOR.replace("~aux|have-Mood=Ind", ""),
                4,
                6,
                ErrorCode::MorGraCountMismatch,
            ),
            (
                "E720",
                "rules/E720/post-clitic-relation-removed.cha",
                Tier::Gra,
                GRA.replace("3|2|AUX ", ""),
                4,
                7,
                ErrorCode::MorGraCountMismatch,
            ),
            (
                "E720",
                "rules/E720/relation-after-the-terminator.cha",
                Tier::Gra,
                format!("{GRA} 8|4|PUNCT"),
                4,
                7,
                ErrorCode::MorGraCountMismatch,
            ),
        ] {
            let candidate = control
                .edit(tier)
                .replace(&replacement, &specimen(example, layout));
            let observed = parse(candidate.source());
            let file = &observed.file;
            let parse = observed.parse.diagnostics();
            let findings = observed.findings.diagnostics();
            require(
                parse.is_empty(),
                format!("{example} syntax: {parse:?}"),
                &mut failures,
            );
            preserve_neighbors(&candidate, file, &mut failures);
            let middle = file.utterances().nth(1).expect("middle");
            let mor = middle.mor_tier().expect("mor");
            require(
                mor.len() == expected_items && mor.count_chunks() == expected_chunks,
                format!("{example} count spaces"),
                &mut failures,
            );
            require(
                middle.parse_health().is_clean(),
                "validation is not recovery",
                &mut failures,
            );
            require(
                findings.iter().any(|error| error.code == expected_code),
                format!("{example} findings: {findings:?}"),
                &mut failures,
            );
            if code != "E720" {
                require(
                    !findings
                        .iter()
                        .any(|error| error.code == ErrorCode::MorGraCountMismatch),
                    "item mutation changed unchanged chunk relation count",
                    &mut failures,
                );
            }
        }
    }
    finish(failures);
}

/// Each E702 recovery edit of the control's `%mor` body, paired with the
/// example file that holds the control with that edit made.
fn recovery_replacements() -> [(String, &'static str); 5] {
    [
        (
            MOR.replace("pron:pers|we-Nom", "pron:pers|-Nom"),
            "rules/E702/host-lemma-missing.cha",
        ),
        (
            MOR.replace("~aux|have-Tense", "~aux|-Tense"),
            "rules/E702/first-post-clitic-lemma-missing.cha",
        ),
        (
            MOR.replace("~aux|have-Mood", "~|have-Mood"),
            "rules/E702/second-post-clitic-pos-missing.cha",
        ),
        (
            MOR.replace("~aux|have-Mood", "~aux|have|again-Mood"),
            "rules/E702/extra-pipe-in-the-second-post-clitic.cha",
        ),
        (
            MOR.replace("Mood=Ind verb", "Mood=Ind~ verb"),
            "rules/E702/trailing-tilde.cha",
        ),
    ]
}

/// Guards: Recovered morphology retains source and independent grammatical relations
/// Kind: boundary
/// Not a type: Private Control admission binds immutable source and aligned model per newline
///   layout. Consuming Edit issues each candidate from that owner. ObservedCombination retains the
///   producing CST, model and intrinsically completed parse and validation findings. Five E702 byte
///   edits exercise native ERROR placement, tier health, strict refusal and exact readable
///   diagnostic ranges across LF and CRLF.
/// State: [talkbank-parser-tests-mor-gra-combination-corpus-state]
/// Concurrency: [talkbank-parser-tests-mor-gra-combination-corpus-isolation]
#[test]
fn mor_gra_combinations_recovery_retains_independent_turns_and_refuses_fragments() {
    let mut failures = Vec::new();
    for layout in [Layout::Lf, Layout::CrLf] {
        let control = admitted::Control::shared(layout);
        for (replacement, example) in recovery_replacements() {
            let candidate = control
                .edit(Tier::Mor)
                .replace(&replacement, &specimen(example, layout));
            let parser = TreeSitterParser::new().expect("parser");
            let observed = parse(candidate.source());
            let selected = observed
                .source
                .root()
                .expect("native root")
                .descendants()
                .map(|node| node.expect("associated descendant"))
                .find(|node| {
                    node.raw_node().start_byte() == candidate.span().start()
                        && node.raw_node().end_byte() == candidate.span().end()
                });
            require(
                selected.is_some_and(|node| {
                    let bound = node
                        .typed::<MorDependentTierNode>()
                        .expect("source-owned MOR identity");
                    bound.raw_node().has_error()
                }),
                format!("{example} lacks claimed native MOR recovery carrier"),
                &mut failures,
            );
            let file = &observed.file;
            let parse = observed.parse.diagnostics();
            let findings = observed.findings.diagnostics();
            require(
                parse
                    .iter()
                    .any(|error| error.code == ErrorCode::InvalidMorphologyFormat),
                format!("{example} parser findings: {parse:?}"),
                &mut failures,
            );
            preserve_neighbors(&candidate, file, &mut failures);
            let middle = file.utterances().nth(1).expect("middle");
            require(
                middle.parse_health().is_tier_tainted(ParseHealthTier::Mor)
                    && middle.parse_health().is_tier_clean(ParseHealthTier::Gra),
                "tier health domains",
                &mut failures,
            );
            require(
                middle.gra_tier().is_some(),
                "MOR fault removed intact GRA",
                &mut failures,
            );
            for offset in [0, candidate.span().start(), candidate.span().start() + 25] {
                let errors = ErrorCollector::new();
                let actual =
                    ChatParser::parse_dependent_tier(&parser, candidate.input(), offset, &errors);
                require(
                    matches!(actual, ParseOutcome::Rejected) && !errors.is_empty(),
                    format!("strict fragment admitted recovery: {actual:?}"),
                    &mut failures,
                );
            }
            for error in parse.iter().chain(findings) {
                require(
                    candidate
                        .source()
                        .get(
                            error.location.span().expect("located diagnostic").start()
                                ..error.location.span().expect("located diagnostic").end(),
                        )
                        .is_some(),
                    format!("unreadable diagnostic: {error:?}"),
                    &mut failures,
                );
            }
            wire_contract(file, &mut failures);
        }
    }
    finish(failures);
}

/// Guards: Incremental repair matches independently parsed cold outcomes
/// Kind: contract
/// Not a type: Private Control admission binds immutable source and aligned model per newline
///   layout. Consuming Edit issues each candidate from that owner. ObservedCombination retains the
///   producing CST, model and intrinsically completed parse and validation findings. The real
///   native tree edit and reuse protocol must agree with cold model and diagnostics through
///   healthy, broken and restored source revisions.
/// State: [talkbank-parser-tests-mor-gra-combination-corpus-state]
/// Concurrency: [talkbank-parser-tests-mor-gra-combination-corpus-isolation]
#[test]
fn mor_gra_combinations_incremental_edits_restore_cold_outcomes() {
    let mut failures = Vec::new();
    for layout in [Layout::Lf, Layout::CrLf] {
        let control = admitted::Control::shared(layout);
        let parser = TreeSitterParser::new().expect("parser");
        let mut previous = None;
        let [_, _, _, (replacement, example), _] = recovery_replacements();
        let candidate = control
            .edit(Tier::Mor)
            .replace(&replacement, &specimen(example, layout));
        for source in [control.source(), candidate.source(), control.source()] {
            let warm_errors = ErrorCollector::new();
            let (warm, revision) =
                parser.parse_chat_file_revision(source.to_owned(), previous.take(), &warm_errors);
            let revision =
                revision.unwrap_or_else(|_| panic!("the native parser produced no tree"));
            let cold_errors = ErrorCollector::new();
            let (cold, _) = parser.parse_chat_file_with_source(source, &cold_errors);
            require(
                warm == cold && warm_errors.to_vec() == cold_errors.to_vec(),
                "warm/cold source-owned repair",
                &mut failures,
            );
            require(
                revision.source() == source,
                "revision source",
                &mut failures,
            );
            previous = Some(revision);
        }
    }
    finish(failures);
}
