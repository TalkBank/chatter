// Test code: the panic-family clippy lints are relaxed by policy
// (assertions and fixture unwraps are the testing idiom); the
// workspace [lints] table holds production code to deny.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo,
    clippy::unimplemented
)]

//! Whole-file alignment validation (the alignment pass of full validation,
//! `ChatFile::report` with complete coverage),
//! over files the parser built.
//!
//! # What this replaces
//!
//! Five inline tests of `talkbank-model`'s `model/file/chat_file/validate.rs`
//! assembled a `ChatFile` from `Line::header(Header::Utf8)` onward around a
//! `MainTier` of `Word::new_unchecked` items and a `%gra` of synthetic `MOD`
//! relations. Here each case is the file as written. The synthetic labels
//! become Universal Dependencies ones so the fixtures are valid CHAT where
//! the originals were unparseable as such.

use talkbank_model::ErrorCode;
use talkbank_model::ReadChatFile as _;
use talkbank_model::model::{ChatFile, LenientChatFile, Line};
use talkbank_parser_tests::from_source::SingleSpeaker;
use talkbank_parser_tests::test_error::TestError;

const MATCHING: &str =
    "*CHI:\tI go .\n%mor:\tpron|I verb|go .\n%gra:\t1|2|NSUBJ 2|0|ROOT 3|2|PUNCT";
const GRA_SHORT: &str = "*CHI:\tI go .\n%mor:\tpron|I verb|go .\n%gra:\t1|2|NSUBJ 2|0|ROOT";
const MOR_SHORT: &str =
    "*CHI:\tI go home .\n%mor:\tpron|I verb|go .\n%gra:\t1|2|NSUBJ 2|0|ROOT 3|2|PUNCT";

fn file(lines: &str, codes: &[&str]) -> Result<LenientChatFile, TestError> {
    SingleSpeaker::english(lines).parsed(codes)
}

fn codes_of(errors: &[talkbank_model::ParseError]) -> Vec<&str> {
    errors.iter().map(|e| e.code.as_str()).collect()
}

/// Every diagnostic full validation, alignment included, reports for `chat`.
fn validated(chat: &ChatFile) -> Vec<talkbank_model::ParseError> {
    let errors = talkbank_model::ErrorCollector::new();
    chat.clone().report(
        talkbank_model::validation::ReportCoverage::complete(),
        &errors,
        talkbank_model::model::TranscriptName::Anonymous,
    );
    errors.into_vec()
}

/// [`validated`] for a parse, reported on as the parse itself so its
/// file-level record takes part.
fn validated_parse(mut parse: LenientChatFile) -> Vec<talkbank_model::ParseError> {
    let errors = talkbank_model::ErrorCollector::new();
    parse.report(
        talkbank_model::validation::ReportCoverage::complete(),
        &errors,
        talkbank_model::model::TranscriptName::Anonymous,
    );
    errors.into_vec()
}

/// Guards: completed fixture verdicts preserve source health and locations while returning uncomputed method inputs for accepted and rejected CHAT.
/// Kind: boundary
/// Not a type: the accepted, short-tier and recovered source bytes must retain their exact native health states and concrete E720/E705 findings when computed metadata is withdrawn.
/// State: local source owners, model reviews and actual parser results exercise the shared fixture adapter without filesystem writes.
/// Concurrency: none, every model and sink is owned by this invocation.
#[test]
fn fixture_verdict_retains_source_and_withdraws_computations() -> Result<(), TestError> {
    use talkbank_model::model::TranscriptName;

    for (lines, expected) in [
        (MATCHING, &[][..]),
        (GRA_SHORT, &["E720"][..]),
        (MOR_SHORT, &["E705"][..]),
    ] {
        let fixture = SingleSpeaker::english(lines);
        let chat = fixture.parsed(expected)?;

        let first = chat.utterances().next().expect("source has speech");
        let location = first.main.location;
        let parse_health = first.parse_health();
        assert!(first.parse_health().permits_validation());
        assert!(first.alignments().is_none());
        let before = chat.unvalidated_text().into_unvalidated_string();
        let policy = talkbank_model::RuleSelection::new();
        let review = chat
            .review_with_policy(policy, TranscriptName::Anonymous)
            .expect("model review completes");
        assert_eq!(review.rules(), policy);
        assert_eq!(review.name(), TranscriptName::Anonymous);
        assert!(
            review
                .document()
                .utterances()
                .next()
                .unwrap()
                .alignments()
                .is_some()
        );
        let (chat, diagnostics) = review.into_uncomputed();
        assert_eq!(codes_of(diagnostics.diagnostics()), expected);
        assert_eq!(chat.unvalidated_text().into_unvalidated_string(), before);

        let first = chat.utterances().next().unwrap();
        assert_eq!(first.main.location, location);
        assert_eq!(first.parse_health(), parse_health);
        assert!(first.alignments().is_none());
    }
    // Recovered input must retain its exact native taint through the same
    // review transition. Construction or clean health would fabricate trust.
    let source = include_str!("../../../../spec/rules/E702/pos-with-no-lemma.cha");
    let parser = talkbank_parser::TreeSitterParser::new().expect("grammar loads");
    let findings = talkbank_model::ErrorCollector::new();
    let chat = parser.parse_chat_file_streaming(source, &findings);
    talkbank_model::CompletedDiagnostics::admit(findings.into_vec())
        .expect("the source has ordinary recovery findings");
    let health: Vec<_> = chat
        .utterances()
        .map(|utterance| utterance.parse_health())
        .collect();
    assert!(health.iter().any(|health| !health.permits_validation()));
    let before = chat.unvalidated_text().into_unvalidated_string();
    let review = chat
        .review_with_policy(
            talkbank_model::RuleSelection::new(),
            TranscriptName::Anonymous,
        )
        .expect("recovered input can have a completed diagnostic review");
    let (chat, _) = review.into_uncomputed();
    assert_eq!(
        chat.utterances()
            .map(|utterance| utterance.parse_health())
            .collect::<Vec<_>>(),
        health
    );
    assert_eq!(chat.unvalidated_text().into_unvalidated_string(), before);

    assert!(
        chat.utterances()
            .all(|utterance| utterance.alignments().is_none())
    );
    Ok(())
}

