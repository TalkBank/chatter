//! Fragment API equivalence and coordinate contracts over admitted CHAT sources.
//! Models come from parsing; translation compares independent API entry points.
//! Fragment calls use the public `ChatParser` contract while retaining the
//! source-bound outcomes, coordinate checks and independent streaming baselines.

#![allow(clippy::expect_used, clippy::panic)]

use talkbank_model::model::{Header, Line, SemanticEq, WriteChat};
use talkbank_model::{
    ChatParser, ErrorCollector, FragmentSemanticContext, ParseOutcome, SpanShift,
};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::chat_corpus::ChatCorpus;
use talkbank_parser_tests::repo_paths::workspace_root;

#[path = "token_corpus.rs"]
mod token_contracts;

#[path = "tier_construction_corpus.rs"]
mod tier_construction_contracts;

#[path = "overlap_onset_corpus.rs"]
mod overlap_onset_contracts;

#[path = "gem_label_corpus.rs"]
mod gem_label_contracts;

#[path = "tim_corpus.rs"]
mod tim_contracts;

#[path = "pause_corpus.rs"]
mod pause_contracts;

#[path = "phonological_group_corpus.rs"]
mod phonological_group_contracts;

#[path = "gra_label_corpus.rs"]
mod gra_label_contracts;

#[path = "header_boundary_corpus.rs"]
mod header_boundary_contracts;

#[path = "header_admission_corpus.rs"]
mod header_admission_contracts;

#[path = "structured_id_corpus.rs"]
mod structured_id_contracts;

#[path = "metadata_header_corpus.rs"]
mod metadata_header_contracts;

#[path = "main_tier_recovery_corpus.rs"]
mod main_tier_recovery_contracts;

#[path = "separator_recovery_corpus.rs"]
mod separator_recovery_contracts;

#[path = "dependent_composition_corpus.rs"]
mod dependent_composition_contracts;

#[path = "mor_gra_combination_corpus.rs"]
mod mor_gra_combination_contracts;

#[path = "contextual_fragment_corpus.rs"]
mod contextual_fragment_contracts;

/// One native invocation owns both its admitted model and producing source CST.
struct ReferenceObservation<'a> {
    file: talkbank_model::ErrorFreeChatFile,
    source: talkbank_parser::generated_views::ParsedSource<'a>,
}

impl<'a> ReferenceObservation<'a> {
    fn parse(parser: &TreeSitterParser, source: &'a str) -> Self {
        let errors = ErrorCollector::new();
        let (file, producing_source) = parser.parse_chat_file_with_source(source, &errors);
        let file = talkbank_model::ErrorFreeChatFile::admit(talkbank_model::ParseProduct::Built {
            file,
            diagnostics: errors.into_vec(),
        })
        .expect("reference source is free of parser findings");
        Self {
            file,
            source: producing_source.expect("admitted native parse retains its producing CST"),
        }
    }
}

impl std::ops::Deref for ReferenceObservation<'_> {
    type Target = talkbank_model::ErrorFreeChatFile;
    fn deref(&self) -> &Self::Target {
        &self.file
    }
}

// Test concurrency talkbank-parser-tests-fragment-corpus-isolation: each test owns its parser,
// generated fragments and completed comparisons. Shared reference snapshots are immutable, and the
// ordered native-item iterator consumes each range once.

// Test state talkbank-parser-tests-fragment-corpus-state: read-only canonical snapshots supply
// exact native grammar bytes. Source-bound models, typed CST nodes, origin translations and
// contexts are locally owned in memory; no temporary files, cache databases or external processes
// are created.

/// Guards: Terminator recognition preserves spelling while free strings retain unlocated provenance
/// Kind: contract
/// Not a type: Fragment origins and semantic context are admitted separately from CHAT validity.
///   ReferenceObservation retains one native invocation's error-free model and producing source
///   CST, and shared ChatCorpus snapshots retain exact immutable fixture bytes. Actual reference
///   terminators and separators determine lexical acceptance, derived MOR tier semantics and the
///   precise derived terminator range.
/// State: [talkbank-parser-tests-fragment-corpus-state]
/// Concurrency: [talkbank-parser-tests-fragment-corpus-isolation]
#[test]
fn reference_terminator_tokens_roundtrip_without_claiming_source_provenance() {
    use talkbank_model::alignment::helpers::{ContentItem, walk_content};
    use talkbank_model::model::{MorTier, Terminator};

    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("reference corpus");
    let mor_file = talkbank_parser_tests::test_error::strict_parse(parser.parse_chat_file(
        include_str!("../../../../corpus/reference/tiers/mor-gra.cha"),
    ))
    .expect("morphology reference parses");
    let mor_item = mor_file
        .utterances()
        .filter_map(|utterance| utterance.mor_tier())
        .flat_map(|tier| tier.items())
        .next()
        .expect("reference morphology item");
    let mut terminators = std::collections::BTreeSet::new();
    let mut separators = std::collections::BTreeSet::new();
    for fixture in corpus.fixtures() {
        let file = talkbank_parser_tests::test_error::strict_parse(
            parser.parse_chat_file(fixture.source()),
        )
        .expect("reference parses");
        for utterance in file.utterances() {
            if let Some(expected) = utterance.main.content.ending.terminator() {
                let spelling = expected.to_chat_string();
                let actual =
                    Terminator::try_from_chat_str(talkbank_model::Location::Unlocated, &spelling)
                        .expect("parsed terminator's canonical spelling is recognized");
                assert!(
                    actual.semantic_eq(expected),
                    "{} {spelling:?}",
                    fixture.path().display()
                );
                assert_eq!(
                    actual.location(),
                    talkbank_model::Location::Unlocated,
                    "a free string cannot certify a source span"
                );
                assert_eq!(actual.to_chat_string(), spelling);
                // A caller that owns the parser's location passes it in; lexical
                // recognition alone above still carries no provenance.
                assert_eq!(
                    Terminator::try_from_chat_str(expected.location(), &spelling).as_ref(),
                    Some(expected)
                );
                assert!(Terminator::is_chat_terminator(&spelling));
                if terminators.insert(spelling.clone()) {
                    // These fragments combine real parsed model values. Their
                    // coordinates belong to the derived input, not the original
                    // fixtures; lexical recognition cannot transfer provenance.
                    for items in [Vec::new(), vec![mor_item.clone()]] {
                        let expected_tier = MorTier::new_mor(
                            talkbank_model::Location::Unlocated,
                            items,
                            expected.clone(),
                        );
                        let input = expected_tier.to_content();
                        let errors = ErrorCollector::new();
                        let ParseOutcome::Parsed(actual_tier) =
                            ChatParser::parse_mor_tier(&parser, &input, 0, &errors)
                        else {
                            panic!("reference-derived morphology rejected: {input:?}");
                        };
                        assert!(errors.is_empty(), "{input:?}: {:?}", errors.to_vec());
                        assert!(actual_tier.semantic_eq(&expected_tier), "{input:?}");
                        assert_eq!(actual_tier.to_content(), input);
                        assert_eq!(
                            actual_tier.terminator.location(),
                            talkbank_model::Location::Located(talkbank_model::Span::new(
                                input.len() - spelling.len(),
                                input.len(),
                            )),
                            "terminator belongs to the derived fragment: {input:?}",
                        );
                    }
                }
            }
            walk_content(&utterance.main.content.content, None, &mut |item| {
                if let ContentItem::Separator(separator) = item {
                    let spelling = separator.to_chat_string();
                    assert!(
                        Terminator::try_from_chat_str(
                            talkbank_model::Location::Unlocated,
                            &spelling
                        )
                        .is_none(),
                        "content separators are not terminators: {spelling:?}"
                    );
                    assert!(!Terminator::is_chat_terminator(&spelling));
                    separators.insert(spelling);
                }
            });
        }
    }
    assert!(
        !terminators.is_empty() && !separators.is_empty(),
        "both admission and refusal require parsed-reference witnesses"
    );
}

/// Check the coordinate wire contract without inventing an expected model or
/// diagnostic code. The fixture runner separately enforces the spec's claim.
#[path = "fragment_rebasing.rs"]
mod fragment_rebasing;
use fragment_rebasing::assert_fragment_rebases;

/// Guards: Main-tier fragment recovery preserves caller coordinates for both final-newline forms
/// Kind: contract
/// Not a type: Fragment origins and semantic context are admitted separately from CHAT validity.
///   ReferenceObservation retains one native invocation's error-free model and producing source
///   CST, and shared ChatCorpus snapshots retain exact immutable fixture bytes. Each actual spec
///   main-tier slice must preserve native recovery models/findings under origin shifts, including
///   synthetic adapter suffix clipping.
/// State: [talkbank-parser-tests-fragment-corpus-state]
/// Concurrency: [talkbank-parser-tests-fragment-corpus-isolation]
#[test]
fn spec_main_tier_fragments_preserve_recovery_under_rebasing() {
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::specification().expect("canonical spec fixtures");
    let mut recovered = 0;
    for fixture in corpus.fixtures() {
        let file_errors = ErrorCollector::new();
        let file = parser.parse_chat_file_streaming(fixture.source(), &file_errors);
        for utterance in file.utterances() {
            let span = utterance.main.location;
            let input = fixture
                .source()
                .get(span.span().expect("located").start()..span.span().expect("located").end())
                .expect("retained main tier belongs to its spec source");
            // The fragment adapter may append a synthetic terminator. Exercise
            // both byte forms from the same canonical source, including recovery
            // diagnostics whose end must not expose that appended newline.
            for input in [input, input.trim_end_matches('\n')] {
                recovered += usize::from(assert_fragment_rebases(
                    fixture.path(),
                    input,
                    |offset, errors| ChatParser::parse_main_tier(&parser, input, offset, errors),
                ));
            }
        }
    }
    assert!(recovered > 0, "spec corpus must exercise fragment recovery");
}

