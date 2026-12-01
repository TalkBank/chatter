//! Source geometry, wire trust and coordinate boundaries for both real producers.
//! Variants are derived from the authored combination reference, not model text.

use talkbank_model::model::DependentTierEntry;
use talkbank_model::model::dependent_tier::DependentTierContentSpan;
use talkbank_model::{
    ChatParser, CompletedDiagnostics, ErrorCollector, LenientChatFile, ParseOutcome, SemanticEq,
    Span,
};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_re2c::Re2cParser;

const CONTROL: &str = include_str!("../../../../corpus/reference/tiers/mor-gra-combinations.cha");

fn parse(parser: &impl ChatParser, source: &str, offset: usize) -> LenientChatFile {
    let errors = ErrorCollector::new();
    let ParseOutcome::Parsed(file) = ChatParser::parse_chat_file(parser, source, offset, &errors)
    else {
        panic!("reference-derived document rejected: {:?}", errors.to_vec());
    };
    CompletedDiagnostics::admit(errors.into_vec()).expect("source producer completed");
    file
}

fn verify(parser: &impl ChatParser, backend: &str) -> Vec<String> {
    let mut failures = Vec::new();
    let variants = [
        (CONTROL.to_owned(), "middle naïve", "after résumé"),
        (
            CONTROL.replace("middle naïve", "middle naïve\n\tcontinued résumé  "),
            "middle naïve\n\tcontinued résumé  ",
            "after résumé",
        ),
        (
            CONTROL.replace("%com:\tmiddle naïve", "%com:\t  middle naïve"),
            "middle naïve",
            "after résumé",
        ),
        (CONTROL.replace("after résumé", ""), "middle naïve", ""),
        (
            CONTROL.replace("%com:\tbefore café", "%wor:\tstart .\n%com:\tbefore café"),
            "middle naïve",
            "after résumé",
        ),
        (
            CONTROL.replace("%com:\tmiddle naïve", "%xlonglabel:\tmiddle naïve"),
            "middle naïve",
            "after résumé",
        ),
    ];
    for (variant, (source, middle, last)) in variants.into_iter().enumerate() {
        for ending in ["\n", "\r\n", "\r"] {
            let label = format!("{backend} / variant {variant} / {ending:?}");
            let source = source.replace('\n', ending);
            let middle = middle.replace('\n', ending);
            let local = parse(parser, &source, 0);
            let shifted = parse(parser, &source, 23);
            let translated = talkbank_parser_tests::span_offset::shifted(local.clone(), 0, 23);
            if translated != shifted {
                failures.push(format!("{label}: whole-file forward rebase"));
            }
            let translated = talkbank_parser_tests::span_offset::shifted(translated, 23, -23);
            if translated != local {
                failures.push(format!("{label}: whole-file inverse rebase"));
            }
            let mut seen = 0;
            for (turn_index, turn) in local.utterances().enumerate() {
                for entry in &turn.dependent_tiers {
                    let Some(span) = entry.content_span() else {
                        failures.push(format!("{label}: unknown {} body", entry.kind()));
                        continue;
                    };
                    let Some(body) = source.get(span.start()..span.end()) else {
                        failures.push(format!("{label}: out-of-source {} body", entry.kind()));
                        continue;
                    };
                    match entry.kind() {
                        "com" | "xlonglabel" => {
                            let expected = match turn_index {
                                0 => "before café",
                                1 => &middle,
                                2 => last,
                                _ => panic!("unexpected turn"),
                            };
                            if body != expected {
                                failures.push(format!(
                                    "{label}: {} body {body:?}, expected {expected:?}",
                                    entry.kind()
                                ));
                            }
                            seen += 1;
                        }
                        "wor" => {
                            if body != "start ." {
                                failures.push(format!("{label}: nested word-tier body {body:?}"));
                            }
                        }
                        "mor" | "gra" => {
                            if body.ends_with(['\r', '\n']) || body.starts_with('%') {
                                failures
                                    .push(format!("{label}: included {} boundary", entry.kind()));
                            }
                        }
                        kind => panic!("unexpected selected tier {kind}"),
                    }
                }
            }
            if seen != 3 {
                failures.push(format!("{label}: retained {seen}/3 comment sentinels"));
            }
        }
    }
    failures
}

