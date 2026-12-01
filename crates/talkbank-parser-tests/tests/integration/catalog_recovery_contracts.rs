//! Refusal policy at the boundary between a finding and a safe repair.

use super::DiagnosedSource;
use talkbank_model::ErrorCode;
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::repo_paths::workspace_root;
use talkbank_transform::splice::{FixKind, admit_edits};

/// Finding presence and proposal safety are distinct policy verdicts.
#[derive(Clone, Copy)]
enum ExpectedFinding {
    Absent,
    Proposed,
    Refused,
}

// Test concurrency talkbank-parser-tests-catalog-recovery-contracts-isolation: each candidate owns
// its review and edits. No shared mutable filesystem or process state is required.

// Test state talkbank-parser-tests-catalog-recovery-contracts-state: committed reference/spec
// source bytes are read-only. Native CST, diagnostic binding, edit proposals and verification
// outputs are local immutable observations.

/// Guards: Mixed recovery preserves finding presence and local repair safety
/// Kind: policy
/// Not a type: DiagnosedSource retains the exact candidate source, producing CST, model and
///   findings. Bound findings issue catalog offers, and consuming edit admission decides whether
///   their local carriers are safe. Verified assembly owns unchanged-byte fidelity; recovery
///   elsewhere cannot manufacture a clean local carrier. Fifteen authored duplicate-header, comma,
///   terminator and stress controls must distinguish absent, refused and proposed catalog findings
///   while tainted-turn admission still skips unsafe edits.
/// State: [talkbank-parser-tests-catalog-recovery-contracts-state]
/// Concurrency: [talkbank-parser-tests-catalog-recovery-contracts-isolation]
#[test]
fn mixed_recovery_specs_preserve_findings_without_admitting_unsafe_repairs() {
    let parser = TreeSitterParser::new().expect("parser");
    use ExpectedFinding::{Absent, Proposed, Refused};
    use talkbank_parser_tests::repo_paths::SpecExamplePath;
    for (code, clean, recovered_control, recovered_variant, recovered_finding) in [
        (
            ErrorCode::DuplicateHeader,
            SpecExamplePath::new("rules/E501/second-languages.cha"),
            SpecExamplePath::new("rules/E501/stray-bracket.cha"),
            SpecExamplePath::new("rules/E501/duplicate-and-stray-bracket.cha"),
            Refused,
        ),
        (
            ErrorCode::ConsecutiveCommas,
            SpecExamplePath::new("rules/E258/two-adjacent-commas.cha"),
            SpecExamplePath::new(
                "rules/E258/a-single-comma-does-not-become-duplicate-punctuation-during.cha",
            ),
            SpecExamplePath::new(
                "rules/E258/a-second-comma-is-still-invalid-but-its-recovered-carrier-ca.cha",
            ),
            Refused,
        ),
        (
            ErrorCode::CommaAfterNonSpokenContent,
            SpecExamplePath::new("rules/E259/a-comma-after-an-event.cha"),
            SpecExamplePath::new(
                "rules/E259/spoken-content-still-licenses-a-comma-before-an-unrelated-st.cha",
            ),
            SpecExamplePath::new(
                "rules/E259/replacing-the-licensing-word-with-an-event-retains-the-findi.cha",
            ),
            Refused,
        ),
        (
            ErrorCode::MissingTerminator,
            SpecExamplePath::new("rules/E305/no-terminator.cha"),
            SpecExamplePath::new("rules/E305/stray-bracket-with-terminator.cha"),
            SpecExamplePath::new("rules/E305/stray-bracket-without-terminator.cha"),
            Absent,
        ),
        (
            ErrorCode::ConsecutiveStressMarkers,
            SpecExamplePath::new(
                "rules/E244/three-primary-markers-before-a-later-secondary-marker.cha",
            ),
            SpecExamplePath::new(
                "rules/E244/separated-stress-remains-nonconsecutive-with-a-later-stray-b.cha",
            ),
            SpecExamplePath::new(
                "rules/E244/duplicate-primary-stress-in-a-clean-word-retains-its-local-p.cha",
            ),
            Proposed,
        ),
    ] {
        for (example, recovery, finding) in [
            (clean, false, Proposed),
            (recovered_control, true, Absent),
            (recovered_variant, true, recovered_finding),
        ] {
            let name = example.name();
            let source = example.read();
            let observed = DiagnosedSource::observe(&parser, &source);
            assert_eq!(
                observed
                    .parsed_source()
                    .expect("source-bound parse")
                    .root_node()
                    .node()
                    .has_error(),
                recovery,
                "{name}"
            );
            let mut diagnostics = observed.findings().filter(|error| error.code == code);
            if recovery {
                assert!(
                    !observed.diagnostics().is_empty(),
                    "{name}: recovery is reported"
                );
            }
            match (finding, diagnostics.next()) {
                (Absent, None) => {}
                (Refused, Some(diagnostic)) => {
                    assert!(
                        matches!(
                            diagnostic.catalog(),
                            talkbank_transform::splice::CatalogResolution::Ineligible(
                                talkbank_transform::splice::CatalogIneligibility::RecoveredCarrier
                            )
                        ),
                        "{name}: unsafe carrier"
                    );
                }
                (Proposed, Some(diagnostic)) => {
                    let proposal = diagnostic
                        .catalog()
                        .into_offer()
                        .expect("clean local evidence");
                    if recovery {
                        let (FixKind::Mechanical(edits) | FixKind::Semantic(edits)) =
                            proposal.into_kind()
                        else {
                            panic!("{name}: stress proposal is deterministic");
                        };
                        let admission = admit_edits(observed.document(), edits);
                        assert!(admission.admitted().is_empty(), "{name}: tainted turn");
                        assert!(!admission.skipped().is_empty(), "{name}: retained refusal");
                    }
                }
                (Absent, Some(_)) => panic!("{name}: unexpected finding"),
                (Refused | Proposed, None) => panic!("{name}: missing finding"),
            }
            assert!(
                diagnostics.next().is_none(),
                "{name}: no duplicate findings"
            );
        }
    }
}