/// Guards: Strict fragment APIs refuse adjacent headers whole tiers and mismatched header kinds
/// Kind: boundary
/// Not a type: Fragment origins and semantic context are admitted separately from CHAT validity.
///   ReferenceObservation retains one native invocation's error-free model and producing source
///   CST, and shared ChatCorpus snapshots retain exact immutable fixture bytes. Actual adjacent
///   reference ranges must trigger the proper public adapter refusal while valid non-ID headers
///   retain diagnostic-free ID absence.
/// State: [talkbank-parser-tests-fragment-corpus-state]
/// Concurrency: [talkbank-parser-tests-fragment-corpus-isolation]
#[test]
fn reference_fragment_boundaries_refuse_extra_headers_and_wrong_tier_kinds() {
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("admitted reference corpus");
    let mut witnesses = [0; 3];
    for fixture in corpus.fixtures() {
        let file = talkbank_parser_tests::test_error::strict_parse(
            parser.parse_chat_file(fixture.source()),
        )
        .expect("reference parses cleanly");
        for pair in file.lines().windows(2) {
            let [Line::Header(first), Line::Header(second)] = pair else {
                continue;
            };
            let (first, second) = (first.location(), second.location());
            let input = fixture
                .source()
                .get(first.span().expect("located").start()..second.span().expect("located").end())
                .expect("adjacent headers belong to the same parsed source");
            assert!(
                !talkbank_parser_tests::test_error::fragment_result(
                    |errors| parser.parse_header(input, 0, errors)
                )
                .expect_err("strict one-header API must refuse adjacent reference headers")
                .is_empty()
            );
            assert_fragment_rebases(fixture.path(), input, |offset, errors| {
                let outcome = ChatParser::parse_header(&parser, input, offset, errors);
                assert!(
                    matches!(outcome, ParseOutcome::Rejected),
                    "one-header API accepted two headers: {} {input:?}",
                    fixture.path().display()
                );
                outcome
            });
            witnesses[0] += 1;
        }
        for line in file.lines() {
            match line {
                Line::Record(record) => panic!("a test fixture holds a file record: {record:?}"),
                Line::Unreadable(line) => {
                    panic!(
                        "a test fixture holds an unreadable line: {:?}",
                        line.bytes()
                    )
                }
                Line::Header(header) => {
                    let span = header.location();
                    let header_input = fixture
                        .source()
                        .get(
                            span.span().expect("located").start()
                                ..span.span().expect("located").end(),
                        )
                        .expect("reference header source");
                    assert!(
                        !talkbank_parser_tests::test_error::fragment_result(
                            |errors| parser.parse_main_tier(header_input, 0, errors)
                        )
                        .expect_err("strict main-tier API must refuse a reference header")
                        .is_empty()
                    );
                    assert!(
                        !talkbank_parser_tests::test_error::fragment_result(
                            |errors| parser.parse_word(header_input, 0, errors)
                        )
                        .expect_err("strict word API must refuse a reference header")
                        .is_empty()
                    );
                    if matches!(header.as_ref(), Header::ID(_)) {
                        continue;
                    }
                    let input = header_input;
                    // The ID adapter selects a typed value, not CHAT validity:
                    // a valid non-ID header has no ID and no syntax diagnostic.
                    for offset in [0, 17] {
                        let errors = ErrorCollector::new();
                        let outcome = ChatParser::parse_id_header(&parser, input, offset, &errors);
                        assert!(
                            matches!(outcome, ParseOutcome::Rejected),
                            "ID API accepted another header kind: {} {input:?}",
                            fixture.path().display()
                        );
                        assert!(
                            errors.is_empty(),
                            "valid header was diagnosed: {} {input:?}: {:?}",
                            fixture.path().display(),
                            errors.to_vec()
                        );
                    }
                    witnesses[1] += 1;
                }
                Line::Utterance(utterance) => {
                    let span = utterance.main.location;
                    let input = fixture
                        .source()
                        .get(
                            span.span().expect("located").start()
                                ..span.span().expect("located").end(),
                        )
                        .expect("main tier belongs to parsed source");
                    assert!(
                        !talkbank_parser_tests::test_error::fragment_result(
                            |errors| parser.parse_word(input, 0, errors)
                        )
                        .expect_err("strict word API must refuse an entire reference main tier")
                        .is_empty()
                    );
                    assert_fragment_rebases(fixture.path(), input, |offset, errors| {
                        let outcome = ChatParser::parse_header(&parser, input, offset, errors);
                        assert!(
                            matches!(outcome, ParseOutcome::Rejected),
                            "header API accepted speech: {} {input:?}",
                            fixture.path().display()
                        );
                        outcome
                    });
                    witnesses[2] += 1;
                }
            }
        }
    }
    assert!(
        witnesses.iter().all(|count| *count > 0),
        "every refusal needs reference witnesses: {witnesses:?}"
    );
}

/// Guards: Header and dependent-tier fragment recovery preserves shifted source observations
/// Kind: contract
/// Not a type: Fragment origins and semantic context are admitted separately from CHAT validity.
///   ReferenceObservation retains one native invocation's error-free model and producing source
///   CST, and shared ChatCorpus snapshots retain exact immutable fixture bytes. The actual
///   malformed spec header/tier slices must witness recovery independently for both native entry
///   points and retain exact origin translation.
/// State: [talkbank-parser-tests-fragment-corpus-state]
/// Concurrency: [talkbank-parser-tests-fragment-corpus-isolation]
#[test]
fn spec_header_and_dependent_fragments_preserve_recovery_under_rebasing() {
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::specification().expect("canonical spec fixtures");
    let mut recovered = [0; 2];
    for fixture in corpus.fixtures() {
        let file_errors = ErrorCollector::new();
        let file = parser.parse_chat_file_streaming(fixture.source(), &file_errors);
        for line in file.lines() {
            match line {
                // A refused line has no fragment to rebase.
                Line::Unreadable(_) | Line::Record(_) => {}
                Line::Header(span) => {
                    let input = fixture
                        .source()
                        .get(
                            span.location().span().expect("located").start()
                                ..span.location().span().expect("located").end(),
                        )
                        .expect("retained header belongs to its spec source");
                    recovered[0] += usize::from(assert_fragment_rebases(
                        fixture.path(),
                        input,
                        |offset, errors| ChatParser::parse_header(&parser, input, offset, errors),
                    ));
                }
                Line::Utterance(utterance) => {
                    for entry in &utterance.dependent_tiers {
                        let span = entry.location();
                        let input = fixture
                            .source()
                            .get(
                                span.span().expect("located").start()
                                    ..span.span().expect("located").end(),
                            )
                            .expect("retained dependent tier belongs to its spec source");
                        recovered[1] += usize::from(assert_fragment_rebases(
                            fixture.path(),
                            input,
                            |offset, errors| {
                                ChatParser::parse_dependent_tier(&parser, input, offset, errors)
                            },
                        ));
                    }
                }
            }
        }
    }
    assert!(
        recovered.iter().all(|count| *count > 0),
        "each API needs spec recovery witnesses: {recovered:?}"
    );
}

/// Guards: Utterance document adapters retain real recovery across caller origins
/// Kind: contract
/// Not a type: Fragment origins and semantic context are admitted separately from CHAT validity.
///   ReferenceObservation retains one native invocation's error-free model and producing source
///   CST, and shared ChatCorpus snapshots retain exact immutable fixture bytes. Whole generated
///   spec documents with and without final newlines must keep their actual utterance outcomes and
///   located recovery diagnostics.
/// State: [talkbank-parser-tests-fragment-corpus-state]
/// Concurrency: [talkbank-parser-tests-fragment-corpus-isolation]
#[test]
fn spec_documents_preserve_utterance_adapter_recovery_under_rebasing() {
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::specification().expect("canonical spec fixtures");
    let mut recovered = 0;
    for fixture in corpus.fixtures() {
        // The utterance adapter explicitly supports full documents as
        // well as fragments. Keep that real input boundary covered, including
        // documents from which no complete utterance can be admitted.
        for input in [fixture.source(), fixture.source().trim_end_matches('\n')] {
            recovered += usize::from(assert_fragment_rebases(
                fixture.path(),
                input,
                |offset, errors| ChatParser::parse_utterance(&parser, input, offset, errors),
            ));
        }
    }
    assert!(
        recovered > 0,
        "spec documents must exercise utterance adapter recovery"
    );
}

/// Guards: Participant fragments agree with the same producing source model at each origin
/// Kind: contract
/// Not a type: Fragment origins and semantic context are admitted separately from CHAT validity.
///   ReferenceObservation retains one native invocation's error-free model and producing source
///   CST, and shared ChatCorpus snapshots retain exact immutable fixture bytes. Typed native
///   participant ranges must match all AST entries, and context-free/contextual public calls must
///   preserve actual parsed participant semantics.
/// State: [talkbank-parser-tests-fragment-corpus-state]
/// Concurrency: [talkbank-parser-tests-fragment-corpus-isolation]
#[test]
fn reference_participants_roundtrip_through_entry_fragment_api() {
    use talkbank_parser::generated_views::{AsRawNode, ParticipantNode};

    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("admitted reference corpus");
    let mut compared = 0;
    for fixture in corpus.fixtures() {
        let file = ReferenceObservation::parse(&parser, fixture.source());
        let parsed_source = &file.source;
        let mut ranges: Vec<_> = parsed_source
            .root()
            .expect("source-bound reference root")
            .descendants()
            .filter_map(|node| {
                node.expect("source-bound reference descendant")
                    .typed::<ParticipantNode>()
                    .map(|participant| participant.raw_node().byte_range())
            })
            .collect();
        ranges.sort_by_key(|range| range.start);
        let entries: Vec<_> = file
            .headers()
            .filter_map(|header| {
                let Header::Participants { entries } = header else {
                    return None;
                };
                Some(entries.iter())
            })
            .flatten()
            .collect();
        assert_eq!(
            ranges.len(),
            entries.len(),
            "{}: CST/AST participant census",
            fixture.path().display()
        );
        let context = FragmentSemanticContext::new();
        for (entry, range) in entries.into_iter().zip(ranges) {
            let input = fixture
                .source()
                .get(range.clone())
                .expect("participant source span");
            for offset in [0, range.start, range.start + 17] {
                let errors = ErrorCollector::new();
                let ParseOutcome::Parsed(actual) =
                    ChatParser::parse_participant_entry(&parser, input, offset, &errors)
                else {
                    panic!("entry rejected: {} {input:?}", fixture.path().display());
                };
                assert!(
                    errors.is_empty(),
                    "{} {input:?}: {:?}",
                    fixture.path().display(),
                    errors.to_vec()
                );
                assert!(
                    actual.semantic_eq(entry),
                    "entry: {} {input:?}",
                    fixture.path().display()
                );
                let contextual_errors = ErrorCollector::new();
                let ParseOutcome::Parsed(contextual) =
                    ChatParser::parse_participant_entry_with_context(
                        &parser,
                        input,
                        offset,
                        &context,
                        &contextual_errors,
                    )
                else {
                    panic!(
                        "contextual entry rejected: {} {input:?}",
                        fixture.path().display()
                    );
                };
                assert!(
                    contextual_errors.is_empty(),
                    "{:?}",
                    contextual_errors.to_vec()
                );
                assert_eq!(contextual, actual, "context-free participant semantics");
                compared += 1;
            }
        }
    }
    assert!(
        compared > 0,
        "reference population must contain participants"
    );
}

