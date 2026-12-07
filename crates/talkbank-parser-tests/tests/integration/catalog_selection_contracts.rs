//! Canonical inputs travel the diagnosis-owned selection/application phases.

use super::{DiagnosedSource, TreeSitterParser};
use talkbank_model::ErrorCode;
use talkbank_transform::splice::{FixCodeSelection, SelectionSkip};

// Test concurrency talkbank-parser-tests-catalog-selection-contracts-isolation: local
// parsers/models/plans and read-only fixtures.

// Test state talkbank-parser-tests-catalog-selection-contracts-state: immutable canonical
// source/control files; each distinct selection/policy has its own consuming diagnosis and
// verified plan.

/// Guards: verified Unicode repairs retain complete baseline findings policy and name
/// Kind: contract
/// Not a type: FixDiagnosis owns source, model, findings, policy and name; consuming
///   selection/admission/verified application retains that exact owner and only source-bound byte
///   plans can apply. Actual W109 source/control bytes and stored-name policy must survive each
///   distinct alignment scope.
/// State: [talkbank-parser-tests-catalog-selection-contracts-state]
/// Concurrency: [talkbank-parser-tests-catalog-selection-contracts-isolation]
#[test]
fn verified_repairs_retain_complete_findings_policy_and_name() {
    use talkbank_model::{
        RuleSelection,
        model::{FileStem, TranscriptName},
        validation::{AlignmentValidation, ReportCoverage},
    };
    use talkbank_transform::splice::FixDiagnosis;
    let parser = TreeSitterParser::new().expect("parser");
    let source = include_str!("../../../../spec/rules/W109/decomposed-media-name.cha");
    let expected = include_str!("../../../../spec/rules/W109/both-precomposed-control.cha");
    let stem = FileStem::from_stem("Schlu\u{0308}ssel").expect("authored stem");
    for alignment in [
        AlignmentValidation::Structure,
        AlignmentValidation::IncludeTierAlignment,
    ] {
        let policy = ReportCoverage::new(RuleSelection::new(), alignment);
        let diagnosis = FixDiagnosis::observe(&parser, source, policy, TranscriptName::Named(stem));
        let complete_codes: Vec<_> = diagnosis
            .diagnostics()
            .iter()
            .map(|finding| finding.code)
            .collect();
        assert!(complete_codes.contains(&ErrorCode::MediaFilenameNonCanonicalUnicode));
        let selected = diagnosis.select(&FixCodeSelection::Only(
            [ErrorCode::MediaFilenameNonCanonicalUnicode]
                .into_iter()
                .collect(),
        ));
        let (_, repairs) = selected.admit().into_parts();
        let verified = repairs
            .expect("repair for the authored header")
            .apply_verified()
            .expect("owned verified repair");
        assert_eq!(verified.bytes().text(), expected);
        assert_eq!(verified.diagnosis().policy(), policy);
        assert_eq!(verified.diagnosis().name(), TranscriptName::Named(stem));
        assert_eq!(
            verified
                .diagnosis()
                .diagnostics()
                .iter()
                .map(|finding| finding.code)
                .collect::<Vec<_>>(),
            complete_codes,
            "selection must not prune the complete baseline"
        );
        // The decomposed stored name still warns after the header is repaired.
        let after = FixDiagnosis::observe(
            &parser,
            verified.bytes().text(),
            verified.diagnosis().policy(),
            verified.diagnosis().name(),
        );
        assert!(
            after
                .findings()
                .any(|finding| finding.code == ErrorCode::MediaFilenameNonCanonicalUnicode)
        );
    }
}

/// Guards: semantic repair requires explicit code and yields the authored spoken control
/// Kind: policy
/// Not a type: FixDiagnosis owns source, model, findings, policy and name; consuming
///   selection/admission/verified application retains that exact owner and only source-bound byte
///   plans can apply. The policy distinction between implicit mechanical selection and explicit
///   semantic intent remains runtime choice.
/// State: [talkbank-parser-tests-catalog-selection-contracts-state]
/// Concurrency: [talkbank-parser-tests-catalog-selection-contracts-isolation]
#[test]
fn explicit_semantic_selection_preserves_the_authored_control() {
    let parser = TreeSitterParser::new().expect("parser");
    let source = talkbank_parser_tests::repo_paths::spec_example(
        "rules/E259/initial-comma-before-one-separating-space.cha",
    );
    let expected = talkbank_parser_tests::repo_paths::spec_example("rules/E259/spoken-control.cha");
    let selected = DiagnosedSource::observe(&parser, &source)
        .into_diagnosis()
        .select(&FixCodeSelection::All);
    assert!(
        selected
            .skipped()
            .iter()
            .any(|skip| skip.code == ErrorCode::CommaAfterNonSpokenContent
                && matches!(skip.reason, SelectionSkip::NeedsCode))
    );
    let (_, repairs) = selected.admit().into_parts();
    assert!(
        repairs.is_none(),
        "implicit selection cannot apply the edit"
    );
    let selected = DiagnosedSource::observe(&parser, &source)
        .into_diagnosis()
        .select(&FixCodeSelection::Only(
            [ErrorCode::CommaAfterNonSpokenContent]
                .into_iter()
                .collect(),
        ));
    let (_, repairs) = selected.admit().into_parts();
    let verified = repairs
        .expect("explicit selection admits the authored repair")
        .apply_verified()
        .expect("verified bytes");
    assert_eq!(verified.bytes().text(), expected);
    assert_eq!(verified.diagnosis().source(), source);
    assert_eq!(verified.bytes().plan().source(), source);
    assert_eq!(verified.bytes().plan().sites().len(), 1);
}

