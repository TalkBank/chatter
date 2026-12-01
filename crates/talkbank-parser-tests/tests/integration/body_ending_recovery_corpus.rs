//! Body faults and ending tokens consume the same admitted source capabilities.
//! Native carrier observations govern retention, not unchanged raw-line guesses.

use super::admitted::EndingField;
use super::*;
use talkbank_parser::generated_views::{BulletNode, PostcodeNode, TierBodyNode, UtteranceEndNode};

const CONTROL: &str = include_str!("../../../../corpus/reference/content/body-ending-controls.cha");
const WORDS: [&str; 4] = ["alder", "maple", "pine", "larch"];

#[derive(Clone, Copy)]
enum BulletBoundary {
    SyntaxRecovery,
    DecoderRefusal,
}

#[derive(Clone, Copy)]
enum TailPolicy {
    /// Preserve the actual healthy ending's payload, not an earlier raw tail.
    NativeCarrier,
    MissingTerminator,
    RejectedBullet(BulletBoundary),
    Recovery,
}

/// `path` is the example file already checked to hold `candidate`, from
/// `Candidate::fixture` or `Candidate::example`.
fn check_candidate(
    candidate: &Candidate<'_>,
    path: std::path::PathBuf,
    verdict: Verdict,
    policy: TailPolicy,
    failures: &mut Vec<String>,
) {
    // The example's name, for messages.
    let label = path
        .file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
    let file = observe(candidate, verdict, NativeNeighbors::Isolated, failures);
    let parser = TreeSitterParser::new().expect("parser");
    let root = file.native.root().expect("source owner");
    let mut main = None;
    let mut body = None;
    let mut ending = None;
    for node in root.descendants() {
        let node = node.expect("native range admission");
        let raw = node.raw_node();
        if raw.start_byte() == candidate.tier.start
            && let Some(typed) = node.typed::<MainTierNode>()
        {
            main = Some(typed);
        }
        if candidate.tier.start <= raw.start_byte() && raw.end_byte() <= candidate.tier.end {
            if let Some(typed) = node.typed::<TierBodyNode>() {
                body = Some(typed);
            }
            if let Some(typed) = node.typed::<UtteranceEndNode>() {
                ending = Some(typed);
            }
        }
    }
    let main = main.expect("this deck retains a main carrier");
    let body = body.expect("this deck retains a body carrier");
    let ending = ending.expect("this deck retains an ending carrier");
    let main_view =
        talkbank_parser::generated_views::main_tier::SourceView::of(main).expect("main placement");
    let SourceMember::Present(positioned_body) = main_view.body().tier_body() else {
        panic!("the authored tier has a positioned body");
    };
    assert_eq!(positioned_body.raw_node(), body.raw_node());
    let body_view =
        talkbank_parser::generated_views::tier_body::SourceView::of(body).expect("body placement");
    assert!(matches!(
        body_view.body().content(),
        SourceMember::Present(_)
    ));
    let SourceMember::Present(positioned_end) = body_view.body().ending() else {
        panic!("the authored body has a positioned ending");
    };
    assert_eq!(positioned_end.raw_node(), ending.raw_node());
    println!(
        "{label}: main={:?}, body={:?}, ending={:?}",
        (main.raw_node().byte_range(), main.raw_node().has_error()),
        (body.raw_node().byte_range(), body.raw_node().has_error()),
        (
            ending.raw_node().byte_range(),
            ending.raw_node().has_error()
        )
    );

    let expected = &candidate
        .control
        .file()
        .utterances()
        .find(|utterance| {
            utterance.main.location.span().expect("located").start()
                == candidate.original_tier.start
        })
        .expect("control owns the edited turn")
        .main;
    let actual = file
        .utterances()
        .find(|utterance| {
            utterance.main.location.span().expect("located").start() == candidate.tier.start
        })
        .map(|utterance| &utterance.main);
    let healthy_ending = !ending.raw_node().has_error();
    match policy {
        TailPolicy::NativeCarrier => {
            assert!(
                healthy_ending,
                "body cases have healthy actual ending carriers"
            );
            let view = talkbank_parser::generated_views::utterance_end::SourceView::of(ending)
                .expect("ending placement");
            let terminator = match view.body().part0() {
                SourceMember::Present(child) => Some(child.text().to_owned()),
                SourceMember::Absent => None,
                other => panic!("healthy ending's terminator: {other:?}"),
            };
            let range = ending.raw_node().byte_range();
            let mut codes = Vec::new();
            let mut bullet = None;
            for node in root.descendants() {
                let node = node.expect("source-owned ending descendant");
                let raw = node.raw_node();
                if raw.start_byte() < range.start || range.end < raw.end_byte() {
                    continue;
                }
                if let Some(code) = node.typed::<PostcodeNode>() {
                    codes.push(code.text().to_owned());
                }
                if let Some(timing) = node.typed::<BulletNode>() {
                    assert!(bullet.replace(timing).is_none(), "one terminal slot");
                }
            }
            let actual = actual.expect("positioned body's retained model");
            assert_eq!(
                actual
                    .content
                    .terminator
                    .as_ref()
                    .map(WriteChat::to_chat_string),
                terminator,
                "{label}: actual native terminator"
            );
            assert_eq!(
                actual
                    .content
                    .postcodes
                    .iter()
                    .map(WriteChat::to_chat_string)
                    .collect::<Vec<_>>(),
                codes,
                "{label}: actual native final codes"
            );
            if let Some(bullet) = bullet {
                let expected = expected
                    .content
                    .bullet
                    .as_ref()
                    .and_then(talkbank_model::BulletState::as_parsed)
                    .expect("unchanged timing control");
                assert_eq!(
                    bullet.raw_node().byte_range(),
                    candidate.translated(expected.location.span().expect("located"))
                );
                assert!(
                    actual
                        .content
                        .bullet
                        .as_ref()
                        .and_then(talkbank_model::BulletState::as_parsed)
                        .is_some_and(|value| expected.semantic_eq(value)),
                    "{label}: healthy grammar-owned terminal timing lost"
                );
            }
        }
        TailPolicy::MissingTerminator => {
            if !healthy_ending
                || !actual.is_some_and(|actual| {
                    actual.content.terminator.is_none()
                        && expected
                            .content
                            .postcodes
                            .semantic_eq(&actual.content.postcodes)
                        && expected.content.bullet.semantic_eq(&actual.content.bullet)
                })
            {
                failures.push(format!(
                    "{label}: terminator omission lost its ending payload"
                ));
            }
        }
        TailPolicy::RejectedBullet(boundary) => {
            assert_eq!(
                healthy_ending,
                matches!(boundary, BulletBoundary::DecoderRefusal),
                "native syntax and numeric decoder boundaries"
            );
            if !actual.is_some_and(|actual| {
                expected
                    .content
                    .terminator
                    .semantic_eq(&actual.content.terminator)
                    && expected
                        .content
                        .postcodes
                        .semantic_eq(&actual.content.postcodes)
                    && matches!(
                        actual.content.bullet,
                        Some(talkbank_model::BulletState::Unparsed { .. })
                    )
            }) {
                failures.push(format!(
                    "{label}: bullet refusal invented timing or lost codes"
                ));
            }
        }
        TailPolicy::Recovery => {}
    }
    let input = candidate
        .source
        .get(candidate.tier.clone())
        .expect("owned caller bytes");
    for input in [input, input.trim_end_matches('\n')] {
        assert_fragment_rebases(&path, input, |offset, errors| {
            ChatParser::parse_main_tier(&parser, input, offset, errors)
        });
        let errors = ErrorCollector::new();
        let outcome = ChatParser::parse_main_tier(&parser, input, 0, &errors);
        match policy {
            TailPolicy::NativeCarrier
            | TailPolicy::Recovery
            | TailPolicy::RejectedBullet(BulletBoundary::SyntaxRecovery) => {
                if !matches!(outcome, ParseOutcome::Rejected) || errors.is_empty() {
                    failures.push(format!("{label}: syntax recovery admitted as a fragment"));
                }
            }
            TailPolicy::RejectedBullet(BulletBoundary::DecoderRefusal) => {
                if !errors
                    .to_vec()
                    .iter()
                    .any(|error| error.code.as_str() == "E360")
                {
                    failures.push(format!("{label}: fragment bullet refusal lost"));
                }
                if let ParseOutcome::Parsed(main) = outcome {
                    assert!(
                        matches!(
                            main.content.bullet,
                            Some(talkbank_model::BulletState::Unparsed { .. })
                        ),
                        "decoder refusal retains source without numeric timing"
                    );
                }
            }
            TailPolicy::MissingTerminator => {}
        }
    }
}