/// Guards: Word fragments retain reference spelling coordinates CA context and replacement
///   lexicality
/// Kind: contract
/// Not a type: Fragment origins and semantic context are admitted separately from CHAT validity.
///   ReferenceObservation retains one native invocation's error-free model and producing source
///   CST, and shared ChatCorpus snapshots retain exact immutable fixture bytes. Real source words
///   must match standalone/contextual parsing, with independent CA omission, overlap-cleaning and
///   replacement witnesses plus non-CA refusal policy.
/// State: [talkbank-parser-tests-fragment-corpus-state]
/// Concurrency: [talkbank-parser-tests-fragment-corpus-isolation]
#[test]
fn reference_words_preserve_spelling_and_coordinates_through_fragment_api() {
    use talkbank_model::alignment::helpers::{WordItem, walk_words};

    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("admitted reference corpus");
    let mut compared = 0;
    let mut overlap_lexical_witnesses = std::collections::BTreeSet::new();
    let mut replacement_lexical_witnesses = 0;
    let mut ca_omission_witnesses = 0;
    for fixture in corpus.fixtures() {
        let file = talkbank_parser_tests::test_error::strict_parse(
            parser.parse_chat_file(fixture.source()),
        )
        .expect("reference parses cleanly");
        let ca_mode = file.lines().iter().any(|line| matches!(line,
            Line::Header(header) if matches!(header.as_ref(),
                Header::Options { options } if options.iter().any(|option|
                    option.has_effect(talkbank_model::model::CaOptionEffect::ParentheticalIsCaOmission)))));
        let context = if ca_mode {
            FragmentSemanticContext::for_mode(talkbank_model::validation::ConversationMode::Ca)
        } else {
            FragmentSemanticContext::new()
        };
        for line in file.lines() {
            let Line::Utterance(utterance) = line else {
                continue;
            };
            walk_words(&utterance.main.content.content, None, &mut |item| {
                let word = match item {
                    WordItem::Word(word) => word,
                    WordItem::ReplacedWord(replaced) => {
                        if fixture
                            .path()
                            .ends_with("annotation/errors-and-replacements.cha")
                            && replaced.word.raw_text() == "child"
                        {
                            assert_eq!(replaced.word.cleaned_text(), "child");
                            assert!(!replaced.replacement.words.is_empty());
                            for replacement in &replaced.replacement.words {
                                assert!(!replacement.cleaned_text().contains(['[', ']']));
                            }
                            replacement_lexical_witnesses += 1;
                        }
                        &replaced.word
                    }
                    WordItem::Separator(_) => return,
                };
                let input = fixture
                    .source()
                    .get(
                        word.location.span().expect("located").start() as usize
                            ..word.location.span().expect("located").end() as usize,
                    )
                    .expect("parsed word belongs to reference source");
                let errors = ErrorCollector::new();
                let parsed = ChatParser::parse_word(
                    &parser,
                    input,
                    word.location.span().expect("located").start() as usize,
                    &errors,
                );
                assert!(
                    errors.is_empty(),
                    "{} {input:?}: {:?}",
                    fixture.path().display(),
                    errors.to_vec()
                );
                let ParseOutcome::Parsed(mut actual) = parsed else {
                    panic!("word rejected: {} {input:?}", fixture.path().display());
                };
                assert_eq!(
                    actual.location,
                    word.location,
                    "coordinates: {}",
                    fixture.path().display()
                );
                assert_eq!(
                    actual.raw_text(),
                    word.raw_text(),
                    "spelling: {}",
                    fixture.path().display()
                );
                if fixture.path().ends_with("ca/overlaps.cha") {
                    let expected = match word.raw_text().as_str() {
                        "b⌉" => Some("b"),
                        "h⌋" => Some("h"),
                        _ => None,
                    };
                    if let Some(expected) = expected {
                        assert_eq!(word.cleaned_text(), expected);
                        assert_eq!(actual.cleaned_text(), expected);
                        overlap_lexical_witnesses.insert(expected);
                    }
                }
                // The standalone API has no enclosing @Options context. Its
                // caller applies the shared contextual interpretation explicitly.
                if ca_mode {
                    talkbank_model::model::content::word::ca::normalize_ca_omission_word(
                        &mut actual,
                    );
                }
                assert!(
                    actual.semantic_eq(word),
                    "word semantics: {} {input:?}",
                    fixture.path().display()
                );
                let contextual_errors = ErrorCollector::new();
                let ParseOutcome::Parsed(contextual) = ChatParser::parse_word_with_context(
                    &parser,
                    input,
                    word.location.span().expect("located").start() as usize,
                    &context,
                    &contextual_errors,
                ) else {
                    panic!(
                        "contextual word rejected: {} {input:?}",
                        fixture.path().display()
                    );
                };
                assert!(
                    contextual_errors.is_empty(),
                    "{:?}",
                    contextual_errors.to_vec()
                );
                assert_eq!(contextual.location, word.location);
                assert_eq!(contextual.raw_text(), word.raw_text());
                assert!(
                    contextual.semantic_eq(word),
                    "contextual word semantics: {} {input:?}",
                    fixture.path().display()
                );
                if matches!(
                    word.category(),
                    Some(talkbank_model::model::WordCategory::CAOmission)
                ) {
                    use talkbank_model::validation::{Validate, ValidationContext};
                    assert!(ca_mode, "reference CA omissions retain their file context");
                    use talkbank_model::validation::ConversationMode;
                    for mode in [ConversationMode::Ca, ConversationMode::Standard] {
                        let errors = ErrorCollector::new();
                        contextual.validate(
                            &ValidationContext::builder()
                                .with_conversation_mode(mode)
                                .build(),
                            &errors,
                        );
                        let findings = errors.into_vec();
                        let invalid_format: Vec<_> = findings
                            .iter()
                            .filter(|error| {
                                error.code == talkbank_model::ErrorCode::InvalidWordFormat
                            })
                            .collect();
                        let expected = match mode {
                            ConversationMode::Ca => 0,
                            ConversationMode::Standard => 1,
                        };
                        assert_eq!(invalid_format.len(), expected, "{findings:?}");
                        if let Some(finding) = invalid_format.first() {
                            assert_eq!(
                                finding.location.span().expect("located diagnostic"),
                                word.location.span().expect("located")
                            );
                            assert_eq!(
                                finding.message,
                                "CA omission '(word)' used outside CA mode"
                            );
                        }
                    }
                    assert!(
                        contextual.semantic_eq(word),
                        "validation must not rewrite the omission"
                    );
                    ca_omission_witnesses += 1;
                }
                compared += 1;
            });
        }
    }
    assert!(compared > 0, "reference population must contain words");
    assert!(
        ca_omission_witnesses > 0,
        "CA context contract needs reference witnesses"
    );
    assert_eq!(overlap_lexical_witnesses, ["b", "h"].into_iter().collect());
    assert_eq!(
        replacement_lexical_witnesses, 2,
        "both authored child replacements must be exercised"
    );
}

/// Guards: Option context cannot admit an entire reference main tier as one word
/// Kind: boundary
/// Not a type: Fragment origins and semantic context are admitted separately from CHAT validity.
///   ReferenceObservation retains one native invocation's error-free model and producing source
///   CST, and shared ChatCorpus snapshots retain exact immutable fixture bytes. The actual CA
///   source tier must remain refused at three origins with identical diagnostics under empty and CA
///   semantic contexts.
/// State: [talkbank-parser-tests-fragment-corpus-state]
/// Concurrency: [talkbank-parser-tests-fragment-corpus-isolation]
#[test]
fn contextual_word_options_do_not_turn_a_reference_tier_into_a_word() {
    let source = include_str!("../../../../corpus/reference/ca/nonvocal-and-long-features.cha");
    let parser = TreeSitterParser::new().expect("parser");
    let file = talkbank_parser_tests::test_error::strict_parse(parser.parse_chat_file(source))
        .expect("reference parses");
    let span = file
        .utterances()
        .next()
        .expect("reference speech")
        .main
        .location;
    let input = source
        .get(
            span.span().expect("located").start() as usize
                ..span.span().expect("located").end() as usize,
        )
        .expect("main-tier source");
    for offset in [
        0,
        span.span().expect("located").start() as usize,
        span.span().expect("located").start() as usize + 17,
    ] {
        let errors = ErrorCollector::new();
        let baseline = ChatParser::parse_word(&parser, input, offset, &errors);
        assert!(matches!(baseline, ParseOutcome::Rejected));
        assert!(!errors.is_empty());
        for context in [
            FragmentSemanticContext::new(),
            FragmentSemanticContext::for_mode(talkbank_model::validation::ConversationMode::Ca),
        ] {
            let contextual_errors = ErrorCollector::new();
            let actual = ChatParser::parse_word_with_context(
                &parser,
                input,
                offset,
                &context,
                &contextual_errors,
            );
            assert_eq!(actual, baseline);
            assert_eq!(contextual_errors.to_vec(), errors.to_vec());
        }
    }
}

