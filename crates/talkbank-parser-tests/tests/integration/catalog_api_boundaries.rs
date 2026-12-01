//! Public repair requests can only inspect actual diagnosis-issued findings.
//! Construction/association refusals are compile-fail boundary evidence, not CHAT coverage.

use talkbank_model::{
    ErrorCode, RuleSelection,
    model::TranscriptName,
    validation::{AlignmentValidation, ReportCoverage},
};
use talkbank_parser::TreeSitterParser;
use talkbank_transform::splice::{CatalogResolution, FixDiagnosis};

fn observe<'a>(parser: &TreeSitterParser, source: &'a str) -> FixDiagnosis<'a> {
    FixDiagnosis::observe(
        parser,
        source,
        ReportCoverage::new(RuleSelection::new(), AlignmentValidation::Structure),
        TranscriptName::Anonymous,
    )
}

// Test state spec-curated-inputs: immutable authored specification or curated reference bytes
// supply the exact input. Native parser state diagnostic capture real serde encoding/decoding and
// semantic observations are owned in memory. Repository source reads remain read-only. There are
// no processes network clock or shared mutable environment resources.

// Test concurrency spec-curated-isolation: sources are immutable and each test owns parser
// instances model observations diagnostic collectors and replay buffers. Shared specification
// metadata is read-only.

/// Guards: Valid nodes cannot produce diagnosis-issued findings for absent repair faults
/// Kind: policy
/// Not a type: FixDiagnosis owns the actual observed source native parse and issued findings.
///   FixFinding is minted only by that diagnosis and its catalog request retains the producing
///   association. The compiler excludes detached code/location finding construction.  Three actual
///   public sources must omit the two selected findings while retaining parsed-source ownership.
///   FixFinding has no independent code/location constructor so only actual diagnosis can issue the
///   inspected finding.
/// State: [spec-curated-inputs]
/// Concurrency: [spec-curated-isolation]
#[test]
fn valid_nodes_do_not_issue_independent_repair_findings() {
    let parser = TreeSitterParser::new().expect("parser");
    for source in [
        include_str!("../../../../corpus/reference/core/basic-conversation.cha"),
        include_str!("../../../../corpus/reference/core/headers-media-http-url.cha"),
        include_str!("../../../../spec/rules/W109/both-precomposed-control.cha"),
    ] {
        let diagnosis = observe(&parser, source);
        assert!(diagnosis.findings().all(|finding| !matches!(
            finding.code,
            ErrorCode::IllegalUntranscribed | ErrorCode::MediaFilenameNonCanonicalUnicode
        )));
        assert_eq!(diagnosis.source(), source);
        assert!(diagnosis.parsed_source().is_some());
        // There is no diagnostic-code/location constructor for FixFinding.
        // Absence cannot be turned into a request at an otherwise valid node.
    }
}

/// Guards: Actual parser findings select unsupported or offered catalog policy
/// Kind: policy
/// Not a type: FixDiagnosis owns the actual observed source native parse and issued findings.
///   FixFinding is minted only by that diagnosis and its catalog request retains the producing
///   association. The compiler excludes detached code/location finding construction.  The E316
///   grammar finding must remain unsupported while authored E241 and E258 findings offer their
///   actual catalog operations. Diagnosis-bound construction prevents invented requests while these
///   exact semantic policy decisions remain dynamic.
/// State: [spec-curated-inputs]
/// Concurrency: [spec-curated-isolation]
#[test]
fn actual_findings_distinguish_unsupported_and_offered_policy() {
    let parser = TreeSitterParser::new().expect("parser");
    let source = include_str!("../../../../spec/rules/E301/no-speaker-code.cha");
    let diagnosis = observe(&parser, source);
    let finding = diagnosis
        .findings()
        .find(|finding| finding.code.as_str() == "E316")
        .expect("actual grammar rejection, not an invented repair request");
    assert!(matches!(finding.catalog(), CatalogResolution::Unsupported));
    // Positive controls prevent an always-refuse catalog from passing.
    for (source, code) in [
        (
            include_str!("../../../../spec/rules/E241/xx-in-ca-mode.cha"),
            ErrorCode::IllegalUntranscribed,
        ),
        (
            include_str!("../../../../spec/rules/E258/two-adjacent-commas.cha"),
            ErrorCode::ConsecutiveCommas,
        ),
    ] {
        let diagnosis = observe(&parser, source);
        let finding = diagnosis
            .findings()
            .find(|finding| finding.code == code)
            .expect("actual authored finding");
        assert!(matches!(finding.catalog(), CatalogResolution::Offered(_)));
    }
}