/// A missing final newline and @End is malformed input, not a requirement
/// that the native backends recover an identical last tier. Geometry is checked
/// only for a tier actually emitted; re2c's retained EOF tier must end at EOF.
fn verify_eof() {
    let canonical = TreeSitterParser::new().expect("grammar");
    let independent = Re2cParser::new();
    let source = CONTROL.trim_end_matches("@End\n").trim_end_matches('\n');
    for ending in ["\n", "\r\n", "\r"] {
        let source = source.replace('\n', ending);
        let errors = ErrorCollector::new();
        let (native, original) = canonical.parse_chat_file_with_source(&source, &errors);
        let original = original.expect("native source owner");
        let completed =
            CompletedDiagnostics::admit(errors.into_vec()).expect("EOF producer completed");
        assert!(
            original.root_node().node().has_error(),
            "actual native recovery evidence"
        );
        assert!(
            !completed.diagnostics().is_empty(),
            "unterminated input must have diagnostics"
        );
        // Native document recovery can omit the whole unterminated final
        // utterance. Do not demand a made-up last main or body to match re2c.
        for entry in native.utterances().flat_map(|turn| &turn.dependent_tiers) {
            if let Some(span) = entry.content_span() {
                let body = source
                    .get(span.start()..span.end())
                    .expect("emitted caller geometry");
                if span.end() == source.len() {
                    assert_eq!(body, "after résumé", "a retained EOF body loses no byte");
                }
            }
        }
        let retained = parse(&independent, &source, 0);
        let last = retained.utterances().nth(2).expect("last main");
        let entry = last
            .dependent_tiers
            .iter()
            .find(|entry| entry.kind() == "com")
            .expect("lexer-owned EOF tier");
        let span = entry.content_span().expect("known EOF range");
        assert_eq!(span.end(), source.len());
        assert_eq!(&source[span.start()..span.end()], "after résumé");
    }
}

/// Surviving boundary category: native runtime ranges and original source bytes.
/// Guards: Dependent bodies retain exact native bytes through coordinate shifts
/// Kind: contract
/// Not a type: DependentTierContentSpan admits ordered contained geometry before attaching
///   provenance. Imports and payload construction cannot issue producer ranges. The EOF control
///   keeps the actual CST with its lowered model and completed findings. Actual UTF-8 comments,
///   continuation lines, alternate endings, EOF recovery and offsets must agree with their emitted
///   geometry.
/// State: none
/// Concurrency: none
#[test]
fn dependent_content_ranges_follow_both_native_producers_and_rebase() {
    let mut failures = verify(&TreeSitterParser::new().expect("grammar"), "tree-sitter");
    failures.extend(verify(&Re2cParser::new(), "re2c"));
    assert!(
        failures.is_empty(),
        "complete body-range failure inventory:\n{}",
        failures.join("\n")
    );
    verify_eof();
}