/// Guards: Standalone dependent-tier calls preserve every reference tier payload
/// Kind: contract
/// Not a type: Fragment origins and semantic context are admitted separately from CHAT validity.
///   ReferenceObservation retains one native invocation's error-free model and producing source
///   CST, and shared ChatCorpus snapshots retain exact immutable fixture bytes. Exact original
///   dependent-tier ranges must retain semantic equality through the separate strict public tier
///   entry point.
/// State: [talkbank-parser-tests-fragment-corpus-state]
/// Concurrency: [talkbank-parser-tests-fragment-corpus-isolation]
#[test]
fn reference_dependent_tiers_preserve_semantics_through_standalone_api() {
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("admitted reference corpus");
    let mut compared = 0;
    for fixture in corpus.fixtures() {
        let file = talkbank_parser_tests::test_error::strict_parse(
            parser.parse_chat_file(fixture.source()),
        )
        .expect("reference parses cleanly");
        for line in file.lines() {
            let Line::Utterance(utterance) = line else {
                continue;
            };
            for tier in &utterance.dependent_tiers {
                let span = tier.location();
                let input = fixture
                    .source()
                    .get(span.span().expect("located").start()..span.span().expect("located").end())
                    .expect("dependent tier belongs to reference source");
                let actual = talkbank_parser_tests::test_error::fragment_result(|errors| {
                    parser.parse_dependent_tier(input, 0, errors)
                })
                .expect("source-backed reference dependent tier parses cleanly");
                assert!(
                    actual.semantic_eq(&tier.tier),
                    "tier: {} {input:?}",
                    fixture.path().display()
                );
                compared += 1;
            }
        }
    }
    assert!(
        compared > 0,
        "reference population must contain dependent tiers"
    );
}

/// Guards: Whole-file fragment translation preserves model spans and snippet-local diagnostic
///   context
/// Kind: contract
/// Not a type: Fragment origins and semantic context are admitted separately from CHAT validity.
///   ReferenceObservation retains one native invocation's error-free model and producing source
///   CST, and shared ChatCorpus snapshots retain exact immutable fixture bytes. Reference/error
///   source bytes at origins zero and 17 must agree with independent streaming, edit-shift and
///   checked-map APIs without shifting independent snippets.
/// State: [talkbank-parser-tests-fragment-corpus-state]
/// Concurrency: [talkbank-parser-tests-fragment-corpus-isolation]
#[test]
fn file_fragments_preserve_models_and_snippet_relative_diagnostics() {
    let parser = TreeSitterParser::new().expect("parser");
    let mut mapped_diagnostics = 0;
    for corpus in [ChatCorpus::reference(), ChatCorpus::specification()] {
        let corpus = corpus.expect("admitted corpus");
        for fixture in corpus.fixtures() {
            let baseline_errors = ErrorCollector::new();
            let baseline = parser.parse_chat_file_streaming(fixture.source(), &baseline_errors);
            for offset in [0, 17] {
                let errors = ErrorCollector::new();
                let ParseOutcome::Parsed(actual) =
                    ChatParser::parse_chat_file(&parser, fixture.source(), offset, &errors)
                else {
                    panic!(
                        "representable file fragment rejected: {}",
                        fixture.path().display()
                    );
                };
                let expected = talkbank_parser_tests::span_offset::shifted(
                    baseline.clone(),
                    0,
                    offset as isize,
                );
                assert_eq!(
                    actual,
                    expected,
                    "model: {} at {offset}",
                    fixture.path().display()
                );
                // Exercise the public diagnostic owner, not a parallel field
                // walk. Context still belongs to its independently owned snippet.
                let expected_errors = talkbank_parser_tests::span_offset::shifted(
                    baseline_errors.to_vec(),
                    0,
                    offset as isize,
                );
                // Checked mapping is a separate API from both edit shifting
                // and the parser's diagnostic-translation adapter. Original
                // parser diagnostics provide the input, including their snippets.
                let mapped_errors = baseline_errors
                    .to_vec()
                    .try_map_spans(&mut |span| {
                        Ok::<_, std::convert::Infallible>(talkbank_model::Span::new(
                            span.start() + offset,
                            span.end() + offset,
                        ))
                    })
                    .expect("bounded fixture displacement is infallible");
                mapped_diagnostics += mapped_errors.len();
                assert_eq!(
                    mapped_errors,
                    expected_errors,
                    "checked diagnostic map: {} at {offset}",
                    fixture.path().display()
                );
                assert_eq!(
                    errors.to_vec(),
                    expected_errors,
                    "diagnostics: {} at {offset}",
                    fixture.path().display()
                );
            }
        }
    }
    assert!(
        mapped_diagnostics > 0,
        "diagnostic mapping needs source witnesses"
    );
    eprintln!("source diagnostic mapping comparisons: {mapped_diagnostics}");
}

