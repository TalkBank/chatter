//! Native warning retention and consuming repair callbacks share their actual source owners.

use std::io::Write;

use talkbank_model::model::{FileStem, Line, TranscriptName};
use talkbank_model::{ErrorCollector, NullErrorSink, RuleSelection};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::test_error::ParseProductTestExt;
use talkbank_transform::parse_source_with_parser;

const SOURCE: &str = include_str!("../../../../corpus/reference/tiers/wor.cha");
const INVALID: &str = include_str!("../../../../spec/rules/E552/bullet-on-wor-tier.cha");

/// Guards: Native W110 survives admission, while real input rejection owns its diagnostics and
///   consuming repair callbacks preserve planning/application failures and the completed draft.
/// Kind: contract
/// Not a type: Private metadata and scoped edits prevent callers injecting runtime findings.
///   Actual named-media bytes still determine W110, authored E552 bytes determine rejection,
///   opaque callbacks can fail after admission, and a bounded output buffer can refuse Display
///   writes. Those external outcomes cross real boundaries.
/// State: One native analysis per source supplies immutable parser provenance. Each callback
///   attempt consumes an independent clone of the actual rejected model. All effects are local.
/// Concurrency: Parser models, sinks and drafts are isolated in this test without ambient state.
#[test]
fn native_rejection_retains_warning_and_consumes_repair_callbacks() {
    let parser = TreeSitterParser::new().expect("grammar loads");
    let admitted = parse_source_with_parser(&parser, SOURCE)
        .admit(TranscriptName::Anonymous, &NullErrorSink)
        .expect("reference is valid");
    let policy = RuleSelection::new();
    let name = TranscriptName::Named(FileStem::from_stem("WOR").expect("stored spelling"));
    let observed = ErrorCollector::new();
    let valid = admitted
        .document()
        .clone()
        .validate_construction(policy, &observed, name)
        .expect("case-difference warning permits admission");
    let [warning] = valid.diagnostics() else {
        panic!("reference emits its W110 warning");
    };
    assert_eq!(warning.code.as_str(), "W110");
    assert!(matches!(
        warning.location,
        talkbank_model::DiagnosticLocation::Known { .. }
    ));
    assert_eq!(observed.to_vec(), valid.diagnostics());

    let invalid = parser
        .parse_chat_file(INVALID)
        .expect_built()
        .into_editable()
        .expect("clean fixture");
    let reject = || {
        invalid
            .clone()
            .validate_construction(policy, &NullErrorSink, TranscriptName::Anonymous)
            .expect_err("authored E552 prevents admission")
            .into_rejection()
            .expect("input rejection permits repair planning")
    };
    let rejection = reject();
    assert!(
        rejection
            .validation_failure()
            .diagnostics()
            .iter()
            .any(|d| d.code.as_str() == "E552")
    );
    let expected = rejection.validation_failure().diagnostics().to_vec();
    let span = invalid
        .utterances()
        .next()
        .expect("speech")
        .main
        .location
        .span()
        .expect("native location");
    let planning_error = rejection
        .plan(|_, _| {
            Err::<(), _>(talkbank_parser::ReplacementFailure::Internal(
                talkbank_model::InternalFailure::tool_fault("planning callback refused", span),
            ))
        })
        .expect_err("refused planner issues no plan");
    assert!(planning_error.has_internal_failure());
    assert_eq!(
        planning_error.diagnostics()[0].message,
        "planning callback refused"
    );
    let display = planning_error.to_string();
    for capacity in [0, display.len() - 1] {
        let mut bytes = vec![0; capacity];
        let error = bytes
            .as_mut_slice()
            .write_fmt(format_args!("{planning_error}"))
            .expect_err("bounded report output refuses the write");
        assert_eq!(error.kind(), std::io::ErrorKind::WriteZero);
        assert_eq!(bytes, display.as_bytes()[..capacity]);
    }
    let application_error = reject()
        .plan(|_, _| Ok::<_, talkbank_parser::ReplacementFailure>(()))
        .expect("unit plan completes")
        .apply(|_, ()| {
            Err(talkbank_parser::ReplacementFailure::Internal(
                talkbank_model::InternalFailure::tool_fault("application callback refused", span),
            ))
        })
        .expect_err("refused application issues no completed edit");
    assert!(application_error.has_internal_failure());
    assert_eq!(
        application_error.diagnostics()[0].message,
        "application callback refused"
    );

    struct SpeechLine(usize);
    let planned = reject()
        .plan(|document, diagnostics| {
            assert_eq!(
                document.unvalidated_text().into_unvalidated_string(),
                INVALID
            );
            assert_eq!(diagnostics, expected);
            let line = document
                .lines()
                .iter()
                .position(|line| matches!(line, Line::Utterance(_)))
                .expect("speech");
            Ok::<_, talkbank_model::RefusedChatEdit>(SpeechLine(line))
        })
        .expect("immutable source produces repair plan");
    let completed = planned
        .apply(|document, SpeechLine(line)| {
            assert!(matches!(
                document.lines_mut().remove(line),
                Line::Utterance(_)
            ));
            Ok::<_, talkbank_model::RefusedChatEdit>(())
        })
        .expect("recovery-free application completes");
    assert_eq!(
        completed.document().utterance_count(),
        invalid.utterance_count() - 1
    );

    assert!(
        completed
            .document()
            .utterances()
            .all(|u| u.parse_health().is_unknown())
    );
    assert_eq!(
        invalid.unvalidated_text().into_unvalidated_string(),
        INVALID
    );
}