fn body_control() -> &'static AdmittedControl {
    static CONTROL: std::sync::OnceLock<AdmittedControl> = std::sync::OnceLock::new();
    CONTROL.get_or_init(admit_body_control)
}

fn admit_body_control() -> AdmittedControl {
    let control = AdmittedControl::parse(CONTROL);
    for (field, spelling) in [
        (EndingField::Terminator, "."),
        (EndingField::FirstPostcode, "[+ fifth]"),
        (EndingField::Bullet, "\u{15}500_600\u{15}"),
    ] {
        let edit = control.ending_edit("hazel", field);
        let (owner, range, tier) = edit.into_parts();
        assert!(std::ptr::eq(owner, &control));
        assert_eq!(owner.source().get(range.clone()), Some(spelling));
        assert!(tier.start <= range.start && range.end <= tier.end);
    }
    let root = control.parsed_source().root().expect("source owner");
    for word in WORDS.into_iter().chain(["hazel"]) {
        let word = control.word(word);
        let expected = control
            .file()
            .utterances()
            .find(|utterance| {
                utterance.main.location.span().expect("located").start()
                    <= word.location.span().expect("located").start()
                    && word.location.span().expect("located").end()
                        <= utterance.main.location.span().expect("located").end()
            })
            .expect("word owner");
        let tier = root
            .descendants()
            .filter_map(|node| node.expect("range").typed::<MainTierNode>())
            .find(|node| {
                node.raw_node().start_byte()
                    == expected.main.location.span().expect("located").start()
            })
            .expect("admitted native main");
        let main = talkbank_parser::generated_views::main_tier::SourceView::of(tier)
            .expect("main placement");
        let SourceMember::Present(body) = main.body().tier_body() else {
            panic!("control has a positioned body");
        };
        let body = talkbank_parser::generated_views::tier_body::SourceView::of(
            body.typed::<talkbank_parser::generated_views::TierBodyNode>()
                .expect("a tier body at the body position"),
        )
        .expect("body placement");
        assert!(matches!(body.body().content(), SourceMember::Present(_)));
        assert!(matches!(body.body().ending(), SourceMember::Present(_)));
        assert!(expected.main.content.terminator.is_some());
        assert!(!expected.main.content.postcodes.is_empty());
        assert!(expected.main.content.bullet.is_some());
    }
    control
}