// Test state talkbank-parser-tests-file-alignment-from-source-state: a local source-backed
// uncomputed fixture supplies the real utterance and validation sink, with no external effects.

// Test concurrency talkbank-parser-tests-file-alignment-from-source-isolation: none, the input
// model and its computations are owned by one test.

/// A tainted `%gra` domain is skipped: the same short `%gra` reports nothing
/// once the utterance carries a `%gra` parse taint.
///
/// The taint is recorded on the parsed `%gra` tier through the public
/// taint route a parse's sweep uses (`record_dependent_recovery`), which
/// can only taint; no CHAT text produces a clean `%gra` that is also
/// tainted, so this is the one hand-applied step, and it is the state
/// under test.
/// Guards: producer-applied GRA taint withholds the E720 alignment assertion.
/// Kind: policy
/// Not a type: a recovered producer can taint a syntactically complete GRA tier, and the validator must withhold the concrete cardinality finding for that runtime health state.
/// State: [talkbank-parser-tests-file-alignment-from-source-state]
/// Concurrency: [talkbank-parser-tests-file-alignment-from-source-isolation]
#[test]
fn a_tainted_gra_domain_is_skipped() -> Result<(), TestError> {
    let mut chat = file(GRA_SHORT, &["E720"])?
        .into_editable()
        .expect("clean fixture");
    for line in chat.lines_mut() {
        if let Line::Utterance(utterance) = line {
            utterance.record_dependent_recovery(
                talkbank_parser_tests::test_error::simulated_recovery(),
                |entry| matches!(entry.tier, talkbank_model::DependentTier::Gra(_)),
            );
        }
    }
    let errors = validated(&chat);
    assert!(
        !codes_of(&errors).contains(&"E720"),
        "{:?}",
        codes_of(&errors)
    );
    Ok(())
}

/// `%mod` is checked against the main tier exactly as `%pho` is: the same
/// extra pause is one token too many on either tier, each under its own
/// code.
/// Guards: the current pause-slot counting policy emits E715 and E734 for the two authored IPA tiers.
/// Kind: policy
/// Not a type: the unsettled standalone-pause policy has concrete source-dependent code expectations that remain observable after uncomputed fixture admission.
/// State: [talkbank-parser-tests-file-alignment-from-source-state]
/// Concurrency: [talkbank-parser-tests-file-alignment-from-source-isolation]
#[test]
fn a_mod_tier_is_counted_against_the_main_tier_as_a_pho_tier_is() -> Result<(), TestError> {
    for (tier, code) in [("%pho", "E715"), ("%mod", "E734")] {
        let lines = format!("*CHI:\tcat dog .\n{tier}:\tk\u{e6}t (.) d\u{254}\u{261}");
        let errors = validated_parse(SingleSpeaker::english(&lines).parsed(&[code])?);
        assert_eq!(codes_of(&errors), [code], "{tier}");
    }
    Ok(())
}

/// An out-of-bounds `%gra` head is E713 and does not cascade into the
/// structural no-root (E722) or cycle (E724) diagnostics.
/// Guards: an authored out-of-bounds GRA head emits E713 without unrelated root or cycle findings.
/// Kind: policy
/// Not a type: the parser admits numeric head bytes, while the validator must choose the E713 diagnostic and withhold two structural cascades for that specific source graph.
/// State: [talkbank-parser-tests-file-alignment-from-source-state]
/// Concurrency: [talkbank-parser-tests-file-alignment-from-source-isolation]
#[test]
fn an_out_of_bounds_head_does_not_cascade() -> Result<(), TestError> {
    let mut chat = file(
        "*CHI:\tI go .\n%mor:\tpron|I verb|go .\n%gra:\t1|5|DEP 2|1|OBJ 3|2|PUNCT",
        &["E713"],
    )?;
    let collector = talkbank_model::ErrorCollector::new();
    chat.report(
        talkbank_model::validation::ReportCoverage::complete(),
        &collector,
        talkbank_model::model::TranscriptName::Anonymous,
    );
    let errors = collector.into_vec();
    assert!(
        errors
            .iter()
            .any(|e| e.code == ErrorCode::GraInvalidHeadIndex)
    );
    assert!(!errors.iter().any(|e| e.code == ErrorCode::GraNoRoot));
    assert!(
        !errors
            .iter()
            .any(|e| e.code == ErrorCode::GraCircularDependency)
    );
    Ok(())
}