/// Guards: Generic contextual content-only tier APIs agree with actual reference tiers
/// Kind: contract
/// Not a type: Fragment origins and semantic context are admitted separately from CHAT validity.
///   ReferenceObservation retains one native invocation's error-free model and producing source
///   CST, and shared ChatCorpus snapshots retain exact immutable fixture bytes. Fourteen context
///   routes must retain exact semantics/locations and actual MOR whitespace policy. For the
///   authored E709 line (a zero index, then a valid relation), the relation fragment API must
///   refuse the first with E709 and parse the second, while the whole-file parse keeps the whole
///   `%gra` tier as its unparsed source rather than a partial graph: which bytes each route
///   reads is the grammar's, not a type's.
/// State: [talkbank-parser-tests-fragment-corpus-state]
/// Concurrency: [talkbank-parser-tests-fragment-corpus-isolation]
#[test]
fn reference_dependent_tier_fragments_preserve_source_models() {
    use talkbank_model::model::DependentTier;

    use talkbank_model::{RuleSelection, TranscriptName};
    use talkbank_parser::generated_views::{AsRawNode, GraDependentTierNode, GraRelationNode};
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("admitted reference corpus");
    let mut compared = 0;
    let context = FragmentSemanticContext::new();
    let mut contextual_variants = std::collections::BTreeSet::new();
    let mut morphology_whitespace_controls = [0; 2];
    for fixture in corpus.fixtures() {
        let file = ReferenceObservation::parse(&parser, fixture.source());
        if file
            .utterances()
            .any(|utterance| utterance.mor_tier().is_some_and(|tier| tier.is_empty()))
        {
            let errors = ErrorCollector::new();
            file.clone()
                .align()
                .validate(
                    RuleSelection::new(),
                    &errors,
                    TranscriptName::for_path(fixture.path()),
                )
                .expect("terminator-only reference requires validation, not just parsing");
            assert!(errors.is_empty(), "{:?}", errors.to_vec());
        }
        for line in file.lines() {
            let Line::Utterance(utterance) = line else {
                continue;
            };
            for entry in &utterance.dependent_tiers {
                let span = entry.location();
                let input = fixture
                    .source()
                    .get(span.span().expect("located").start()..span.span().expect("located").end())
                    .expect("tier source span");
                let errors = ErrorCollector::new();
                let ParseOutcome::Parsed(actual) = ChatParser::parse_dependent_tier(
                    &parser,
                    input,
                    span.span().expect("located").start(),
                    &errors,
                ) else {
                    panic!("tier rejected: {} {input:?}", fixture.path().display());
                };
                assert!(
                    errors.is_empty(),
                    "{}: {:?}",
                    fixture.path().display(),
                    errors.to_vec()
                );
                assert!(
                    actual.semantic_eq(&entry.tier),
                    "tier semantics: {} {input:?}",
                    fixture.path().display()
                );
                assert_eq!(
                    actual.location(),
                    span,
                    "tier coordinates: {}",
                    fixture.path().display()
                );
                let contextual_errors = ErrorCollector::new();
                let contextual = ChatParser::parse_dependent_tier_with_context(
                    &parser,
                    input,
                    span.span().expect("located").start(),
                    &context,
                    &contextual_errors,
                );
                assert_eq!(contextual, ParseOutcome::Parsed(actual));
                assert_eq!(contextual_errors.to_vec(), errors.to_vec());

                let body_span = entry
                    .content_span()
                    .expect("reference tier has content span");
                let body = fixture
                    .source()
                    .get(body_span.start()..body_span.end())
                    .expect("tier content belongs to reference source");
                // Only tier variants with a public content-only entry point
                // participate here; the generic API above covers every variant.
                macro_rules! compare_content {
                    ($variant:ident, $method:ident, $contextual:ident) => {
                        if let DependentTier::$variant(expected) = &entry.tier {
                            let errors = ErrorCollector::new();
                            let ParseOutcome::Parsed(actual) = ChatParser::$method(
                                &parser,
                                body,
                                body_span.start() as usize,
                                &errors,
                            ) else {
                                panic!("content rejected: {} {body:?}", fixture.path().display());
                            };
                            assert!(
                                errors.is_empty(),
                                "{}: {:?}",
                                fixture.path().display(),
                                errors.to_vec()
                            );
                            assert!(
                                actual.semantic_eq(expected),
                                "content semantics: {} {body:?}",
                                fixture.path().display()
                            );
                            let contextual_errors = ErrorCollector::new();
                            let contextual = ChatParser::$contextual(
                                &parser,
                                body,
                                body_span.start() as usize,
                                &context,
                                &contextual_errors,
                            );
                            assert_eq!(
                                contextual,
                                ParseOutcome::Parsed(actual),
                                "context adapter: {} {body:?}",
                                fixture.path().display()
                            );
                            assert_eq!(contextual_errors.to_vec(), errors.to_vec());
                            contextual_variants.insert(stringify!($variant));
                            compared += 1;
                        }
                    };
                }
                compare_content!(Mor, parse_mor_tier, parse_mor_tier_with_context);
                if let DependentTier::Mor(expected) = &entry.tier {
                    // Count an observed tier, never substitute zero for absence.
                    // Existing witnesses require both lexical and terminator-only
                    // tiers, so the public count's zero/nonzero views are exercised.
                    let count = talkbank_model::alignment::helpers::MorItemCount::new(
                        expected.items().len(),
                    );
                    assert_eq!(count.get(), expected.items().len());
                    assert_eq!(count.is_zero(), expected.is_empty());
                    assert_eq!(count.to_string(), expected.items().len().to_string());
                    // mor_contents admits spaces and newline-tab continuations,
                    // not a bare tab inside the tier body.
                    // Derive variants from actual reference bodies, retaining
                    // their words, clitics, features and terminator rather than
                    // fabricating an expected morphology model.
                    for trailing in [" ", "  ", "\n\t"] {
                        let variant = format!("{body}{trailing}");
                        let errors = ErrorCollector::new();
                        let ParseOutcome::Parsed(actual) = ChatParser::parse_mor_tier(
                            &parser,
                            &variant,
                            body_span.start(),
                            &errors,
                        ) else {
                            panic!(
                                "whitespace variant rejected: {} {variant:?}",
                                fixture.path().display()
                            );
                        };
                        assert!(errors.is_empty(), "{variant:?}: {:?}", errors.to_vec());
                        assert!(actual.semantic_eq(expected), "{variant:?}");
                        morphology_whitespace_controls[usize::from(expected.is_empty())] += 1;
                    }
                    for trailing in ["\t", " \t"] {
                        let variant = format!("{body}{trailing}");
                        let errors = ErrorCollector::new();
                        let outcome = ChatParser::parse_mor_tier(
                            &parser,
                            &variant,
                            body_span.start(),
                            &errors,
                        );
                        assert!(matches!(outcome, ParseOutcome::Rejected), "{variant:?}");
                        assert!(!errors.is_empty(), "refusal needs evidence: {variant:?}");
                    }
                }
                compare_content!(Gra, parse_gra_tier, parse_gra_tier_with_context);
                compare_content!(Pho, parse_pho_tier, parse_pho_tier_with_context);
                compare_content!(Sin, parse_sin_tier, parse_sin_tier_with_context);
                compare_content!(Act, parse_act_tier, parse_act_tier_with_context);
                compare_content!(Cod, parse_cod_tier, parse_cod_tier_with_context);
                compare_content!(Com, parse_com_tier, parse_com_tier_with_context);
                compare_content!(Exp, parse_exp_tier, parse_exp_tier_with_context);
                compare_content!(Add, parse_add_tier, parse_add_tier_with_context);
                compare_content!(Gpx, parse_gpx_tier, parse_gpx_tier_with_context);
                compare_content!(Int, parse_int_tier, parse_int_tier_with_context);
                compare_content!(Spa, parse_spa_tier, parse_spa_tier_with_context);
                compare_content!(Sit, parse_sit_tier, parse_sit_tier_with_context);
                compare_content!(Wor, parse_wor_tier, parse_wor_tier_with_context);
            }
        }
    }
    assert!(
        compared > 0,
        "reference corpus must exercise content-only tier APIs"
    );
    assert!(
        morphology_whitespace_controls
            .iter()
            .all(|count| *count > 0),
        "lexical and terminator-only morphology witnesses required"
    );
    assert_eq!(
        contextual_variants.len(),
        14,
        "each public tier context adapter needs a reference witness: {contextual_variants:?}"
    );

    // E709's authored line declares two relations: the zero index is rejected,
    // and the following PUNCT is independently valid. Tier construction must
    // nevertheless reject; the file keeps raw source instead of a partial graph.
    let source = include_str!("../../../../spec/rules/E709/index-zero.cha");
    let parsed = parser
        .parse_source(source)
        .expect("authored E709 native CST");
    let mut native = None;
    let mut observed = [0; 2];
    for node in parsed.root().expect("E709 root").descendants() {
        let node = node.expect("E709 source-bound descendant");
        if let Some(tier) = node.typed::<GraDependentTierNode>() {
            assert!(native.is_none(), "E709 supplies exactly one gra tier");
            native = Some(talkbank_model::Span::new(
                tier.raw_node().start_byte(),
                tier.raw_node().end_byte(),
            ));
        }
        if let Some(relation) = node.typed::<GraRelationNode>() {
            let errors = ErrorCollector::new();
            let outcome = ChatParser::parse_gra_relation(
                &parser,
                relation.text(),
                relation.raw_node().start_byte(),
                &errors,
            );
            match &outcome {
                ParseOutcome::Parsed(_) => {
                    assert!(errors.is_empty(), "{:?}", errors.to_vec());
                    observed[0] += 1;
                }
                ParseOutcome::Rejected => {
                    assert!(errors.to_vec().iter().any(|error| {
                        error.code == talkbank_model::ErrorCode::InvalidGrammarIndex
                    }));
                    observed[1] += 1;
                }
            }
        }
    }
    assert_eq!(
        observed,
        [1, 1],
        "both actual E709 relation outcomes required"
    );
    let span = native.expect("E709 native GRA tier");
    let streaming_errors = ErrorCollector::new();
    let file = parser.parse_chat_file_streaming(source, &streaming_errors);
    assert!(
        file.utterances()
            .all(|utterance| utterance.gra_tier().is_none())
    );
    let raw = file
        .utterances()
        .flat_map(|utterance| &utterance.dependent_tiers)
        .find_map(|entry| {
            let DependentTier::UnparsedGra(raw) = &entry.tier else {
                return None;
            };
            Some(raw)
        })
        .expect("file preserves unparsed GRA");
    assert_eq!(raw.source(), &source[span.start()..span.end()]);
    assert!(
        streaming_errors
            .to_vec()
            .iter()
            .any(|error| error.code == talkbank_model::ErrorCode::InvalidGrammarIndex)
    );
}

/// Guards: Tier fragment APIs refuse following tiers and speech instead of discarding it
/// Kind: boundary
/// Not a type: Fragment origins and semantic context are admitted separately from CHAT validity.
///   ReferenceObservation retains one native invocation's error-free model and producing source
///   CST, and shared ChatCorpus snapshots retain exact immutable fixture bytes. Actual adjacent
///   MOR/GRA and following-turn source ranges must remain rejected through both complete-tier and
///   content-body public calls.
/// State: [talkbank-parser-tests-fragment-corpus-state]
/// Concurrency: [talkbank-parser-tests-fragment-corpus-isolation]
#[test]
fn reference_tier_fragments_refuse_trailing_tiers() {
    let source =
        std::fs::read_to_string(workspace_root().join("corpus/reference/tiers/mor-gra.cha"))
            .expect("canonical adjacent tiers");
    let parser = TreeSitterParser::new().expect("parser");
    let file = talkbank_parser_tests::test_error::strict_parse(parser.parse_chat_file(&source))
        .expect("reference parses");
    let mut checked = 0;
    for utterance in file.utterances() {
        let [first, second, ..] = utterance.dependent_tiers.as_slice() else {
            continue;
        };
        assert!(matches!(
            first.tier,
            talkbank_model::model::DependentTier::Mor(_)
        ));
        let full = source
            .get(
                first.location().span().expect("located").start()
                    ..second.location().span().expect("located").end(),
            )
            .expect("adjacent tier spans");
        let body = source
            .get(
                first.content_span().expect("body").start()
                    ..second.location().span().expect("located").end(),
            )
            .expect("body followed by next tier");
        assert_fragment_rebases(
            std::path::Path::new("mor-gra.cha"),
            full,
            |offset, errors| {
                let outcome = ChatParser::parse_dependent_tier(&parser, full, offset, errors);
                assert!(
                    matches!(outcome, ParseOutcome::Rejected),
                    "generic tier API discarded another tier"
                );
                outcome
            },
        );
        assert_fragment_rebases(
            std::path::Path::new("mor-gra.cha"),
            body,
            |offset, errors| {
                let outcome = ChatParser::parse_mor_tier(&parser, body, offset, errors);
                assert!(
                    matches!(outcome, ParseOutcome::Rejected),
                    "MOR body API discarded another tier"
                );
                outcome
            },
        );
        checked += 1;
    }
    let utterances: Vec<_> = file.utterances().collect();
    for pair in utterances.windows(2) {
        let entry = pair[0].dependent_tiers.last().expect("reference has GRA");
        assert!(matches!(
            entry.tier,
            talkbank_model::model::DependentTier::Gra(_)
        ));
        let end = pair[1].main.location.span().expect("located").end();
        let full = source
            .get(entry.location().span().expect("located").start()..end)
            .expect("tier followed by speech");
        let body = source
            .get(entry.content_span().expect("body").start()..end)
            .expect("body followed by speech");
        assert_fragment_rebases(
            std::path::Path::new("mor-gra.cha"),
            full,
            |offset, errors| {
                let outcome = ChatParser::parse_dependent_tier(&parser, full, offset, errors);
                assert!(
                    matches!(outcome, ParseOutcome::Rejected),
                    "tier API discarded speech"
                );
                outcome
            },
        );
        assert_fragment_rebases(
            std::path::Path::new("mor-gra.cha"),
            body,
            |offset, errors| {
                let outcome = ChatParser::parse_gra_tier(&parser, body, offset, errors);
                assert!(
                    matches!(outcome, ParseOutcome::Rejected),
                    "GRA body API discarded speech"
                );
                outcome
            },
        );
        checked += 1;
    }
    assert!(checked > 0);
}