/// Surviving wire category: provenance is absent even if a payload retains spans.
/// Guards: Imported dependent entries cannot restore native range authority
/// Kind: wire
/// Not a type: DependentTierContentSpan admits ordered contained geometry before attaching
///   provenance. Imports and payload construction cannot issue producer ranges. The EOF control
///   keeps the actual CST with its lowered model and completed findings. Concrete serde payloads
///   and forged source_content fields must leave producer evidence absent while preserving semantic
///   tier content.
/// State: none
/// Concurrency: none
#[test]
fn dependent_content_ranges_do_not_cross_construction_or_wire_boundaries() {
    for file in [
        parse(&TreeSitterParser::new().expect("grammar"), CONTROL, 0),
        parse(&Re2cParser::new(), CONTROL, 0),
    ] {
        for entry in file.utterances().flat_map(|turn| &turn.dependent_tiers) {
            assert!(entry.content_span().is_some());
            let encoded = serde_json::to_value(entry).expect("entry wire");
            assert_eq!(
                encoded,
                serde_json::to_value(&entry.tier).expect("payload wire")
            );
            let decoded: DependentTierEntry =
                serde_json::from_value(encoded.clone()).expect("entry import");
            assert!(decoded.content_span().is_none());
            assert!(decoded.semantic_eq(entry));
            let constructed = DependentTierEntry::new(entry.tier.clone());
            assert!(constructed.content_span().is_none());
            let mut forged = encoded;
            forged.as_object_mut().expect("entry wire object").insert(
                "source_content".to_owned(),
                serde_json::json!({"start": 1, "end": 2}),
            );
            // Extra fields may be declined or ignored by payload serde; neither
            // path is permitted to turn an imported range into producer proof.
            if let Ok(imported) = serde_json::from_value::<DependentTierEntry>(forged) {
                assert!(imported.content_span().is_none());
            }
        }
    }
}

/// Surviving constructor boundary: caller-supplied geometry is checked, and
/// known empty does not collapse to unknown or to the old DUMMY sentinel.
/// The body bounds come from two different tokens, so an inverted pair is
/// refused here rather than panicking in a `Span` constructor.
/// Guards: Raw body coordinates require ordered contained admission
/// Kind: boundary
/// Not a type: DependentTierContentSpan admits ordered contained geometry before attaching
///   provenance. Imports and payload construction cannot issue producer ranges. The EOF control
///   keeps the actual CST with its lowered model and completed findings. The external start/end
///   pairs include an empty interval, two out-of-tier bounds and inversion, which must choose the
///   actual admission result.
/// State: none
/// Concurrency: none
#[test]
fn dependent_content_ranges_admit_only_ordered_contained_geometry() {
    let tier = Span::new(10, 30);
    assert!(DependentTierContentSpan::try_new(tier, 15, 15).is_ok());
    for (start, end) in [(9, 20), (20, 31), (25, 15)] {
        assert!(DependentTierContentSpan::try_new(tier, start, end).is_err());
    }
}

/// Surviving source boundary: an embedded NUL is a malformed byte, not EOF.
/// Recovery retains the real body endpoint and the following source tiers.
/// Guards: Embedded NUL bytes preserve subsequent tier source boundaries
/// Kind: contract
/// Not a type: DependentTierContentSpan admits ordered contained geometry before attaching
///   provenance. Imports and payload construction cannot issue producer ranges. The EOF control
///   keeps the actual CST with its lowered model and completed findings. Actual NUL-bearing MOR and
///   comment bodies must report ordinary findings and retain all three following entries with exact
///   endpoints.
/// State: none
/// Concurrency: none
#[test]
fn dependent_content_ranges_do_not_treat_nul_as_eof() {
    for (kind, original, stopped) in [
        ("mor", "verb|start .", "verb|start\0 ."),
        ("com", "before café", "before\0 café"),
    ] {
        let source = CONTROL.replacen(original, stopped, 1);
        let errors = ErrorCollector::new();
        let outcome = ChatParser::parse_chat_file(&Re2cParser::new(), &source, 0, &errors);
        let completed =
            CompletedDiagnostics::admit(errors.into_vec()).expect("NUL producer completed");
        assert!(
            !completed.diagnostics().is_empty(),
            "malformed source requires diagnostics"
        );
        let file = outcome
            .into_option()
            .expect("malformed body retains document");
        let entries: Vec<_> = file
            .utterances()
            .flat_map(|turn| &turn.dependent_tiers)
            .filter(|entry| entry.kind() == kind)
            .collect();
        assert_eq!(entries.len(), 3, "NUL does not hide subsequent tiers");
        let body = entries[0].content_span().expect("observed body endpoint");
        assert_eq!(&source[body.to_range()], stopped);
        let last = entries[2].content_span().expect("following body endpoint");
        assert_eq!(
            &source[last.to_range()],
            if kind == "mor" {
                "verb|finish ."
            } else {
                "after résumé"
            }
        );
    }
}