/// Guards: Media normalization requires clean local header provenance
/// Kind: policy
/// Not a type: DiagnosedSource retains the exact candidate source, producing CST, model and
///   findings. Bound findings issue catalog offers, and consuming edit admission decides whether
///   their local carriers are safe. Verified assembly owns unchanged-byte fidelity; recovery
///   elsewhere cannot manufacture a clean local carrier. Four W109 recovery controls must permit
///   only the source-bound clean header edit, retain unrelated E316 recovery and exactly match the
///   authored normalized output.
/// State: [talkbank-parser-tests-catalog-recovery-contracts-state]
/// Concurrency: [talkbank-parser-tests-catalog-recovery-contracts-isolation]
#[test]
fn media_normalization_recovery_specs_require_a_clean_header_carrier() {
    use talkbank_model::model::{FileStem, TranscriptName};
    use talkbank_transform::splice::apply_edits_verified;

    let parser = TreeSitterParser::new().expect("parser");
    // spec/rules/W109/transcript-names.toml names all four `Schlüssel`.
    let root = workspace_root().join("spec/rules/W109");
    let name = TranscriptName::Named(FileStem::from_stem("Schlüssel").expect("authored stem"));
    let control =
        std::fs::read_to_string(root.join("precomposed-names-with-unrelated-recovery.cha"))
            .expect("canonical media with unrelated recovery");
    for (fixture, finding) in [
        (
            "precomposed-names-with-unrelated-recovery.cha",
            ExpectedFinding::Absent,
        ),
        (
            "decomposed-media-with-unrelated-recovery.cha",
            ExpectedFinding::Proposed,
        ),
        (
            "precomposed-name-in-a-malformed-media-header.cha",
            ExpectedFinding::Absent,
        ),
        // The malformed carrier (`Schlu\u{308}ssel,, audio`) is unparsable
        // text in the @Media body, kept as an unknown header under both
        // parsers: no filename is modeled, so nothing is found to refuse.
        (
            "decomposed-name-in-a-malformed-media-header.cha",
            ExpectedFinding::Absent,
        ),
    ] {
        let source = std::fs::read_to_string(root.join(fixture)).expect("authored recovery spec");
        let observed = DiagnosedSource::observe_named(&parser, &source, name);
        assert!(
            observed
                .parsed_source()
                .expect("source-bound parse")
                .root_node()
                .node()
                .has_error(),
            "{fixture}"
        );
        assert!(
            observed.findings().any(|e| e.code.as_str() == "E316"),
            "{fixture}: retained recovery diagnostic"
        );
        let warnings: Vec<_> = observed
            .findings()
            .filter(|error| error.code == ErrorCode::MediaFilenameNonCanonicalUnicode)
            .collect();
        match finding {
            ExpectedFinding::Absent => assert!(warnings.is_empty(), "{fixture}"),
            ExpectedFinding::Refused => {
                assert_eq!(warnings.len(), 1, "{fixture}");
                assert!(matches!(
                    warnings[0].catalog(),
                    talkbank_transform::splice::CatalogResolution::Ineligible(
                        talkbank_transform::splice::CatalogIneligibility::RecoveredCarrier
                    )
                ));
            }
            ExpectedFinding::Proposed => {
                assert_eq!(warnings.len(), 1, "{fixture}");
                let proposal = warnings[0]
                    .catalog()
                    .into_offer()
                    .expect("the header, not the entire document, is clean");
                let (FixKind::Mechanical(edits) | FixKind::Semantic(edits)) = proposal.into_kind()
                else {
                    panic!("normalization is a deterministic token edit");
                };
                let admission = admit_edits(observed.document(), edits);
                assert_eq!(admission.admitted().len(), 1);
                assert!(admission.skipped().is_empty());
                let output = apply_edits_verified(&source, admission.admitted())
                    .expect("all other bytes retained");
                assert_eq!(output, control);
                let after = DiagnosedSource::observe_named(&parser, &output, name);
                assert!(
                    after
                        .parsed_source()
                        .expect("source-bound parse")
                        .root_node()
                        .node()
                        .has_error()
                );
                assert!(after.findings().any(|e| e.code.as_str() == "E316"));
                assert!(
                    !after
                        .findings()
                        .any(|e| { e.code == ErrorCode::MediaFilenameNonCanonicalUnicode })
                );
            }
        }
    }
}