/// Guards: Timing fragments retain syntactically admitted invalid states at original document spans
/// Kind: contract
/// Not a type: Fragment origins and semantic context are admitted separately from CHAT validity.
///   ReferenceObservation retains one native invocation's error-free model and producing source
///   CST, and shared ChatCorpus snapshots retain exact immutable fixture bytes. E603/E756 TIM
///   payloads are semantic invalidity, so native fragment parsing must preserve their exact
///   retained state and caller-origin coordinates.
/// State: [talkbank-parser-tests-fragment-corpus-state]
/// Concurrency: [talkbank-parser-tests-fragment-corpus-isolation]
#[test]
fn invalid_timing_states_from_specs_rebase_to_document_coordinates() {
    use talkbank_model::model::DependentTier;
    let parser = TreeSitterParser::new().expect("parser");
    for source in [
        include_str!("../../../../spec/rules/E603/free-text.cha"),
        include_str!("../../../../spec/rules/E756/empty-tim.cha"),
    ] {
        // These fixtures are invalid at validation, not at parsing. The
        // recovery model must preserve their declared timing state and location.
        let file = talkbank_parser_tests::test_error::strict_parse(parser.parse_chat_file(source))
            .expect("timing spec is syntactically parseable");
        let mut compared = 0;
        for line in file.lines() {
            let Line::Utterance(utterance) = line else {
                continue;
            };
            for entry in &utterance.dependent_tiers {
                let DependentTier::Tim(expected) = &entry.tier else {
                    continue;
                };
                let span = entry.location();
                let input = source
                    .get(span.span().expect("located").start()..span.span().expect("located").end())
                    .expect("tim source span");
                let errors = ErrorCollector::new();
                let ParseOutcome::Parsed(DependentTier::Tim(actual)) =
                    ChatParser::parse_dependent_tier(
                        &parser,
                        input,
                        span.span().expect("located").start(),
                        &errors,
                    )
                else {
                    panic!("timing state must survive fragment parsing");
                };
                assert!(errors.is_empty(), "{:?}", errors.to_vec());
                assert_eq!(&actual, expected, "timing state and document coordinates");
                compared += 1;
            }
        }
        assert!(compared > 0, "timing spec must exercise a timing tier");
    }
}

/// Guards: MOR GRA and PHO item fragments preserve source semantics and ordered feature views
/// Kind: contract
/// Not a type: Fragment origins and semantic context are admitted separately from CHAT validity.
///   ReferenceObservation retains one native invocation's error-free model and producing source
///   CST, and shared ChatCorpus snapshots retain exact immutable fixture bytes. The consuming
///   native-item cursor must account for every source item once while real standalone/contextual
///   calls preserve post-clitics, groups and feature order.
/// State: [talkbank-parser-tests-fragment-corpus-state]
/// Concurrency: [talkbank-parser-tests-fragment-corpus-isolation]
#[test]
fn reference_dependent_items_roundtrip_through_fragment_apis() {
    use talkbank_model::model::{DependentTier, PhoItem};
    use talkbank_parser::generated_views::{AsRawNode, GraRelationNode, MorWordNode, PhoWordsNode};
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Kind {
        Mor,
        Gra,
        Pho,
    }

    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("admitted reference corpus");
    let mut counts = [0; 3];
    let mut morphology_feature_shapes = [false; 2];
    for fixture in corpus.fixtures() {
        let file = ReferenceObservation::parse(&parser, fixture.source());
        let parsed_source = &file.source;
        let mut ranges = Vec::new();
        for node in parsed_source
            .root()
            .expect("source-bound reference root")
            .descendants()
        {
            let node = node.expect("source-bound reference descendant");
            let item = node
                .typed::<MorWordNode>()
                .map(|node| (Kind::Mor, node.raw_node().byte_range()))
                .or_else(|| {
                    node.typed::<GraRelationNode>()
                        .map(|node| (Kind::Gra, node.raw_node().byte_range()))
                })
                .or_else(|| {
                    node.typed::<PhoWordsNode>()
                        .map(|node| (Kind::Pho, node.raw_node().byte_range()))
                });
            if let Some(item) = item {
                ranges.push(item);
            }
        }
        ranges.sort_by_key(|(_, range)| range.start);
        let mut sources = ranges.into_iter().peekable();
        let context = FragmentSemanticContext::new();
        for line in file.lines() {
            let Line::Utterance(utterance) = line else {
                continue;
            };
            for entry in &utterance.dependent_tiers {
                let tier_span = entry.location().span().expect("located source tier");
                let kind = if let DependentTier::Mor(_) = &entry.tier {
                    Kind::Mor
                } else if let DependentTier::Gra(_) = &entry.tier {
                    Kind::Gra
                } else if let DependentTier::Pho(_) = &entry.tier {
                    Kind::Pho
                } else {
                    // PhoWordsNode is shared by model and actual IPA tiers.
                    // Consume nodes owned by an unselected tier explicitly.
                    while sources
                        .peek()
                        .is_some_and(|(_, range)| range.start < tier_span.end())
                    {
                        let (_, range) = sources.next().expect("peeked native item");
                        assert!(
                            range.start >= tier_span.start() && range.end <= tier_span.end(),
                            "unselected native items retain their actual tier owner"
                        );
                    }
                    continue;
                };
                macro_rules! compare_item {
                    ($expected:expr, $sources:ident, $method:ident, $contextual:ident, $counter:expr) => {{
                        let expected = $expected;
                        let (native_kind, range) =
                            $sources.next().expect("each AST item has a CST witness");
                        assert!(native_kind == kind, "native and model item kinds agree");
                        assert!(
                            range.start >= tier_span.start() && range.end <= tier_span.end(),
                            "{}: {kind:?} tier {tier_span:?}, native {native_kind:?} range {range:?}", fixture.path().display()
                        );
                        let input = fixture
                            .source()
                            .get(range.clone())
                            .expect("item source span");
                        for offset in [0, range.start, range.start + 17] {
                            let errors = ErrorCollector::new();
                            let ParseOutcome::Parsed(actual) =
                                ChatParser::$method(&parser, input, offset, &errors)
                            else {
                                panic!("item rejected: {} {input:?}", fixture.path().display());
                            };
                            assert!(
                                errors.is_empty(),
                                "{} {input:?}: {:?}",
                                fixture.path().display(),
                                errors.to_vec()
                            );
                            assert!(
                                actual.semantic_eq(expected),
                                "item semantics: {} {input:?}",
                                fixture.path().display()
                            );
                            let contextual_errors = ErrorCollector::new();
                            let ParseOutcome::Parsed(contextual) = ChatParser::$contextual(
                                &parser,
                                input,
                                offset,
                                &context,
                                &contextual_errors,
                            ) else {
                                panic!(
                                    "contextual item rejected: {} {input:?}",
                                    fixture.path().display()
                                );
                            };
                            assert!(
                                contextual_errors.is_empty(),
                                "{:?}",
                                contextual_errors.to_vec()
                            );
                            assert_eq!(contextual, actual, "empty-context item contract");
                        }
                        counts[$counter] += 1;
                    }};
                }
                if let DependentTier::Mor(tier) = &entry.tier {
                    for item in tier.items() {
                        for word in std::iter::once(&item.main).chain(item.post_clitics.iter()) {
                            // Consumers can keep POS and analysis separate without
                            // serializing and then reparsing the whole morphology word.
                            assert_eq!(
                                format!("{}|{}", word.pos, word.analysis()),
                                word.to_chat_string(),
                                "typed analysis view retains lemma and every feature",
                            );
                            morphology_feature_shapes[usize::from(!word.features.is_empty())] =
                                true;
                            compare_item!(
                                word,
                                sources,
                                parse_mor_word,
                                parse_mor_word_with_context,
                                0
                            );
                        }
                    }
                } else if let DependentTier::Gra(tier) = &entry.tier {
                    for relation in tier.relations() {
                        compare_item!(
                            relation,
                            sources,
                            parse_gra_relation,
                            parse_gra_relation_with_context,
                            1
                        );
                    }
                } else if let DependentTier::Pho(tier) = &entry.tier {
                    for item in tier.items.iter() {
                        match item {
                            PhoItem::Word(word) => {
                                compare_item!(
                                    word,
                                    sources,
                                    parse_pho_word,
                                    parse_pho_word_with_context,
                                    2
                                );
                            }
                            PhoItem::Group(words) => {
                                for word in words.words().iter() {
                                    compare_item!(
                                        word,
                                        sources,
                                        parse_pho_word,
                                        parse_pho_word_with_context,
                                        2
                                    );
                                }
                            }
                        }
                    }
                }
                // Other dependent-tier kinds have no item API in this test;
                // their complete tiers are exercised above.
                assert!(
                    sources
                        .peek()
                        .is_none_or(|(_, range)| range.start >= tier_span.end()),
                    "{}: every CST item in this tier must be compared",
                    fixture.path().display()
                );
            }
        }
        assert!(
            sources.next().is_none(),
            "every native item belongs to an observed tier"
        );
    }
    assert!(
        counts.iter().all(|count| *count > 0),
        "each item API needs corpus witnesses: {counts:?}"
    );
    assert_eq!(
        morphology_feature_shapes, [true; 2],
        "bare and featured source words required",
    );
}

/// A word projection must not silently discard another item or a post-clitic.
/// Guards: A morphology word fragment refuses post-clitics and multiple whole items
/// Kind: boundary
/// Not a type: Fragment origins and semantic context are admitted separately from CHAT validity.
///   ReferenceObservation retains one native invocation's error-free model and producing source
///   CST, and shared ChatCorpus snapshots retain exact immutable fixture bytes. The actual mor-gra
///   reference ranges must reject with one InvalidWordFormat instead of dropping a post-clitic or
///   later word.
/// State: [talkbank-parser-tests-fragment-corpus-state]
/// Concurrency: [talkbank-parser-tests-fragment-corpus-isolation]
#[test]
fn reference_mor_word_fragments_refuse_lossy_projection() {
    use talkbank_parser::generated_views::MorContentNode;
    let source =
        std::fs::read_to_string(workspace_root().join("corpus/reference/tiers/mor-gra.cha"))
            .expect("canonical morphology control");
    let parser = TreeSitterParser::new().expect("parser");
    let parsed = parser.parse_source(&source).expect("reference tree");
    let mut ranges = Vec::new();
    for node in parsed.root().expect("source-bound root").descendants() {
        let node = node.expect("readable descendant");
        if node.typed::<MorContentNode>().is_some() {
            ranges.push(talkbank_parser::generated_views::AsRawNode::raw_node(&node).byte_range());
        }
    }
    ranges.sort_by_key(|range| range.start);
    assert!(
        ranges.len() >= 3,
        "reference has a clitic item and following words"
    );
    for range in [ranges[0].clone(), ranges[1].start..ranges[2].end] {
        let input = source.get(range).expect("CST-owned source slice");
        assert_fragment_rebases(
            std::path::Path::new("mor-gra.cha"),
            input,
            |offset, errors| {
                let outcome = ChatParser::parse_mor_word(&parser, input, offset, errors);
                assert!(
                    matches!(outcome, ParseOutcome::Rejected),
                    "lossy word projection accepted {input:?}"
                );
                let diagnostics = errors.to_vec();
                assert_eq!(diagnostics.len(), 1);
                assert_eq!(
                    diagnostics[0].code,
                    talkbank_model::ErrorCode::InvalidWordFormat
                );
                outcome
            },
        );
    }
}