/// Guards: naming E305 still leaves three alternatives unselected
/// Kind: policy
/// Not a type: FixDiagnosis owns source, model, findings, policy and name; consuming
///   selection/admission/verified application retains that exact owner and only source-bound byte
///   plans can apply. Caller code selection does not resolve a semantic repair choice.
/// State: [talkbank-parser-tests-catalog-selection-contracts-state]
/// Concurrency: [talkbank-parser-tests-catalog-selection-contracts-isolation]
#[test]
fn naming_an_ambiguous_code_never_selects_its_alternatives() {
    let parser = TreeSitterParser::new().expect("parser");
    let source = talkbank_parser_tests::repo_paths::spec_example(
        "rules/E305/delete-only-turn-1-s-terminator.cha",
    );
    for naming in [
        FixCodeSelection::All,
        FixCodeSelection::Only([ErrorCode::MissingTerminator].into_iter().collect()),
    ] {
        let selected = DiagnosedSource::observe(&parser, &source)
            .into_diagnosis()
            .select(&naming);
        let skip = selected
            .skipped()
            .iter()
            .find(|skip| skip.code == ErrorCode::MissingTerminator)
            .expect("actual E305");
        let SelectionSkip::Alternatives(choices) = &skip.reason else {
            panic!("choices remain unselected");
        };
        assert_eq!(choices.len(), 3);
        assert!(choices.iter().all(|label| !label.is_empty()));
        let (_, repairs) = selected.admit().into_parts();
        assert!(repairs.is_none(), "an alternative cannot issue a repair");
    }
}

/// Guards: two mechanical deletions preserve exact LF/CRLF source and zero-width splice sites
/// Kind: wire
/// Not a type: FixDiagnosis owns source, model, findings, policy and name; consuming
///   selection/admission/verified application retains that exact owner and only source-bound byte
///   plans can apply. Actual assembled byte output and deletion geometry remain outside plan
///   ownership alone.
/// State: [talkbank-parser-tests-catalog-selection-contracts-state]
/// Concurrency: [talkbank-parser-tests-catalog-selection-contracts-isolation]
#[test]
fn accumulated_mechanical_selection_retains_source_and_deletion_sites() {
    let parser = TreeSitterParser::new().expect("parser");
    let original = talkbank_parser_tests::repo_paths::spec_example(
        "rules/E258/three-commas-require-two-distinct-deletions.cha",
    );
    let control = talkbank_parser_tests::repo_paths::spec_example(
        "rules/E258/a-single-syntactic-break-comma-is-legal.cha",
    );
    for (source, expected) in [
        (original.clone(), control.clone()),
        (
            original.replace('\n', "\r\n"),
            control.replace('\n', "\r\n"),
        ),
    ] {
        let selected = DiagnosedSource::observe(&parser, &source)
            .into_diagnosis()
            .select(&FixCodeSelection::All);
        let (_, repairs) = selected.admit().into_parts();
        let verified = repairs
            .expect("authored mechanical repairs")
            .apply_verified()
            .expect("verified bytes");
        assert_eq!(verified.bytes().text(), expected);
        assert_eq!(verified.diagnosis().source(), source);
        assert_eq!(verified.bytes().plan().source(), source);
        assert_eq!(verified.bytes().plan().sites().len(), 2);
        assert!(
            verified
                .bytes()
                .plan()
                .sites()
                .iter()
                .all(|site| site.spliced().start() == site.spliced().end())
        );
    }
}

/// Guards: Repair diagnosis retains actual EOF after the parser discards a damaged final turn.
/// Kind: boundary
/// Not a type: The source parse retains its observed byte extent. The authored terminal error
///   still requires both a localized E321 and a missing End at the original EOF, although the
///   retained model stops on the previous turn.
/// State: Only the immutable local error fixture, its native CST and a private parser.
/// Concurrency: No filesystem mutation or shared parser.
#[test]
fn repair_diagnosis_keeps_original_eof_after_terminal_rejection() {
    use talkbank_model::validation::{AlignmentValidation, ReportCoverage};
    use talkbank_model::{ErrorCode, RuleSelection, Span, TranscriptName};
    use talkbank_transform::splice::FixDiagnosis;

    let source = include_str!("../../../../spec/rules/E321/unparsable-last-line.cha");
    let parser = talkbank_parser::TreeSitterParser::new().expect("grammar");
    let diagnosis = FixDiagnosis::observe(
        &parser,
        source,
        ReportCoverage::new(
            RuleSelection::new(),
            AlignmentValidation::IncludeTierAlignment,
        ),
        TranscriptName::Anonymous,
    );
    let [rejected, end] = diagnosis.diagnostics() else {
        panic!("terminal and End findings: {:?}", diagnosis.diagnostics());
    };
    assert_eq!(rejected.code, ErrorCode::UnparsableUtterance);
    assert_eq!(end.code, ErrorCode::MissingEndHeader);
    assert_eq!(end.location.span(), Some(Span::at(source.len())));
    assert_eq!(diagnosis.document().utterances().count(), 1);
}