/// Guards: Stress findings retain exact clean or recovered word carriers
/// Kind: policy
/// Not a type: DiagnosedSource retains the exact candidate source, producing CST, model and
///   findings. Bound findings issue catalog offers, and consuming edit admission decides whether
///   their local carriers are safe. Verified assembly owns unchanged-byte fidelity; recovery
///   elsewhere cannot manufacture a clean local carrier. Six E244 word-recovery controls must
///   preserve actual standalone-word ranges and diagnostic ownership, offering edits only for clean
///   local carriers and admitting only safe whole-turn output.
/// State: [talkbank-parser-tests-catalog-recovery-contracts-state]
/// Concurrency: [talkbank-parser-tests-catalog-recovery-contracts-isolation]
#[test]
fn stress_word_recovery_specs_separate_typed_findings_from_carrier_safety() {
    use ExpectedFinding::{Absent, Proposed, Refused};
    use talkbank_parser::generated_views::{AsRawNode, StandaloneWordNode};
    use talkbank_transform::splice::apply_edits_verified;

    enum ExpectedCarrier {
        Clean(&'static str),
        Recovered(&'static str),
    }
    use ExpectedCarrier::{Clean, Recovered};

    let parser = TreeSitterParser::new().expect("parser");
    let control = talkbank_parser_tests::repo_paths::spec_example(
        "rules/E244/separated-stress-in-a-complete-shortened-word.cha",
    );
    for (fixture, recovery, finding, carrier) in [
        (
            "rules/E244/separated-stress-in-a-complete-shortened-word.cha",
            false,
            Absent,
            Clean("ˈhelˌl(o)"),
        ),
        (
            "rules/E244/duplicate-primary-stress-in-a-complete-shortened-word.cha",
            false,
            Proposed,
            Clean("ˈˈhelˌl(o)"),
        ),
        (
            "rules/E244/separated-stress-with-a-missing-shortening-close.cha",
            true,
            Absent,
            Clean("ˈhelˌl"),
        ),
        (
            "rules/E244/duplicate-primary-stress-with-a-missing-shortening-close.cha",
            true,
            Proposed,
            Clean("ˈˈhelˌl"),
        ),
        (
            "rules/E244/separated-stress-with-an-interior-shortening-fault.cha",
            true,
            Absent,
            Recovered("ˈhelˌl(o,)"),
        ),
        (
            "rules/E244/duplicate-primary-stress-with-an-interior-shortening-fault.cha",
            true,
            Refused,
            Recovered("ˈˈhelˌl(o,)"),
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(fixture);
        let observed = DiagnosedSource::observe(&parser, &source);
        assert_eq!(
            observed
                .parsed_source()
                .expect("source-bound parse")
                .root_node()
                .node()
                .has_error(),
            recovery,
            "{fixture}"
        );
        if recovery {
            assert!(
                observed.findings().any(|e| e.code.as_str() == "E316"),
                "{fixture}: shortening recovery remains reported"
            );
        } else if matches!(finding, Absent) {
            assert!(
                observed.diagnostics().is_empty(),
                "{fixture}: valid control"
            );
        }
        let root = observed
            .parsed_source()
            .expect("source-bound parse")
            .root()
            .expect("source-bound root");
        let mut words = root.descendants().filter_map(|node| {
            node.expect("source-bound descendant")
                .typed::<StandaloneWordNode>()
        });
        let word = words.next().expect("retained stress-bearing word");
        assert!(words.next().is_none(), "{fixture}: one source word");
        match carrier {
            Clean(text) => {
                assert_eq!(word.text(), text, "{fixture}: complete local carrier");
                assert!(!word.raw_node().has_error(), "{fixture}");
            }
            Recovered(text) => {
                assert_eq!(word.text(), text, "{fixture}: recovery is inside the word");
                assert!(word.raw_node().has_error(), "{fixture}");
            }
        }
        let mut findings = observed
            .findings()
            .filter(|e| e.code == ErrorCode::ConsecutiveStressMarkers);
        match (finding, findings.next()) {
            (Absent, None) => {}
            (Proposed, Some(diagnostic)) => {
                assert_eq!(
                    diagnostic.location.span().expect("located diagnostic"),
                    talkbank_model::Span::new(
                        word.raw_node().start_byte(),
                        word.raw_node().end_byte()
                    ),
                    "{fixture}: finding owns this exact carrier"
                );
                let proposal = diagnostic
                    .catalog()
                    .into_offer()
                    .expect("stress-bearing word retains clean local evidence");
                let (FixKind::Mechanical(edits) | FixKind::Semantic(edits)) = proposal.into_kind()
                else {
                    panic!("{fixture}: stress proposal is deterministic");
                };
                let admission = admit_edits(observed.document(), edits);
                if recovery {
                    assert!(admission.admitted().is_empty(), "{fixture}: tainted turn");
                    assert_eq!(admission.skipped().len(), 1, "{fixture}: retained refusal");
                } else {
                    assert_eq!(admission.admitted().len(), 1, "{fixture}");
                    assert!(admission.skipped().is_empty(), "{fixture}");
                    let output = apply_edits_verified(&source, admission.admitted())
                        .expect("source-bound marker deletion");
                    assert_eq!(output, control, "{fixture}: all other bytes retained");
                    let after = DiagnosedSource::observe(&parser, &output);
                    assert!(
                        after.diagnostics().is_empty(),
                        "{fixture}: repaired control"
                    );
                }
            }
            (Refused, Some(diagnostic)) => {
                assert_eq!(
                    diagnostic.location.span().expect("located diagnostic"),
                    talkbank_model::Span::new(
                        word.raw_node().start_byte(),
                        word.raw_node().end_byte()
                    ),
                    "{fixture}: finding retains this recovered carrier"
                );
                assert!(
                    matches!(
                        diagnostic.catalog(),
                        talkbank_transform::splice::CatalogResolution::Ineligible(
                            talkbank_transform::splice::CatalogIneligibility::RecoveredCarrier
                        )
                    ),
                    "{fixture}: the word itself is recovered"
                );
            }
            (Absent, Some(_)) => panic!("{fixture}: unexpected stress finding"),
            (Proposed | Refused, None) => panic!("{fixture}: missing stress finding"),
        }
        assert!(findings.next().is_none(), "{fixture}: one stress finding");
    }
}
