//! Native admission of scoped annotations across every authored host form.

use talkbank_model::{
    ChatParser, CompletedDiagnostics, ErrorCollector, RuleSelection, TranscriptName,
};
use talkbank_parser_tests::from_source::SingleSpeaker;
use talkbank_transform::parse_error_free_validated;

const SCOPED_HOSTS: &[&str] = &[
    "hello [qq] .",
    "<hello world> [qq] .",
    "&=laughs [qq] .",
    "0 [qq] .",
];

// A parser formerly dropped the unrecognised annotation on these hosts before
// admission. Their unknown-marker refusals require separate structural cases.
const ADDITIONAL_REFUSALS: &[&str] = &["“hello” [qq] .", "hello (.) [qq] ."];

enum Expected {
    Admit,
    Refuse,
}

fn observe(parser: &impl ChatParser, backend: &str, body: &str, expected: Expected) {
    let source = SingleSpeaker::english(&format!("*CHI:\t{body}")).source();
    let findings = ErrorCollector::new();
    let admission = parse_error_free_validated(
        parser,
        &source,
        RuleSelection::new(),
        TranscriptName::Anonymous,
        &findings,
    );
    let complete = CompletedDiagnostics::admit(findings.into_vec())
        .expect("parse and validation complete without an intrinsic failure");
    match expected {
        Expected::Admit => assert!(
            admission.is_ok(),
            "{backend} refused {body:?}: {:?}",
            complete.diagnostics()
        ),
        Expected::Refuse => assert!(
            admission.is_err(),
            "{backend} silently admitted {body:?}: {:?}",
            complete.diagnostics()
        ),
    }
}

fn check_hosts(parser: &impl ChatParser, backend: &str) {
    for body in SCOPED_HOSTS {
        observe(parser, backend, body, Expected::Refuse);
        observe(
            parser,
            backend,
            &body.replace("[qq]", "[= a note]"),
            Expected::Admit,
        );
    }
    for body in ADDITIONAL_REFUSALS {
        observe(parser, backend, body, Expected::Refuse);
    }
}

/// Guards: Both backends refuse the six unknown-annotation hosts and accept the four legal
///   explanation controls.
/// Kind: policy
/// Not a type: The native admission result carries actual source-backed validity or refusal.
///   Neither recovery nor a closed backend selection establishes which of these authored
///   annotations must be refused. The positive forms guard against unconditional refusal.
/// State: Two native parsers are reused across the one-speaker sources and their complete
///   local findings. No subprocess, filesystem, cache or network is used.
/// Concurrency: The parsers, source strings and observations belong to this test.
#[test]
fn native_annotation_hosts_distinguish_unknown_markers_from_explanations() {
    let tree_sitter = talkbank_parser::TreeSitterParser::new().expect("native grammar");
    let re2c = talkbank_parser_re2c::Re2cParser::new();
    check_hosts(&tree_sitter, "tree-sitter");
    check_hosts(&re2c, "re2c");
}