// Test concurrency talkbank-parser-tests-body-ending-recovery-corpus-isolation: the shared control
// is immutable. Every candidate, native CST, finding collection and failure inventory is locally
// owned.

// Test state talkbank-parser-tests-body-ending-recovery-corpus-state: canonical reference/spec
// bytes are immutable. Each candidate owns edited source and its native observation. A shared
// OnceLock admits the healthy control and source slots once.

/// Guards: Malformed body bytes preserve healthy native ending payloads
/// Kind: boundary
/// Not a type: AdmittedControl retains its producing CST and validated source. Its private edit
///   issuers bind complete tokens to that owner. MainObservation retains the producing candidate
///   CST, completed parse diagnostics and alignment ModelReview together, and shared control
///   admission establishes the finite ending-carrier prerequisites once. Bare ampersands and
///   unclosed replacements at four authored words must retain actual native terminator, codes and
///   bullet fields while strict fragments refuse.
/// State: [talkbank-parser-tests-body-ending-recovery-corpus-state]
/// Concurrency: [talkbank-parser-tests-body-ending-recovery-corpus-isolation]
#[test]
fn body_marker_and_unclosed_replacement_specs_preserve_healthy_endings() {
    let control = body_control();
    let mut failures = Vec::new();
    // An unclosed replacement before the last word's ending runs into the
    // ending itself, which leaves a required element missing (E342).
    for (word, bare_marker, unclosed, unclosed_verdict) in [
        (
            "alder",
            "rules/E316/alder-replace-one-word-with-a-bare-marker.cha",
            "rules/E316/alder-unclosed-replacement-before-the-ending.cha",
            Verdict::ParseInTier("E316"),
        ),
        (
            "maple",
            "rules/E316/maple-replace-one-word-with-a-bare-marker.cha",
            "rules/E316/maple-unclosed-replacement-before-the-ending.cha",
            Verdict::ParseInTier("E316"),
        ),
        (
            "pine",
            "rules/E316/pine-replace-one-word-with-a-bare-marker.cha",
            "rules/E316/pine-unclosed-replacement-before-the-ending.cha",
            Verdict::ParseInTier("E316"),
        ),
        (
            "larch",
            "rules/E316/larch-replace-one-word-with-a-bare-marker.cha",
            "rules/E316/larch-unclosed-replacement-before-the-ending.cha",
            Verdict::ParseInTier("E342"),
        ),
    ] {
        for (example, replacement, verdict) in [
            (bare_marker, "&".to_owned(), Verdict::Parse("E316")),
            (unclosed, format!("{word} [: branch"), unclosed_verdict),
        ] {
            let candidate = Candidate::word(control, word, &replacement);
            check_candidate(
                &candidate,
                candidate.example(talkbank_parser_tests::repo_paths::SpecExamplePath::new(
                    example,
                )),
                verdict,
                TailPolicy::NativeCarrier,
                &mut failures,
            );
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Guards: Malformed replacement delimiters retain their specified diagnostic routing
/// Kind: boundary
/// Not a type: AdmittedControl retains its producing CST and validated source. Its private edit
///   issuers bind complete tokens to that owner. MainObservation retains the producing candidate
///   CST, completed parse diagnostics and alignment ModelReview together, and shared control
///   admission establishes the finite ending-carrier prerequisites once. Empty replacements and
///   unmatched closing brackets must select E376 or E316 in eight authored byte edits while
///   preserving healthy endings.
/// State: [talkbank-parser-tests-body-ending-recovery-corpus-state]
/// Concurrency: [talkbank-parser-tests-body-ending-recovery-corpus-isolation]
#[test]
fn empty_replacements_and_unmatched_delimiters_keep_specific_routing() {
    let control = body_control();
    let mut failures = Vec::new();
    // Each word's empty replacement (E376) and unmatched closing brackets
    // (E316).
    for (word, empty_replacement, unmatched_brackets) in [
        (
            "alder",
            "rules/E376/alder-empty-replacement.cha",
            "rules/E375/alder-unmatched-closing-annotation-delimiters.cha",
        ),
        (
            "maple",
            "rules/E376/maple-empty-replacement.cha",
            "rules/E375/maple-unmatched-closing-annotation-delimiters.cha",
        ),
        (
            "pine",
            "rules/E376/pine-empty-replacement.cha",
            "rules/E375/pine-unmatched-closing-annotation-delimiters.cha",
        ),
        (
            "larch",
            "rules/E376/larch-empty-replacement.cha",
            "rules/E375/larch-unmatched-closing-annotation-delimiters.cha",
        ),
    ] {
        for (example, code, replacement) in [
            (empty_replacement, "E376", format!("{word} [:]")),
            (unmatched_brackets, "E316", format!("{word} ]]]]")),
        ] {
            let candidate = Candidate::word(control, word, &replacement);
            check_candidate(
                &candidate,
                candidate.example(talkbank_parser_tests::repo_paths::SpecExamplePath::new(
                    example,
                )),
                Verdict::Parse(code),
                TailPolicy::NativeCarrier,
                &mut failures,
            );
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Guards: Malformed ending tokens retain exact recovery source ownership
/// Kind: boundary
/// Not a type: AdmittedControl retains its producing CST and validated source. Its private edit
///   issuers bind complete tokens to that owner. MainObservation retains the producing candidate
///   CST, completed parse diagnostics and alignment ModelReview together, and shared control
///   admission establishes the finite ending-carrier prerequisites once. Stray terminator text,
///   empty postcode and malformed bullet bytes must retain their actual CST recovery carrier and
///   readable diagnostic spans.
/// State: [talkbank-parser-tests-body-ending-recovery-corpus-state]
/// Concurrency: [talkbank-parser-tests-body-ending-recovery-corpus-isolation]
#[test]
fn malformed_ending_tokens_remain_source_owned_recovery() {
    let control = body_control();
    let mut failures = Vec::new();
    for (example, field, replacement) in [
        (
            "rules/E316/a-word-after-the-final-terminator.cha",
            EndingField::Terminator,
            ". stray",
        ),
        (
            "rules/E316/malformed-first-final-postcode.cha",
            EndingField::FirstPostcode,
            "[+]",
        ),
        (
            "rules/E316/malformed-terminal-bullet-syntax.cha",
            EndingField::Bullet,
            "\u{15}500x600\u{15}",
        ),
    ] {
        let candidate = Candidate::replace(control.ending_edit("hazel", field), replacement);
        check_candidate(
            &candidate,
            candidate.example(talkbank_parser_tests::repo_paths::SpecExamplePath::new(
                example,
            )),
            Verdict::Parse("E316"),
            TailPolicy::Recovery,
            &mut failures,
        );
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Guards: Terminator omission preserves ordered codes and original timing
/// Kind: policy
/// Not a type: AdmittedControl retains its producing CST and validated source. Its private edit
///   issuers bind complete tokens to that owner. MainObservation retains the producing candidate
///   CST, completed parse diagnostics and alignment ModelReview together, and shared control
///   admission establishes the finite ending-carrier prerequisites once. Removing the admitted
///   period must select E305 during validation while native ending and model preserve the existing
///   postcodes and terminal bullet.
/// State: [talkbank-parser-tests-body-ending-recovery-corpus-state]
/// Concurrency: [talkbank-parser-tests-body-ending-recovery-corpus-isolation]
#[test]
fn omitted_terminator_retains_ordered_codes_and_terminal_timing() {
    let control = body_control();
    let candidate = Candidate::replace(control.ending_edit("hazel", EndingField::Terminator), "");
    let mut failures = Vec::new();
    check_candidate(
        &candidate,
        candidate.example(talkbank_parser_tests::repo_paths::SpecExamplePath::new(
            "rules/E305/no-terminator-before-postcodes-and-bullet.cha",
        )),
        Verdict::Validation("E305"),
        TailPolicy::MissingTerminator,
        &mut failures,
    );
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Guards: Rejected terminal timing preserves independent ending fields
/// Kind: boundary
/// Not a type: AdmittedControl retains its producing CST and validated source. Its private edit
///   issuers bind complete tokens to that owner. MainObservation retains the producing candidate
///   CST, completed parse diagnostics and alignment ModelReview together, and shared control
///   admission establishes the finite ending-carrier prerequisites once. Malformed syntax and an
///   overflowing timestamp must distinguish native recovery from numeric decoder refusal and retain
///   codes plus unparsed bullet bytes.
/// State: [talkbank-parser-tests-body-ending-recovery-corpus-state]
/// Concurrency: [talkbank-parser-tests-body-ending-recovery-corpus-isolation]
#[test]
fn rejected_terminal_bullets_preserve_other_ending_fields() {
    let control = body_control();
    let mut failures = Vec::new();
    for (example, replacement, boundary) in [
        (
            "rules/E360/unsupported-legacy-terminal-skip-bullet.cha",
            "\u{15}500_600-\u{15}",
            BulletBoundary::SyntaxRecovery,
        ),
        (
            "rules/E360/overflowing-terminal-timestamp.cha",
            "\u{15}500_18446744073709551616\u{15}",
            BulletBoundary::DecoderRefusal,
        ),
    ] {
        let candidate = Candidate::replace(
            control.ending_edit("hazel", EndingField::Bullet),
            replacement,
        );
        check_candidate(
            &candidate,
            candidate.example(talkbank_parser_tests::repo_paths::SpecExamplePath::new(
                example,
            )),
            Verdict::Parse("E360"),
            TailPolicy::RejectedBullet(boundary),
            &mut failures,
        );
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
