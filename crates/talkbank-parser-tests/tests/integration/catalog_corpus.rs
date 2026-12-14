//! Mechanical fix proposals from actual canonical spec diagnostics.
#![allow(clippy::expect_used, clippy::panic)]

#[path = "catalog_recovery_contracts.rs"]
mod recovery_contracts;
#[path = "catalog_selection_contracts.rs"]
mod selection_contracts;

use talkbank_model::model::TranscriptName;
use talkbank_model::validation::{AlignmentValidation, ReportCoverage};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::{chat_corpus::ChatCorpus, repo_paths::workspace_root};
use talkbank_transform::splice::{
    BatchSafety, CatalogIneligibility, CatalogResolution, EditProvenance, FixDiagnosis, FixKind,
    admit_edits, apply_edits_verified, mapped_edit_sites,
};

/// Keep observed diagnostics and the recovery model with the exact input used
/// to produce them. A recovered model is not a validity certificate.
struct DiagnosedSource<'a>(FixDiagnosis<'a>);
impl<'a> DiagnosedSource<'a> {
    fn observe(parser: &TreeSitterParser, source: &'a str) -> Self {
        Self::observe_named(parser, source, TranscriptName::Anonymous)
    }
    fn observe_named(parser: &TreeSitterParser, source: &'a str, name: TranscriptName<'a>) -> Self {
        Self(FixDiagnosis::observe(
            parser,
            source,
            ReportCoverage::new(
                talkbank_model::RuleSelection::new(),
                AlignmentValidation::Structure,
            ),
            name,
        ))
    }
    fn into_diagnosis(self) -> FixDiagnosis<'a> {
        self.0
    }
}
impl<'a> std::ops::Deref for DiagnosedSource<'a> {
    type Target = FixDiagnosis<'a>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

// Test concurrency talkbank-parser-tests-catalog-corpus-isolation: read-only spec populations
// supply source identity. Each test owns parser and diagnosis values, and each changed source
// receives its own required semantic review.

// Test state talkbank-parser-tests-catalog-corpus-state: reads immutable canonical source/control
// artifacts and uses locally owned native parsers, diagnoses and output strings. The exact source
// bytes and real grammar results are the remaining admission boundary; no temporary files or
// external processes are created.

/// Guards: Media normalization repairs only its source token and preserves file-only warning
///   refusal
/// Kind: contract
/// Not a type: DiagnosedSource owns FixDiagnosis tying original bytes, recovery model, completed
///   findings and bound catalog offers together; edit admission and verified assembly consume only
///   those source-associated operations. The authored decomposed/composed W109 controls choose the
///   exact replacement bytes and independently adjudicate whether a file-only warning can offer an
///   edit.
/// State: [talkbank-parser-tests-catalog-corpus-state]
/// Concurrency: [talkbank-parser-tests-catalog-corpus-isolation]
#[test]
fn media_normalization_specs_repair_only_the_header_token() {
    use talkbank_model::model::FileStem;
    let parser = TreeSitterParser::new().expect("parser");
    let root = workspace_root().join("spec/rules/W109");
    let input = std::fs::read_to_string(root.join("decomposed-media-name.cha"))
        .expect("decomposed media spec");
    let expected = std::fs::read_to_string(root.join("both-precomposed-control.cha"))
        .expect("canonical media control");
    for stem in ["Schlüssel", "Schlu\u{0308}ssel"] {
        let name = TranscriptName::Named(FileStem::from_stem(stem).expect("a stem"));
        let observed = DiagnosedSource::observe_named(&parser, &input, name);
        let warning = observed
            .findings()
            .find(|e| e.code.as_str() == "W109")
            .expect("normalization warning");
        let proposal = warning
            .catalog()
            .into_offer()
            .expect("source-bound token repair");
        assert!(matches!(proposal.safety(), BatchSafety::Mechanical));
        let (FixKind::Mechanical(edits) | FixKind::Semantic(edits)) = proposal.into_kind() else {
            panic!("mechanical repair");
        };
        let admitted = admit_edits(observed.document(), edits);
        assert!(admitted.skipped().is_empty());
        assert_eq!(admitted.admitted().len(), 1);
        let output =
            apply_edits_verified(&input, admitted.admitted()).expect("byte-preserving repair");
        assert_eq!(output, expected, "no other source bytes may change");
        let repaired = DiagnosedSource::observe_named(&parser, &output, name);
        assert!(!repaired.findings().any(|e| e.code.as_str() == "E531"));
        let remaining = repaired.findings().find(|e| e.code.as_str() == "W109");
        assert_eq!(remaining.is_some(), stem != "Schlüssel");
        if let Some(warning) = remaining {
            assert!(
                matches!(
                    warning.catalog(),
                    CatalogResolution::Ineligible(CatalogIneligibility::MediaToken)
                ),
                "file-only warning must not propose a header edit"
            );
        }
    }
}

/// Guards: Empty-turn deletion refuses dependent ownership and preserves the surviving utterance
/// Kind: contract
/// Not a type: DiagnosedSource owns FixDiagnosis tying original bytes, recovery model, completed
///   findings and bound catalog offers together; edit admission and verified assembly consume only
///   those source-associated operations. The E306 separator-only fixtures distinguish a complete
///   isolated deletion from reattaching or dropping a real dependent tier.
/// State: [talkbank-parser-tests-catalog-corpus-state]
/// Concurrency: [talkbank-parser-tests-catalog-corpus-isolation]
#[test]
fn empty_turn_deletion_never_reassigns_dependent_tiers() {
    use talkbank_transform::splice::EditTarget;
    let parser = TreeSitterParser::new().expect("parser");
    /// Whether the empty turn has a dependent tier of its own.
    enum Dependents {
        None,
        Owned,
    }
    for (name, dependents) in [
        (
            "rules/E306/a-comma-alone-does-not-supply-utterance-content.cha",
            Dependents::None,
        ),
        (
            "rules/E306/dependent-text-does-not-supply-missing-main-tier-content.cha",
            Dependents::Owned,
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(name);
        let observed = DiagnosedSource::observe(&parser, &source);
        let diagnostic = observed
            .findings()
            .find(|error| error.code.as_str() == "E306")
            .expect("separator-only turn diagnosis");
        let resolution = diagnostic.catalog();
        if let Dependents::Owned = dependents {
            assert!(
                matches!(
                    &resolution,
                    CatalogResolution::Ineligible(CatalogIneligibility::DependentTiers)
                ),
                "deletion must not reattach or discard dependent text"
            );
            continue;
        }
        let proposal = resolution
            .into_offer()
            .expect("isolated empty main-tier proposal");
        assert_eq!(proposal.safety(), BatchSafety::Semantic);
        let (FixKind::Mechanical(edits) | FixKind::Semantic(edits)) = proposal.into_kind() else {
            panic!("one semantic deletion");
        };
        let [edit] = edits.as_slice() else {
            panic!("one complete main tier")
        };
        let EditTarget::Replace(span) = edit.target() else {
            panic!("deletion range")
        };
        assert_eq!(&source[span.start()..span.end()], "*CHI:\t, .\n");
        assert!(edit.replacement().as_str().is_empty());
        let admitted = admit_edits(observed.document(), edits);
        assert!(admitted.skipped().is_empty());
        let output = apply_edits_verified(&source, admitted.admitted()).expect("exact deletion");
        let repaired = DiagnosedSource::observe(&parser, &output);
        assert!(
            repaired.diagnostics().is_empty(),
            "{:?}",
            repaired.diagnostics()
        );
        assert_eq!(repaired.document().utterances().count(), 1);
    }
}

/// Guards: Missing End proposals preserve physical newline tokens and respect utterance write
///   limits
/// Kind: contract
/// Not a type: DiagnosedSource owns FixDiagnosis tying original bytes, recovery model, completed
///   findings and bound catalog offers together; edit admission and verified assembly consume only
///   those source-associated operations. The authored E502 source and LF/CRLF/CR transports
///   determine exact insertion bytes and explicit OutsideAnyUtterance refusal.
/// State: [talkbank-parser-tests-catalog-corpus-state]
/// Concurrency: [talkbank-parser-tests-catalog-corpus-isolation]
#[test]
fn missing_end_spec_proposals_preserve_document_boundary_with_or_without_final_newline() {
    use talkbank_transform::splice::{EditTarget, SkipReason};
    let parser = TreeSitterParser::new().expect("parser");
    let fixture = include_str!("../../../../spec/rules/E502/no-end-header.cha");
    let unterminated = fixture.strip_suffix('\n').expect("spec ends with newline");
    for ending in ["\n", "\r\n", "\r"] {
        for (text, replacement) in [
            (fixture, format!("@End{ending}")),
            (unterminated, format!("{ending}@End{ending}")),
        ] {
            let transported = text.replace('\n', ending);
            let source = transported.as_str();
            let observed = DiagnosedSource::observe(&parser, source);
            let findings: Vec<_> = observed.findings().collect();
            let [diagnostic] = findings.as_slice() else {
                panic!(
                    "missing end is the sole defect: {:?}",
                    observed.diagnostics()
                );
            };
            assert_eq!(diagnostic.code.as_str(), "E502");
            let proposal = diagnostic
                .catalog()
                .into_offer()
                .expect("document end repair");
            assert!(matches!(proposal.safety(), BatchSafety::Mechanical));
            let (FixKind::Mechanical(edits) | FixKind::Semantic(edits)) = proposal.into_kind()
            else {
                panic!("document end repair needs no semantic choice");
            };
            let [edit] = edits.as_slice() else {
                panic!("one document-end insertion");
            };
            assert_eq!(edit.target(), &EditTarget::InsertAt(source.len()));
            assert_eq!(edit.replacement().as_str(), replacement);
            // Catalog policy does not grant automatic document-level admission.
            // Preserve the existing utterance-boundary refusal rather than
            // bypassing it merely because the proposal is mechanical.
            let admission = admit_edits(observed.document(), edits);
            assert!(admission.admitted().is_empty());
            let [skipped] = admission.skipped() else {
                panic!("the document-level proposal must be explicitly refused");
            };
            assert_eq!(skipped.reason, SkipReason::OutsideAnyUtterance);
            let output = apply_edits_verified(source, admission.admitted())
                .expect("refused proposal leaves source untouched");
            assert_eq!(output, source);
        }
    }
}

/// Tier order and continuation are grammar structure, not physical-line guesses.
/// This semantic proposal is exercised explicitly, never promoted to batch-safe.
/// Guards: Orphaned GRA repair removes its full structured carrier and refuses duplicate targets
/// Kind: contract
/// Not a type: DiagnosedSource owns FixDiagnosis tying original bytes, recovery model, completed
///   findings and bound catalog offers together; edit admission and verified assembly consume only
///   those source-associated operations. The E604 golden pairs require exact preservation of
///   intervening tiers and continuation ownership; duplicated carriers must refuse as
///   NonUniqueCarrier.
/// State: [talkbank-parser-tests-catalog-corpus-state]
/// Concurrency: [talkbank-parser-tests-catalog-corpus-isolation]
#[test]
fn orphaned_gra_fix_preserves_intervening_tiers_and_removes_continuations() {
    let source = include_str!("../../../../spec/rules/E604/gra-continued-without-mor.cha");
    let expected = include_str!("../../../../spec/rules/E604/no-gra.cha");
    let parser = TreeSitterParser::new().expect("parser");
    let observed = DiagnosedSource::observe(&parser, source);
    let error = observed
        .findings()
        .find(|e| e.code.as_str() == "E604")
        .expect("authored missing MOR diagnostic");
    let proposal = error
        .catalog()
        .into_offer()
        .expect("structured GRA proposal");
    assert_eq!(proposal.safety(), BatchSafety::Semantic);
    let (FixKind::Mechanical(edits) | FixKind::Semantic(edits)) = proposal.into_kind() else {
        panic!("explicit GRA deletion has one target");
    };
    let admitted = admit_edits(observed.document(), edits);
    assert!(
        admitted.skipped().is_empty(),
        "clean syntax, semantic invalidity only"
    );
    let output = apply_edits_verified(source, admitted.admitted()).expect("exact edit");
    assert_eq!(output, expected, "preserve all unrelated bytes");
    let repaired = DiagnosedSource::observe(&parser, &output);
    assert!(
        repaired.diagnostics().is_empty(),
        "{:?}",
        repaired.diagnostics()
    );
    let ambiguous = include_str!("../../../../spec/rules/E604/two-gra-without-mor.cha");
    let observed = DiagnosedSource::observe(&parser, ambiguous);
    let error = observed
        .findings()
        .find(|e| e.code.as_str() == "E604")
        .expect("duplicate orphaned tiers retain missing MOR diagnostic");
    assert!(
        matches!(
            error.catalog(),
            CatalogResolution::Ineligible(CatalogIneligibility::NonUniqueCarrier)
        ),
        "multiple targets must refuse"
    );
}

/// Guards: Canonical mechanical proposals preserve unrelated bytes and reduce their own finding
/// Kind: contract
/// Not a type: DiagnosedSource owns FixDiagnosis tying original bytes, recovery model, completed
///   findings and bound catalog offers together; edit admission and verified assembly consume only
///   those source-associated operations. Actual generated spec bytes must witness repair, refusal,
///   missing-fact nonrepair and both review-only choices; typed provenance alone cannot certify
///   semantic repair success.
/// State: [talkbank-parser-tests-catalog-corpus-state]
/// Concurrency: [talkbank-parser-tests-catalog-corpus-isolation]
#[test]
fn authored_error_specs_exercise_mechanical_catalog_proposals_and_admission() {
    let parser = TreeSitterParser::new().expect("parser");
    let corpus = ChatCorpus::specification().expect("canonical error-spec corpus");
    let mut repaired = 0;
    let mut refused = 0;
    let mut review_required = [0; 2];
    let mut no_proposal = 0;
    let mut missing_fact_witnesses = [0; 2];
    for fixture in corpus.fixtures() {
        let observed = DiagnosedSource::observe(&parser, fixture.source());
        let counts =
            observed
                .findings()
                .fold(std::collections::HashMap::new(), |mut counts, finding| {
                    *counts.entry(finding.code).or_insert(0usize) += 1;
                    counts
                });
        for diagnostic in observed.findings() {
            let resolution = diagnostic.catalog();
            if let Some(index) = [
                talkbank_model::ErrorCode::UndeclaredSpeaker,
                talkbank_model::ErrorCode::MissingRequiredHeader,
            ]
            .iter()
            .position(|code| *code == diagnostic.code)
                && observed.0.parsed_source().is_some()
            {
                assert!(
                    matches!(&resolution, CatalogResolution::Unsupported),
                    "missing facts cannot justify guessed data"
                );
                missing_fact_witnesses[index] += 1;
            }
            let Some(proposal) = resolution.into_offer() else {
                no_proposal += 1;
                continue;
            };
            let edits = match proposal.into_kind() {
                FixKind::Mechanical(edits) => edits,
                FixKind::Semantic(_) => {
                    review_required[0] += 1;
                    continue;
                }
                FixKind::Alternatives(_) => {
                    review_required[1] += 1;
                    continue;
                }
            };
            assert!(!edits.is_empty(), "a fix proposal must request a change");
            assert!(
                edits
                    .iter()
                    .all(|edit| edit.provenance() == &EditProvenance::Diagnostic(diagnostic.code))
            );
            mapped_edit_sites(observed.source(), &edits).unwrap_or_else(|e| {
                panic!(
                    "catalog coordinates {} {}: {e}",
                    fixture.path().display(),
                    diagnostic.code
                )
            });
            let admission = admit_edits(observed.document(), edits);
            if !admission.skipped().is_empty() {
                refused += admission.skipped().len();
                // Never turn a partially admitted proposal into a different fix.
                continue;
            }
            let output = apply_edits_verified(observed.source(), admission.admitted())
                .expect("mechanical proposal preserves all other bytes");
            assert_ne!(
                output,
                observed.source(),
                "admitted repair must not be a no-op"
            );
            let after = DiagnosedSource::observe(&parser, &output);
            let before_count = counts[&diagnostic.code];
            let after_count = after
                .findings()
                .filter(|e| e.code == diagnostic.code)
                .count();
            assert!(
                after_count < before_count,
                "admitted {} repair must reduce its diagnostic count: {} ({before_count} -> {after_count})",
                diagnostic.code,
                fixture.path().display()
            );
            repaired += 1;
        }
    }
    assert!(repaired > 0 && refused > 0 && no_proposal > 0);
    assert!(missing_fact_witnesses.iter().all(|count| *count > 0));
    assert!(
        review_required.iter().all(|count| *count > 0),
        "both nonautomatic policy classes have witnesses"
    );
    eprintln!(
        "catalog corpus: {repaired} admitted repairs, {refused} skipped edits, {review_required:?} review-only proposals, {no_proposal} declines"
    );
}

/// Guards: Only identical duplicate headers offer complete-range deletion within admission policy
/// Kind: contract
/// Not a type: DiagnosedSource owns FixDiagnosis tying original bytes, recovery model, completed
///   findings and bound catalog offers together; edit admission and verified assembly consume only
///   those source-associated operations. Seven E501 declarations determine equality versus conflict
///   and the multiline deletion range; document-header write refusal remains an independent policy.
/// State: [talkbank-parser-tests-catalog-corpus-state]
/// Concurrency: [talkbank-parser-tests-catalog-corpus-isolation]
#[test]
fn duplicate_header_specs_require_identical_declarations_before_proposing_deletion() {
    let parser = TreeSitterParser::new().expect("parser");
    for (name, identical) in [
        ("rules/E501/second-media.cha", true),
        ("rules/E501/second-languages.cha", true),
        ("rules/E501/conflicting-media.cha", false),
        ("rules/E501/languages-in-other-order.cha", false),
        ("rules/E501/identical-pair-then-conflicting.cha", false),
        ("rules/E501/duplicate-with-continuation.cha", true),
        ("rules/E501/differently-spaced-duplicate.cha", false),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(name);
        let observed = DiagnosedSource::observe(&parser, &source);
        let diagnostic = observed
            .findings()
            .find(|error| error.code == talkbank_model::ErrorCode::DuplicateHeader)
            .expect("spec must diagnose the duplicate");
        let resolution = diagnostic.catalog();
        if !identical {
            assert!(
                matches!(
                    &resolution,
                    CatalogResolution::Ineligible(CatalogIneligibility::HeaderConflict)
                ),
                "{name}: conflicting declarations need a user's facts"
            );
            continue;
        }
        let proposal = resolution
            .into_offer()
            .expect("identical declarations retain a proposal");
        assert!(matches!(proposal.safety(), BatchSafety::Mechanical));
        let (FixKind::Mechanical(edits) | FixKind::Semantic(edits)) = proposal.into_kind() else {
            panic!("identical duplicate is deterministic");
        };
        assert_eq!(edits.len(), 1);
        if name == "rules/E501/duplicate-with-continuation.cha" {
            let talkbank_transform::splice::EditTarget::Replace(span) = edits[0].target() else {
                panic!("duplicate header requires replacement of its complete range");
            };
            assert_eq!(
                source.get(span.to_range()),
                Some("@Languages:\teng,\n\tfra\n")
            );
            assert_eq!(edits[0].replacement().as_str(), "");
        }
        mapped_edit_sites(&source, &edits).expect("source-bound complete header range");
        let admission = admit_edits(observed.document(), edits);
        assert!(
            admission.admitted().is_empty(),
            "header write restriction remains intact"
        );
        assert_eq!(admission.skipped().len(), 1);
    }
}

/// Guards: Terminator alternatives repair E305 without splitting CRLF or tainting clean syntax
/// Kind: contract
/// Not a type: DiagnosedSource owns FixDiagnosis tying original bytes, recovery model, completed
///   findings and bound catalog offers together; edit admission and verified assembly consume only
///   those source-associated operations. The three independently chosen terminators must each
///   resolve authored main-tier omissions and preserve physical line endings.
/// State: [talkbank-parser-tests-catalog-corpus-state]
/// Concurrency: [talkbank-parser-tests-catalog-corpus-isolation]
#[test]
fn missing_terminator_spec_alternatives_preserve_line_endings_and_resolve_the_finding() {
    let parser = TreeSitterParser::new().expect("parser");
    // A tier with postcodes but no terminator is not here: the ending type
    // admits no postcode without a terminator, so the parser keeps those
    // postcodes as unreadable content (E316) and there is no terminator
    // omission left to repair.
    for name in [
        "rules/E305/delete-only-turn-1-s-terminator.cha",
        "rules/E305/delete-only-the-first-period.cha",
    ] {
        let original = talkbank_parser_tests::repo_paths::spec_example(name);
        let crlf = talkbank_parser_tests::line_ending::re_ended(&original, "\r\n");
        for source in [original.as_str(), crlf.as_str()] {
            let observed = DiagnosedSource::observe(&parser, source);
            let error = observed
                .findings()
                .find(|error| error.code == talkbank_model::ErrorCode::MissingTerminator)
                .expect("authored missing terminator");
            let proposal = error.catalog().into_offer().expect("terminator choices");
            assert!(matches!(proposal.safety(), BatchSafety::Ambiguous));
            let FixKind::Alternatives(alternatives) = proposal.into_kind() else {
                panic!("the file cannot choose a terminator");
            };
            assert_eq!(alternatives.len(), 3);
            for alternative in alternatives {
                let admission = admit_edits(observed.document(), alternative.edits);
                assert!(admission.skipped().is_empty());
                let changed = apply_edits_verified(source, admission.admitted())
                    .expect("only the proposed insertion changes source");
                assert_eq!(
                    changed.matches("\r\n").count(),
                    source.matches("\r\n").count(),
                    "{name}: insertion must not split a CRLF token"
                );
                let after = DiagnosedSource::observe(&parser, &changed);
                assert!(
                    !after
                        .findings()
                        .any(|error| error.code == talkbank_model::ErrorCode::MissingTerminator),
                    "{name}: chosen terminator must resolve E305: {:?}",
                    after.diagnostics()
                );
                assert!(
                    !after
                        .parsed_source()
                        .expect("source-bound parse")
                        .root_node()
                        .node()
                        .has_error(),
                    "repair must remain structurally parseable"
                );
            }
        }
    }
}

/// Parser rejection and write admission are distinct from clean CST syntax.
/// Guards: A clean CST cannot admit edits through missing MOR terminator recovery taint
/// Kind: contract
/// Not a type: DiagnosedSource owns FixDiagnosis tying original bytes, recovery model, completed
///   findings and bound catalog offers together; edit admission and verified assembly consume only
///   those source-associated operations. The actual E305 MOR source produces clean syntax but
///   parser rejection, so every terminator alternative must retain TaintedUtterance refusal and
///   source bytes.
/// State: [talkbank-parser-tests-catalog-corpus-state]
/// Concurrency: [talkbank-parser-tests-catalog-corpus-isolation]
#[test]
fn missing_mor_terminator_spec_does_not_bypass_tainted_utterance_admission() {
    use talkbank_transform::splice::SkipReason;

    let parser = TreeSitterParser::new().expect("parser");
    let original = std::fs::read_to_string(
        workspace_root().join("spec/rules/E305/delete-only-the-morphology-terminator.cha"),
    )
    .expect("morphology terminator deletion spec");
    let crlf = original.replace('\n', "\r\n");
    for source in [original.as_str(), crlf.as_str()] {
        let observed = DiagnosedSource::observe(&parser, source);
        assert!(
            !observed
                .parsed_source()
                .expect("source-bound parse")
                .root_node()
                .node()
                .has_error()
        );
        let error = observed
            .findings()
            .find(|error| error.code == talkbank_model::ErrorCode::MissingTerminator)
            .expect("the parser rejects missing morphology termination");
        let proposal = error.catalog().into_offer().expect("source-bound proposal");
        assert!(matches!(proposal.safety(), BatchSafety::Ambiguous));
        let FixKind::Alternatives(alternatives) = proposal.into_kind() else {
            panic!("terminator is not an automatic choice");
        };
        assert_eq!(alternatives.len(), 3);
        for alternative in alternatives {
            let admission = admit_edits(observed.document(), alternative.edits);
            assert!(admission.admitted().is_empty());
            assert_eq!(admission.skipped().len(), 1);
            assert_eq!(admission.skipped()[0].reason, SkipReason::TaintedUtterance);
            assert_eq!(
                apply_edits_verified(source, admission.admitted()).expect("no edits"),
                source
            );
        }
    }
}

/// Guards: Initial-comma repairs reproduce authored spoken controls byte for byte
/// Kind: contract
/// Not a type: DiagnosedSource owns FixDiagnosis tying original bytes, recovery model, completed
///   findings and bound catalog offers together; edit admission and verified assembly consume only
///   those source-associated operations. The E259 legal/invalid pairs and both line transports
///   specify exactly which comma can be deleted while preserving speech.
/// State: [talkbank-parser-tests-catalog-corpus-state]
/// Concurrency: [talkbank-parser-tests-catalog-corpus-isolation]
#[test]
fn initial_comma_specs_repair_to_the_spoken_control() {
    let parser = TreeSitterParser::new().expect("parser");
    let control = talkbank_parser_tests::repo_paths::spec_example("rules/E259/spoken-control.cha");
    for name in [
        "rules/E259/initial-comma-before-one-separating-space.cha",
        "rules/E259/initial-comma-before-several-separating-spaces.cha",
    ] {
        let original = talkbank_parser_tests::repo_paths::spec_example(name);
        let crlf_source = original.replace('\n', "\r\n");
        let crlf_control = control.replace('\n', "\r\n");
        for (source, expected) in [
            (original.as_str(), control.as_str()),
            (crlf_source.as_str(), crlf_control.as_str()),
        ] {
            let observed = DiagnosedSource::observe(&parser, source);
            let error = observed
                .findings()
                .find(|error| error.code == talkbank_model::ErrorCode::CommaAfterNonSpokenContent)
                .expect("initial comma diagnosis");
            let proposal = error.catalog().into_offer().expect("semantic proposal");
            assert!(matches!(proposal.safety(), BatchSafety::Semantic));
            let (FixKind::Mechanical(edits) | FixKind::Semantic(edits)) = proposal.into_kind()
            else {
                panic!("one deletion");
            };
            let admission = admit_edits(observed.document(), edits);
            assert!(admission.skipped().is_empty());
            let changed =
                apply_edits_verified(source, admission.admitted()).expect("faithful deletion");
            assert_eq!(changed, expected, "{name}: preserve spoken control exactly");
            let after = DiagnosedSource::observe(&parser, &changed);
            assert!(after.diagnostics().is_empty(), "{:?}", after.diagnostics());
        }
    }
}

/// Guards: Interior-comma repair removes only the diagnosed comma and preserves its separator
/// Kind: contract
/// Not a type: DiagnosedSource owns FixDiagnosis tying original bytes, recovery model, completed
///   findings and bound catalog offers together; edit admission and verified assembly consume only
///   those source-associated operations. Three E259 sources independently require one token
///   deletion and no remaining diagnostics after the actual native reparse.
/// State: [talkbank-parser-tests-catalog-corpus-state]
/// Concurrency: [talkbank-parser-tests-catalog-corpus-isolation]
#[test]
fn interior_comma_specs_preserve_the_following_separator() {
    let parser = TreeSitterParser::new().expect("parser");
    for name in [
        "rules/E259/a-comma-after-an-event.cha",
        "rules/E259/a-comma-glued-to-untranscribed-material.cha",
        "rules/E259/replace-the-only-preceding-spoken-word-with-an-event-inside.cha",
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(name);
        let observed = DiagnosedSource::observe(&parser, &source);
        let error = observed
            .findings()
            .find(|error| error.code == talkbank_model::ErrorCode::CommaAfterNonSpokenContent)
            .expect("comma diagnosis");
        let proposal = error.catalog().into_offer().expect("interior proposal");
        let (FixKind::Mechanical(edits) | FixKind::Semantic(edits)) = proposal.into_kind() else {
            panic!("one deletion");
        };
        let sites = mapped_edit_sites(&source, &edits).expect("bound edits");
        assert_eq!(sites.len(), 1);
        let admission = admit_edits(observed.document(), edits);
        assert!(admission.skipped().is_empty());
        let changed =
            apply_edits_verified(&source, admission.admitted()).expect("faithful deletion");
        assert_eq!(
            changed,
            source.replacen(',', "", 1),
            "{name}: delete only the comma"
        );
        let after = DiagnosedSource::observe(&parser, &changed);
        assert!(
            after.diagnostics().is_empty(),
            "{name}: {:?}",
            after.diagnostics()
        );
    }
}

/// Guards: Duplicate primary-stress repair preserves the independent distinct-stress control
/// Kind: contract
/// Not a type: DiagnosedSource owns FixDiagnosis tying original bytes, recovery model, completed
///   findings and bound catalog offers together; edit admission and verified assembly consume only
///   those source-associated operations. The E244 golden source determines the later duplicate
///   target while unrelated stress remains byte-identical.
/// State: [talkbank-parser-tests-catalog-corpus-state]
/// Concurrency: [talkbank-parser-tests-catalog-corpus-isolation]
#[test]
fn stress_spec_repair_finds_the_later_duplicate_without_moving_other_stress() {
    let parser = TreeSitterParser::new().expect("parser");
    let source = talkbank_parser_tests::repo_paths::spec_example(
        "rules/E244/a-separated-earlier-stress-does-not-hide-a-later-duplicate-r.cha",
    );
    let control = talkbank_parser_tests::repo_paths::spec_example(
        "rules/E244/two-separated-primary-positions-remain-a-separate-policy-que.cha",
    );
    let observed = DiagnosedSource::observe(&parser, &source);
    let error = observed
        .findings()
        .find(|error| error.code == talkbank_model::ErrorCode::ConsecutiveStressMarkers)
        .expect("stress diagnosis");
    let proposal = error
        .catalog()
        .into_offer()
        .expect("duplicate primary stress proposal");
    assert!(matches!(proposal.safety(), BatchSafety::Mechanical));
    let (FixKind::Mechanical(edits) | FixKind::Semantic(edits)) = proposal.into_kind() else {
        panic!("duplicate removal");
    };
    let admission = admit_edits(observed.document(), edits);
    assert!(admission.skipped().is_empty());
    let changed = apply_edits_verified(&source, admission.admitted()).expect("faithful edit");
    assert_eq!(changed, control);
    let after = DiagnosedSource::observe(&parser, &changed);
    assert!(
        !after
            .findings()
            .any(|error| error.code == talkbank_model::ErrorCode::ConsecutiveStressMarkers)
    );
}

/// Guards: Batch comma repair produces exactly the paired single-comma controls
/// Kind: contract
/// Not a type: DiagnosedSource owns FixDiagnosis tying original bytes, recovery model, completed
///   findings and bound catalog offers together; edit admission and verified assembly consume only
///   those source-associated operations. E258 triple-comma examples must yield two distinct
///   nonoverlapping edits whose actual assembly and reparse remove the finding.
/// State: [talkbank-parser-tests-catalog-corpus-state]
/// Concurrency: [talkbank-parser-tests-catalog-corpus-isolation]
#[test]
fn duplicate_comma_specs_batch_distinct_token_deletions() {
    let parser = TreeSitterParser::new().expect("parser");
    for (input, control) in [
        (
            "rules/E258/three-commas-require-two-distinct-deletions.cha",
            "rules/E258/a-single-syntactic-break-comma-is-legal.cha",
        ),
        (
            "rules/E258/three-commas-within-an-annotated-group.cha",
            "rules/E258/single-comma-within-the-same-annotated-group.cha",
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(input);
        let expected = talkbank_parser_tests::repo_paths::spec_example(control);
        let observed = DiagnosedSource::observe(&parser, &source);
        let mut proposed = Vec::new();
        for error in observed
            .findings()
            .filter(|error| error.code == talkbank_model::ErrorCode::ConsecutiveCommas)
        {
            let proposal = error.catalog().into_offer().expect("typed comma proposal");
            assert!(matches!(proposal.safety(), BatchSafety::Mechanical));
            let (FixKind::Mechanical(edits) | FixKind::Semantic(edits)) = proposal.into_kind()
            else {
                panic!("duplicate deletion");
            };
            proposed.extend(edits);
        }
        assert_eq!(
            proposed.len(),
            2,
            "{input}: each extra comma is diagnosed once"
        );
        let admission = admit_edits(observed.document(), proposed);
        assert!(admission.skipped().is_empty());
        let changed = apply_edits_verified(&source, admission.admitted())
            .expect("nonoverlapping token deletions");
        assert_eq!(changed, expected);
        let after = DiagnosedSource::observe(&parser, &changed);
        assert!(after.diagnostics().is_empty(), "{:?}", after.diagnostics());
    }
}

/// Guards: Stress-run policy repairs primary duplicates and declines unapproved stress rewrites
/// Kind: contract
/// Not a type: DiagnosedSource owns FixDiagnosis tying original bytes, recovery model, completed
///   findings and bound catalog offers together; edit admission and verified assembly consume only
///   those source-associated operations. Six E244 authored cases independently select exact control
///   text or explicit NoRepairableToken refusal without changing source.
/// State: [talkbank-parser-tests-catalog-corpus-state]
/// Concurrency: [talkbank-parser-tests-catalog-corpus-isolation]
#[test]
fn stress_run_specs_preserve_controls_and_refuse_unselected_policies() {
    let parser = TreeSitterParser::new().expect("parser");
    for (input, control) in [
        (
            "rules/E244/three-primary-markers-before-a-later-secondary-marker.cha",
            Some("rules/E244/separated-primary-and-secondary-stress.cha"),
        ),
        (
            "rules/E244/duplicate-run-ends-before-a-separated-later-primary-marker.cha",
            Some("rules/E244/two-separated-primary-positions-remain-a-separate-policy-que.cha"),
        ),
        (
            "rules/E244/an-earlier-secondary-marker-does-not-hide-a-primary-duplicat.cha",
            Some("rules/E244/secondary-marker-precedes-a-separated-primary-marker.cha"),
        ),
        (
            "rules/E244/adjacent-mixed-stress-requires-author-judgment.cha",
            None,
        ),
        (
            "rules/E244/secondary-only-duplicates-are-not-primary-stress-repairs.cha",
            None,
        ),
        (
            "rules/E244/two-separated-duplicate-runs-belong-to-one-word-level-findin.cha",
            Some("rules/E244/two-separated-primary-positions-remain-a-separate-policy-que.cha"),
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(input);
        let observed = DiagnosedSource::observe(&parser, &source);
        let mut proposed = Vec::new();
        let errors: Vec<_> = observed
            .findings()
            .filter(|error| error.code == talkbank_model::ErrorCode::ConsecutiveStressMarkers)
            .collect();
        assert_eq!(
            errors.len(),
            1,
            "case {input}: one word-level E244 required"
        );
        for error in errors {
            let resolution = error.catalog();
            if control.is_none() {
                assert!(
                    matches!(
                        &resolution,
                        CatalogResolution::Ineligible(CatalogIneligibility::NoRepairableToken)
                    ),
                    "case {input}: no approved primary repair"
                );
                continue;
            }
            let proposal = resolution.into_offer().expect("primary duplicate proposal");
            assert!(matches!(proposal.safety(), BatchSafety::Mechanical));
            let (FixKind::Mechanical(edits) | FixKind::Semantic(edits)) = proposal.into_kind()
            else {
                panic!("duplicate removal");
            };
            proposed.extend(edits);
        }
        let admission = admit_edits(observed.document(), proposed);
        assert!(admission.skipped().is_empty());
        let changed =
            apply_edits_verified(&source, admission.admitted()).expect("batch of stress repairs");
        if let Some(control) = control {
            let expected = talkbank_parser_tests::repo_paths::spec_example(control);
            assert_eq!(changed, expected, "case {input}: exact paired control");
            let after = DiagnosedSource::observe(&parser, &changed);
            assert!(
                !after
                    .findings()
                    .any(|error| error.code == talkbank_model::ErrorCode::ConsecutiveStressMarkers)
            );
        } else {
            assert_eq!(changed, source, "declined policies leave source unchanged");
        }
    }
}

/// Guards: Marker repairs preserve comments and decline structural notation erasure
/// Kind: contract
/// Not a type: DiagnosedSource owns FixDiagnosis tying original bytes, recovery model, completed
///   findings and bound catalog offers together; edit admission and verified assembly consume only
///   those source-associated operations. The E241 six/two-finding populations distinguish canonical
///   lexical spellings from refused structural markers and require exact paired output.
/// State: [talkbank-parser-tests-catalog-corpus-state]
/// Concurrency: [talkbank-parser-tests-catalog-corpus-isolation]
#[test]
fn marker_specs_preserve_comment_and_structural_word_boundaries() {
    let parser = TreeSitterParser::new().expect("parser");
    let read =
        |name: &str| talkbank_parser_tests::repo_paths::spec_example(&format!("rules/E241/{name}"));
    for (input, control, count) in [
        (
            "shortened-and-miscased-markers-across-all-three-categories.cha",
            Some("canonical-markers-with-unchanged-comment-text.cha"),
            6,
        ),
        (
            "omission-and-shortening-retain-their-structural-notation.cha",
            None,
            2,
        ),
    ] {
        let source = read(input);
        let observed = DiagnosedSource::observe(&parser, &source);
        let diagnostics: Vec<_> = observed
            .findings()
            .filter(|error| error.code == talkbank_model::ErrorCode::IllegalUntranscribed)
            .collect();
        assert_eq!(diagnostics.len(), count);
        let mut proposed = Vec::new();
        for error in diagnostics {
            let resolution = error.catalog();
            if control.is_none() {
                assert!(
                    matches!(
                        &resolution,
                        CatalogResolution::Ineligible(CatalogIneligibility::NoRepairableToken)
                    ),
                    "structural notation must not be erased"
                );
                continue;
            }
            let proposal = resolution.into_offer().expect("whole marker proposal");
            assert!(matches!(proposal.safety(), BatchSafety::Mechanical));
            let (FixKind::Mechanical(edits) | FixKind::Semantic(edits)) = proposal.into_kind()
            else {
                panic!("canonical spelling");
            };
            proposed.extend(edits);
        }
        let admission = admit_edits(observed.document(), proposed);
        assert!(admission.skipped().is_empty());
        let changed =
            apply_edits_verified(&source, admission.admitted()).expect("distinct marker edits");
        if let Some(control) = control {
            let expected = read(control);
            assert_eq!(changed, expected);
            let after = DiagnosedSource::observe(&parser, &changed);
            assert!(after.diagnostics().is_empty(), "{:?}", after.diagnostics());
        } else {
            assert_eq!(changed, source);
        }
    }
}