/// Guards: Duplicate End recovery retains the document and locates the extra header
/// Kind: contract
/// Not a type: Fragment origins and semantic context are admitted separately from CHAT validity.
///   ReferenceObservation retains one native invocation's error-free model and producing source
///   CST, and shared ChatCorpus snapshots retain exact immutable fixture bytes. The E501 duplicate
///   header must emit exactly one UnparsableContent spanning @End under both newline forms and two
///   caller origins.
/// State: [talkbank-parser-tests-fragment-corpus-state]
/// Concurrency: [talkbank-parser-tests-fragment-corpus-isolation]
#[test]
fn duplicate_end_spec_keeps_its_diagnostic_with_or_without_final_newline() {
    let parser = TreeSitterParser::new().expect("parser");
    let fixture = include_str!("../../../../spec/rules/E501/second-end.cha");
    for source in [fixture, fixture.trim_end_matches('\n')] {
        for offset in [0, 17] {
            let errors = ErrorCollector::new();
            let ParseOutcome::Parsed(file) =
                ChatParser::parse_chat_file(&parser, source, offset, &errors)
            else {
                panic!("duplicate End still retains the document");
            };
            assert_eq!(file.utterances().count(), 1);
            let diagnostics = errors.to_vec();
            assert!(
                diagnostics.iter().any(|diagnostic| {
                    diagnostic.code == talkbank_model::ErrorCode::DuplicateHeader
                }),
                "duplicate End is diagnosed: {diagnostics:?}"
            );
            assert_eq!(
                diagnostics
                    .iter()
                    .find(|diagnostic| {
                        diagnostic.code == talkbank_model::ErrorCode::DuplicateHeader
                    })
                    .and_then(|diagnostic| diagnostic.location.span())
                    .map(|span| source
                        .get((span.start() - offset)..(span.end() - offset))
                        .map(|text| text.trim_end_matches('\n'))),
                Some(Some("@End"))
            );
        }
    }
}

/// Guards: Single relation participant and phone APIs reject multi-item grouped and empty ranges
/// Kind: boundary
/// Not a type: Fragment origins and semantic context are admitted separately from CHAT validity.
///   ReferenceObservation retains one native invocation's error-free model and producing source
///   CST, and shared ChatCorpus snapshots retain exact immutable fixture bytes. Real source ranges
///   must preserve accepted/rejected ParseOutcome adapter behavior and exact empty insertion
///   locations without partial models.
/// State: [talkbank-parser-tests-fragment-corpus-state]
/// Concurrency: [talkbank-parser-tests-fragment-corpus-isolation]
#[test]
fn reference_single_item_fragments_refuse_extra_input() {
    use talkbank_parser::generated_views::{
        AsRawNode as _, GraRelationNode, ParticipantNode, PhoGroupNode, PhoWordNode, pho_group,
    };
    enum Kind {
        Relation,
        Participant,
        Phone,
    }
    let parser = TreeSitterParser::new().expect("parser");
    for (fixture, kind) in [
        ("mor-gra.cha", Kind::Relation),
        ("mor-gra.cha", Kind::Participant),
        ("pho-groupings.cha", Kind::Phone),
    ] {
        let source = std::fs::read_to_string(
            workspace_root()
                .join("corpus/reference/tiers")
                .join(fixture),
        )
        .expect("canonical item source");
        let parsed = parser.parse_source(&source).expect("reference tree");
        let mut ranges = Vec::new();
        let mut group_ranges = Vec::new();
        for node in parsed.root().expect("source-bound root").descendants() {
            let node = node.expect("readable descendant");
            let selected = match kind {
                Kind::Relation => node.typed::<GraRelationNode>().is_some(),
                Kind::Participant => node.typed::<ParticipantNode>().is_some(),
                Kind::Phone => node.typed::<PhoWordNode>().is_some(),
            };
            if selected {
                ranges.push(
                    talkbank_parser::generated_views::AsRawNode::raw_node(&node).byte_range(),
                );
            }
            if matches!(kind, Kind::Phone)
                && let Some(group) = node.typed::<PhoGroupNode>()
            {
                let mut cursor = group.raw_node().walk();
                let view = pho_group::SourceView::of(group, &mut cursor).expect("group placement");
                if let pho_group::Choice0::Alternative1(group) = view.body()
                    && matches!(
                        group.pho_begin_group(),
                        talkbank_parser::generated_views::SourceMember::Present(_)
                    )
                {
                    group_ranges.push(
                        talkbank_parser::generated_views::AsRawNode::raw_node(&node).byte_range(),
                    );
                }
            }
        }
        ranges.sort_by_key(|range| range.start);
        assert!(ranges.len() >= 2);
        if matches!(kind, Kind::Relation) {
            let errors = ErrorCollector::new();
            let input = source
                .get(ranges[0].clone())
                .expect("single relation source");
            let ParseOutcome::Parsed(tier) = ChatParser::parse_gra_tier(&parser, input, 0, &errors)
            else {
                panic!("one relation is already a complete GRA tier body");
            };
            assert_eq!(tier.relations().len(), 1);
            assert!(errors.is_empty());

            // API adapters must preserve an actual parser refusal and its separately
            // streamed diagnostics, not turn it into a successful partial relation.
            let accepted = ChatParser::parse_gra_relation(&parser, input, 0, &errors);
            let refused_errors = ErrorCollector::new();
            let refused = ChatParser::parse_gra_relation(
                &parser,
                source
                    .get(ranges[0].start..ranges[1].end)
                    .expect("two relations"),
                0,
                &refused_errors,
            );
            assert!(accepted.is_some());
            assert!(refused.is_rejected());
            assert!(!refused_errors.is_empty());
            for outcome in [&accepted, &refused] {
                let optional: Option<_> = outcome.clone().into();
                let restored = ParseOutcome::from(optional);
                assert!(restored.semantic_eq(outcome));
                assert_eq!(outcome.as_ref().is_some(), outcome.is_parsed());
                assert_eq!(outcome.as_ref().is_none(), outcome.is_rejected());
                let eager = outcome.clone().ok_or("no complete relation");
                let mut calls = 0;
                let lazy = outcome.clone().ok_or_else(|| {
                    calls += 1;
                    "no complete relation"
                });
                assert_eq!(eager, lazy);
                assert_eq!(calls, usize::from(outcome.is_rejected()));
            }
            assert!(!accepted.semantic_eq(&refused));
            assert!(!refused.semantic_eq(&accepted));
            for left in [&accepted, &refused] {
                for right in [&accepted, &refused] {
                    let paired = left.clone().zip(right.clone());
                    assert_eq!(paired.is_parsed(), left.is_parsed() && right.is_parsed());
                    if let ParseOutcome::Parsed((left, right)) = paired {
                        assert!(left.semantic_eq(&right));
                        assert!(left.semantic_eq(&tier.relations()[0]));
                    }
                }
            }
            assert!(
                !refused_errors.is_empty(),
                "adapters cannot consume the diagnostic sink"
            );
        }
        let cases = std::iter::once(ranges[0].start..ranges[1].end).chain(group_ranges);
        for range in cases {
            let input = source
                .get(range)
                .expect("CST-derived multi-item or empty slice");
            assert_fragment_rebases(std::path::Path::new(fixture), input, |offset, errors| {
                let admitted = match kind {
                    Kind::Relation => {
                        ChatParser::parse_gra_relation(&parser, input, offset, errors).is_parsed()
                    }
                    Kind::Participant => {
                        ChatParser::parse_participant_entry(&parser, input, offset, errors)
                            .is_parsed()
                    }
                    Kind::Phone => {
                        ChatParser::parse_pho_word(&parser, input, offset, errors).is_parsed()
                    }
                };
                assert!(!admitted, "single-item API silently accepted {input:?}");
                ParseOutcome::<talkbank_model::Span>::Rejected
            });
        }
        // Empty input has a real insertion point, not an unlocated DUMMY span.
        // The generic comparison helper cannot distinguish those at offset zero.
        for offset in [0, 17] {
            let errors = ErrorCollector::new();
            let admitted = match kind {
                Kind::Relation => {
                    ChatParser::parse_gra_relation(&parser, "", offset, &errors).is_parsed()
                }
                Kind::Participant => {
                    ChatParser::parse_participant_entry(&parser, "", offset, &errors).is_parsed()
                }
                Kind::Phone => ChatParser::parse_pho_word(&parser, "", offset, &errors).is_parsed(),
            };
            assert!(!admitted, "empty single-item input cannot produce a model");
            assert!(!errors.is_empty());
            for error in errors.into_vec() {
                assert_eq!(
                    error.location.span().expect("located diagnostic"),
                    talkbank_model::Span::new(offset, offset)
                );
            }
        }
    }
}

/// Guards: Contextual header main-tier and utterance fragments preserve full reference payloads
/// Kind: contract
/// Not a type: Fragment origins and semantic context are admitted separately from CHAT validity.
///   ReferenceObservation retains one native invocation's error-free model and producing source
///   CST, and shared ChatCorpus snapshots retain exact immutable fixture bytes. Actual file option
///   flags and original header/tier ranges must yield identical model content and source
///   coordinates through each contextual route.
/// State: [talkbank-parser-tests-fragment-corpus-state]
/// Concurrency: [talkbank-parser-tests-fragment-corpus-isolation]
#[test]
fn tier_and_header_fragments_preserve_reference_models_with_file_context() {
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::reference().expect("admitted reference corpus");
    let mut compared = 0;
    for fixture in corpus.fixtures() {
        let file = talkbank_parser_tests::test_error::strict_parse(
            parser.parse_chat_file(fixture.source()),
        )
        .expect("reference parses cleanly");
        let flags = file
            .headers()
            .filter_map(|header| {
                let Header::Options { options } = header else {
                    return None;
                };
                Some(options.iter())
            })
            .flatten();
        let context = FragmentSemanticContext::from_flags(flags);
        for line in file.lines() {
            let utterance = match line {
                Line::Record(record) => panic!("a test fixture holds a file record: {record:?}"),
                Line::Unreadable(line) => {
                    panic!(
                        "a test fixture holds an unreadable line: {:?}",
                        line.bytes()
                    )
                }
                Line::Header(header) => {
                    let span = header.location();
                    let input = fixture
                        .source()
                        .get(
                            span.span().expect("located").start()
                                ..span.span().expect("located").end(),
                        )
                        .expect("parsed header span belongs to fixture");
                    let errors = ErrorCollector::new();
                    let parsed = ChatParser::parse_header_with_context(
                        &parser,
                        input,
                        span.span().expect("located").start(),
                        &context,
                        &errors,
                    );
                    assert!(
                        errors.is_empty(),
                        "header {}: {:?}",
                        fixture.path().display(),
                        errors.to_vec()
                    );
                    let ParseOutcome::Parsed(actual) = parsed else {
                        panic!("header rejected: {}", fixture.path().display());
                    };
                    assert_eq!(
                        &actual,
                        header.as_ref(),
                        "header: {}",
                        fixture.path().display()
                    );
                    if let Header::ID(expected) = header.as_ref() {
                        let errors = ErrorCollector::new();
                        let ParseOutcome::Parsed(actual) = ChatParser::parse_id_header_with_context(
                            &parser,
                            input,
                            span.span().expect("located").start(),
                            &context,
                            &errors,
                        ) else {
                            panic!("ID header rejected: {}", fixture.path().display());
                        };
                        assert!(
                            errors.is_empty(),
                            "ID {}: {:?}",
                            fixture.path().display(),
                            errors.to_vec()
                        );
                        assert!(
                            actual.semantic_eq(expected),
                            "ID header: {}",
                            fixture.path().display()
                        );
                    }
                    continue;
                }
                Line::Utterance(utterance) => utterance,
            };
            let main = &utterance.main;
            let input = fixture
                .source()
                .get(
                    main.location.span().expect("located").start() as usize
                        ..main.location.span().expect("located").end() as usize,
                )
                .expect("parsed main-tier span belongs to fixture");
            let errors = ErrorCollector::new();
            let parsed = ChatParser::parse_main_tier_with_context(
                &parser,
                input,
                main.location.span().expect("located").start() as usize,
                &context,
                &errors,
            );
            assert!(
                errors.is_empty(),
                "{}: {:?}",
                fixture.path().display(),
                errors.to_vec()
            );
            let ParseOutcome::Parsed(actual) = parsed else {
                panic!("main tier rejected: {}", fixture.path().display());
            };
            assert_eq!(&actual, main, "main tier: {}", fixture.path().display());
            // File-level headers are exercised above. The utterance fragment
            // comes from the original tier spans, never serialized CHAT.
            assert!(
                utterance.preceding_headers.is_empty(),
                "attached headers need their own source range: {}",
                fixture.path().display()
            );
            let end = utterance
                .dependent_tiers
                .last()
                .map_or(main.location.span().expect("located").end(), |entry| {
                    entry.location().span().expect("located").end()
                });
            let utterance_source = fixture
                .source()
                .get(main.location.span().expect("located").start() as usize..end as usize)
                .expect("parsed utterance tiers belong to fixture");
            let errors = ErrorCollector::new();
            let parsed = ChatParser::parse_utterance_with_context(
                &parser,
                utterance_source,
                main.location.span().expect("located").start() as usize,
                &context,
                &errors,
            );
            assert!(
                errors.is_empty(),
                "utterance {}: {:?}",
                fixture.path().display(),
                errors.to_vec()
            );
            let ParseOutcome::Parsed(actual) = parsed else {
                panic!("utterance rejected: {}", fixture.path().display());
            };
            assert!(
                actual.semantic_eq(utterance.as_ref()),
                "utterance: {}",
                fixture.path().display()
            );
            compared += 1;
        }
    }
    assert!(compared > 0, "reference population must contain main tiers");
}

/// Every public fragment method refuses an origin no document can hold,
/// before parsing and through the caller's sink: one ParseFailed per call,
/// nothing parsed. The admission is one owner (`FragmentSource::admit`), but
/// each method carries its own refusal arm after it, and the population had
/// reached none of them (capture 219, `crates/talkbank-parser/src/api`).
/// Guards: Every public fragment route refuses usize maximum before producing a model
/// Kind: boundary
/// Not a type: Fragment origins and semantic context are admitted separately from CHAT validity.
///   ReferenceObservation retains one native invocation's error-free model and producing source
///   CST, and shared ChatCorpus snapshots retain exact immutable fixture bytes. Twenty-five
///   independently wired raw entry points must invoke common origin admission and emit exactly one
///   ParseFailed for an impossible supplied origin.
/// State: [talkbank-parser-tests-fragment-corpus-state]
/// Concurrency: [talkbank-parser-tests-fragment-corpus-isolation]
#[test]
fn every_fragment_method_refuses_an_unrepresentable_origin() {
    let parser = TreeSitterParser::new().expect("parser");
    type Call = fn(&TreeSitterParser, usize, &ErrorCollector) -> bool;
    let calls: [(&str, Call); 24] = [
        ("chat_file", |p, o, e| {
            ChatParser::parse_chat_file(p, "@UTF8\n@Begin\n@End\n", o, e).is_rejected()
        }),
        ("header", |p, o, e| {
            ChatParser::parse_header(p, "@Comment:\tx", o, e).is_rejected()
        }),
        ("id_header", |p, o, e| {
            ChatParser::parse_id_header(p, "eng|corpus|CHI|||||Target_Child|||", o, e).is_rejected()
        }),
        ("participant_entry", |p, o, e| {
            ChatParser::parse_participant_entry(p, "CHI Target_Child", o, e).is_rejected()
        }),
        ("utterance", |p, o, e| {
            ChatParser::parse_utterance(p, "*CHI:\thello .\n", o, e).is_rejected()
        }),
        ("main_tier", |p, o, e| {
            ChatParser::parse_main_tier(p, "*CHI:\thello .", o, e).is_rejected()
        }),
        ("word", |p, o, e| {
            ChatParser::parse_word(p, "hello", o, e).is_rejected()
        }),
        ("mor_tier", |p, o, e| {
            ChatParser::parse_mor_tier(p, "n|hello .", o, e).is_rejected()
        }),
        ("mor_word", |p, o, e| {
            ChatParser::parse_mor_word(p, "n|hello", o, e).is_rejected()
        }),
        ("gra_tier", |p, o, e| {
            ChatParser::parse_gra_tier(p, "1|0|ROOT", o, e).is_rejected()
        }),
        ("gra_relation", |p, o, e| {
            ChatParser::parse_gra_relation(p, "1|0|ROOT", o, e).is_rejected()
        }),
        ("pho_tier", |p, o, e| {
            ChatParser::parse_pho_tier(p, "h\u{25b}lo", o, e).is_rejected()
        }),
        ("pho_word", |p, o, e| {
            ChatParser::parse_pho_word(p, "h\u{25b}lo", o, e).is_rejected()
        }),
        ("sin_tier", |p, o, e| {
            ChatParser::parse_sin_tier(p, "x", o, e).is_rejected()
        }),
        ("act_tier", |p, o, e| {
            ChatParser::parse_act_tier(p, "x", o, e).is_rejected()
        }),
        ("cod_tier", |p, o, e| {
            ChatParser::parse_cod_tier(p, "x", o, e).is_rejected()
        }),
        ("com_tier", |p, o, e| {
            ChatParser::parse_com_tier(p, "x", o, e).is_rejected()
        }),
        ("exp_tier", |p, o, e| {
            ChatParser::parse_exp_tier(p, "x", o, e).is_rejected()
        }),
        ("add_tier", |p, o, e| {
            ChatParser::parse_add_tier(p, "x", o, e).is_rejected()
        }),
        ("gpx_tier", |p, o, e| {
            ChatParser::parse_gpx_tier(p, "x", o, e).is_rejected()
        }),
        ("int_tier", |p, o, e| {
            ChatParser::parse_int_tier(p, "x", o, e).is_rejected()
        }),
        ("spa_tier", |p, o, e| {
            ChatParser::parse_spa_tier(p, "x", o, e).is_rejected()
        }),
        ("sit_tier", |p, o, e| {
            ChatParser::parse_sit_tier(p, "x", o, e).is_rejected()
        }),
        ("wor_tier", |p, o, e| {
            ChatParser::parse_wor_tier(p, "hello .", o, e).is_rejected()
        }),
    ];
    for (name, call) in calls {
        let errors = ErrorCollector::new();
        assert!(
            call(&parser, usize::MAX, &errors),
            "{name}: an origin of usize::MAX must be refused"
        );
        let codes: Vec<_> = errors.into_vec().into_iter().map(|e| e.code).collect();
        assert_eq!(
            codes,
            vec![talkbank_model::ErrorCode::ParseFailed],
            "{name}: exactly one ParseFailed from the admission"
        );
    }
    let errors = ErrorCollector::new();
    assert!(
        ChatParser::parse_dependent_tier(&parser, "%com:\tx", usize::MAX, &errors).is_rejected(),
        "dependent_tier: an origin of usize::MAX must be refused"
    );
    assert_eq!(
        errors
            .into_vec()
            .into_iter()
            .map(|e| e.code)
            .collect::<Vec<_>>(),
        vec![talkbank_model::ErrorCode::ParseFailed]
    );
}
