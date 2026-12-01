//! Public validation boundaries over parsed canonical data and its JSON wire form.

#![allow(clippy::expect_used)]

use talkbank_model::model::{SemanticEq, TranscriptName};
use talkbank_model::{ErrorCode, ErrorCollector, Severity};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::{chat_corpus::ChatCorpus, repo_paths::workspace_root};

/// Spelling diagnostics stream in timestamp order only after numeric admission.
/// Guards: Leading-zero timestamp diagnostics preserve endpoint order and overflow precedence.
/// Kind: boundary
/// Not a type: Parsed source, admitted diagnostic locations and validation owners carry provenance.
///   Distinct selected policies and raw JSON imports still require their own admission. The five
///   E748 byte specimens independently specify start/end multiplicity versus E360 overflow refusal.
/// State: [diagnostic-corpus-sources]
/// Concurrency: none
#[test]
fn leading_zero_specs_preserve_multiplicity_order_and_overflow_precedence() {
    let parser = TreeSitterParser::new().expect("parser");
    for (name, roles, overflow) in [
        (
            "rules/E748/start-with-a-leading-zero.cha",
            &["start"][..],
            false,
        ),
        (
            "rules/E748/end-with-a-leading-zero.cha",
            &["end"][..],
            false,
        ),
        ("rules/E748/bare-zero-control.cha", &[][..], false),
        (
            "rules/E748/both-with-leading-zeros.cha",
            &["start", "end"][..],
            false,
        ),
        ("rules/E748/end-too-large.cha", &[][..], true),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(name);
        let errors = ErrorCollector::new();
        let file = parser.parse_chat_file_streaming(&source, &errors);
        let diagnostics = errors.into_vec();
        if overflow {
            assert_eq!(diagnostics.len(), 1, "{name}");
            assert_eq!(diagnostics[0].code, ErrorCode::InvalidMediaBullet, "{name}");
        } else {
            assert_eq!(diagnostics.len(), roles.len(), "{name}");
            let bullet = file
                .utterances()
                .next()
                .expect("utterance")
                .main
                .content
                .bullet
                .as_ref()
                .and_then(talkbank_model::BulletState::as_parsed)
                .expect("numeric bullet retained");
            for (diagnostic, role) in diagnostics.iter().zip(roles) {
                assert_eq!(diagnostic.code, ErrorCode::LeadingZeroBulletTime, "{name}");
                assert!(
                    diagnostic
                        .message
                        .starts_with(&format!("Bullet {role} time")),
                    "{name}"
                );
                assert_eq!(
                    diagnostic.location.span().expect("located diagnostic"),
                    bullet.location.span().expect("located"),
                    "{name}"
                );
            }
        }
    }
}

/// Deferred legacy codes must not hide the grammar-native rejection contract.
/// Guards: Deleting the speaker emits one located parse error without a fabricated prefix.
/// Kind: boundary
/// Not a type: Parsed source, admitted diagnostic locations and validation owners carry provenance.
///   Distinct selected policies and raw JSON imports still require their own admission. The E304
///   valid/deleted controls determine exact diagnostic codes and source extent after parsing.
/// State: [diagnostic-corpus-sources]
/// Concurrency: none
#[test]
fn missing_speaker_spec_is_rejected_without_inventing_a_prefix_slot() {
    let parser = TreeSitterParser::new().expect("parser");
    for (name, expected) in [
        (
            "rules/E304/no-speaker-code.cha",
            vec![ErrorCode::UnparsableContent],
        ),
        ("rules/E304/speaker-control.cha", vec![]),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(name);
        let errors = ErrorCollector::new();
        let _file = parser.parse_chat_file_streaming(&source, &errors);
        let diagnostics = errors.into_vec();
        assert_eq!(
            diagnostics
                .iter()
                .map(|error| error.code)
                .collect::<Vec<_>>(),
            expected,
            "{name}"
        );
        for error in diagnostics {
            assert_eq!(error.severity(), talkbank_model::Severity::Error);
            assert!((error.location.span().expect("located diagnostic").end()) <= source.len());
        }
    }
}

/// Underline policy is utterance-wide, including replacement targets; the
/// shared traversal must preserve the authored marker's diagnostic location.
/// Guards: Underline pairing reports the exact unmatched marker bytes.
/// Kind: policy
/// Not a type: Parsed source, admitted diagnostic locations and validation owners carry provenance.
///   Distinct selected policies and raw JSON imports still require their own admission. The paired
///   and unmatched E356/E357 controls adjudicate begin/end policy and original two-byte marker
///   extent.
/// State: [diagnostic-corpus-sources]
/// Concurrency: none
#[test]
fn underline_specs_preserve_pairing_and_marker_locations() {
    let parser = TreeSitterParser::new().expect("parser");
    for (name, expected) in [
        ("rules/E356/balanced-word-internal-control.cha", None),
        (
            "rules/E356/balanced-standalone-markers-inside-an-annotated-group.cha",
            None,
        ),
        (
            "rules/E356/balanced-underline-inside-nested-replacement-text.cha",
            None,
        ),
        (
            "rules/E356/remove-the-closing-word-internal-marker.cha",
            Some(ErrorCode::UnmatchedUnderlineBegin),
        ),
        (
            "rules/E356/unmatched-marker-inside-an-annotated-group.cha",
            Some(ErrorCode::UnmatchedUnderlineBegin),
        ),
        (
            "rules/E356/delete-the-standalone-closing-marker-inside-the-group.cha",
            Some(ErrorCode::UnmatchedUnderlineBegin),
        ),
        (
            "rules/E356/delete-the-closing-underline-marker-in-nested-replacement-te.cha",
            Some(ErrorCode::UnmatchedUnderlineBegin),
        ),
        (
            "rules/E357/remove-the-opening-word-internal-marker.cha",
            Some(ErrorCode::UnmatchedUnderlineEnd),
        ),
        (
            "rules/E357/unmatched-marker-inside-an-annotated-group.cha",
            Some(ErrorCode::UnmatchedUnderlineEnd),
        ),
        (
            "rules/E357/delete-the-standalone-opening-marker-inside-the-group.cha",
            Some(ErrorCode::UnmatchedUnderlineEnd),
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(name);
        let errors = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(&source, &errors);
        assert!(errors.is_empty(), "{name}");
        file.report(
            talkbank_model::validation::ReportCoverage::new(
                talkbank_model::RuleSelection::new(),
                talkbank_model::validation::AlignmentValidation::Structure,
            ),
            &errors,
            TranscriptName::Anonymous,
        );
        let diagnostics = errors.into_vec();
        assert_eq!(diagnostics.len(), usize::from(expected.is_some()), "{name}");
        for diagnostic in diagnostics {
            assert_eq!(Some(diagnostic.code), expected, "{name}");
            let marker = if diagnostic.code == ErrorCode::UnmatchedUnderlineBegin {
                "\u{2}\u{1}"
            } else {
                "\u{2}\u{2}"
            };
            let span = diagnostic.location.span().expect("located diagnostic");
            assert_eq!(&source[span.start()..span.end()], marker, "{name}");
        }
    }
}

/// An absent SES field is not an unsupported comma-only value; neither state
/// may be silently replaced with a recognized demographic value.
/// Guards: Absent SES and a comma payload remain different model states.
/// Kind: boundary
/// Not a type: Parsed source, admitted diagnostic locations and validation owners carry provenance.
///   Distinct selected policies and raw JSON imports still require their own admission. The E546
///   controls independently specify None versus Unsupported comma and the exact validation outcome.
/// State: [diagnostic-corpus-sources]
/// Concurrency: none
#[test]
fn ses_specs_distinguish_absent_from_unsupported_separator() {
    use talkbank_model::model::SesValue;
    let parser = TreeSitterParser::new().expect("parser");
    for (name, expected) in [
        ("rules/E546/empty-field.cha", None),
        ("rules/E546/comma-alone.cha", Some(",")),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(name);
        let errors = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(&source, &errors);
        assert!(errors.is_empty(), "{name}");
        let ids: Vec<_> = file.id_headers().collect();
        assert_eq!(ids.len(), 1);
        match (&ids[0].ses, expected) {
            (None, None) => {}
            (Some(SesValue::Unsupported(text)), Some(expected)) => assert_eq!(text, expected),
            observed => panic!("unexpected SES state in {name}: {observed:?}"),
        }
        file.report(
            talkbank_model::validation::ReportCoverage::new(
                talkbank_model::RuleSelection::new(),
                talkbank_model::validation::AlignmentValidation::Structure,
            ),
            &errors,
            TranscriptName::Anonymous,
        );
        let diagnostics = errors.into_vec();
        assert_eq!(diagnostics.len(), usize::from(expected.is_some()), "{name}");
        for diagnostic in diagnostics {
            assert_eq!(diagnostic.code, ErrorCode::UnsupportedSesValue);
        }
    }
}

/// A birth header with no date parses as empty content that keeps the
/// participant it names (not a dropped header or a fabricated date), and
/// validation refuses it with the one empty-header rule.
/// Guards: An empty qualified birth header retains CHI and has no invented date.
/// Kind: boundary
/// Not a type: Parsed source, admitted diagnostic locations and validation owners carry provenance.
///   Distinct selected policies and raw JSON imports still require their own admission. The E553
///   bytes must become EmptyContent and report exactly E553 on model validation.
/// State: [diagnostic-corpus-sources]
/// Concurrency: none
#[test]
fn empty_birth_header_spec_keeps_its_participant_and_is_refused() {
    use talkbank_model::model::{EmptyHeader, Header, QualifiedKind};
    let source =
        std::fs::read_to_string(workspace_root().join("spec/rules/E553/empty-birth-of.cha"))
            .expect("canonical empty birth header");
    let parser = TreeSitterParser::new().expect("parser");
    let errors = ErrorCollector::new();
    let mut file = parser.parse_chat_file_streaming(&source, &errors);
    assert!(errors.is_empty());
    let births: Vec<_> = file
        .headers()
        .filter_map(|header| {
            if let Header::EmptyContent(EmptyHeader::Qualified {
                kind: QualifiedKind::Birth,
                participant,
                ..
            }) = header
            {
                Some(participant)
            } else if let Header::Birth { .. } = header {
                panic!("an empty birth header has no date to model")
            } else {
                None
            }
        })
        .collect();
    assert_eq!(births.len(), 1);
    assert_eq!(births[0].as_str(), "CHI");
    file.report(
        talkbank_model::validation::ReportCoverage::new(
            talkbank_model::RuleSelection::new(),
            talkbank_model::validation::AlignmentValidation::Structure,
        ),
        &errors,
        TranscriptName::Anonymous,
    );
    let codes: Vec<_> = errors
        .into_vec()
        .into_iter()
        .map(|error| error.code.to_string())
        .collect();
    assert_eq!(codes, ["E553"]);
}

/// Optional linker policy and diagnostic locations stay source-bound across
/// quotation attribution, first-turn completion, and interruption consumption.
/// Guards: Strict linker selection preserves lifecycle diagnostics and original turn locations.
/// Kind: contract
/// Not a type: Parsed source, admitted diagnostic locations and validation owners carry provenance.
///   Exact source outcomes depend on speaker chronology, the selected policy, and the recorded
///   turn at which a mixed ending occurs. Source attachment must select the diagnosed turn.
/// State: [diagnostic-corpus-sources]
/// Concurrency: none
#[test]
fn linker_specs_bind_lifecycle_locations_and_selected_policy() {
    use talkbank_model::RuleSelection;
    let parser = TreeSitterParser::new().expect("parser");
    for (name, code, turn, strict_count) in [
        (
            "rules/E344/another-speaker-does-not-sever-the-preceding-quotation.cha",
            ErrorCode::InvalidContentAnnotationNesting,
            2,
            0,
        ),
        (
            "rules/E344/ordinary-same-speaker-speech-severs-the-preceding-quotation.cha",
            ErrorCode::InvalidContentAnnotationNesting,
            2,
            1,
        ),
        (
            "rules/E341/quotation-follows-sequence-cannot-switch-to-a-quotation-prec.cha",
            ErrorCode::UnbalancedQuotationCrossUtterance,
            3,
            1,
        ),
        (
            "rules/E346/an-attribution-belongs-to-its-own-speaker.cha",
            ErrorCode::UnmatchedContentAnnotationEnd,
            0,
            1,
        ),
        (
            "rules/E351/a-self-completion-with-no-earlier-turn.cha",
            ErrorCode::SelfCompletionWithoutEarlierTurn,
            0,
            1,
        ),
        (
            "rules/E352/a-self-completion-after-a-complete-utterance.cha",
            ErrorCode::SelfCompletionWithoutInterruption,
            1,
            1,
        ),
        (
            "rules/E352/a-resumed-turn-can-be-interrupted-again-before-its-next-comp.cha",
            ErrorCode::SelfCompletionWithoutInterruption,
            4,
            0,
        ),
        (
            "rules/E352/an-already-consumed-interruption-cannot-satisfy-another-self.cha",
            ErrorCode::SelfCompletionWithoutInterruption,
            4,
            1,
        ),
        (
            "rules/E354/other-completion-follows-an-explicitly-trailing-off-turn.cha",
            ErrorCode::OtherCompletionWithoutTrailingOff,
            1,
            0,
        ),
        (
            "rules/E354/deleting-the-trailing-off-terminator-does-not-authorize-othe.cha",
            ErrorCode::OtherCompletionWithoutTrailingOff,
            1,
            1,
        ),
        (
            "rules/E354/ca-terminator-exemption-does-not-invent-trailing-off-evidenc.cha",
            ErrorCode::OtherCompletionWithoutTrailingOff,
            1,
            1,
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(name);
        let parse_errors = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(&source, &parse_errors);
        assert!(parse_errors.is_empty(), "{name}");
        let target_span = file
            .utterances()
            .nth(turn)
            .expect("target turn")
            .main
            .location;
        if code == ErrorCode::OtherCompletionWithoutTrailingOff {
            // The control has a real trailing-off token. Both deletion cases
            // have typed absence, including CA's accepted omission.
            let predecessor = file.utterances().next().expect("preceding turn");
            assert_eq!(
                predecessor.main.content.terminator.is_none(),
                strict_count == 1
            );
        }
        let index = talkbank_model::SourceIndex::new(&source);
        for (rules, expected_count) in [
            (RuleSelection::new(), 0),
            (RuleSelection::new().with_strict_linkers(), strict_count),
        ] {
            let errors = ErrorCollector::new();
            file.report(
                talkbank_model::validation::ReportCoverage::new(
                    rules,
                    talkbank_model::validation::AlignmentValidation::Structure,
                ),
                &errors,
                TranscriptName::Anonymous,
            );
            let diagnostics = errors.into_vec();
            let selected: Vec<_> = diagnostics
                .iter()
                .filter(|error| error.code == code)
                .collect();
            assert_eq!(selected.len(), expected_count, "{name} under {rules:?}");
            for error in selected {
                assert_eq!(
                    error.location.span().expect("located diagnostic"),
                    target_span.span().expect("located"),
                    "{name}"
                );
                assert!(
                    error.context.is_none(),
                    "{name}: AST-only linker checks must not fabricate source snippets"
                );
                let display = talkbank_model::SourceDiagnostic::with_index(error.clone(), &index);
                // Presentation expands tabs, so its snippet is not byte-identical
                // to the source. The attached location stays source-relative.
                display.context().expect("source-owned linker presentation");
                assert_eq!(
                    display
                        .location()
                        .expect("source-owned linker location")
                        .span()
                        .expect("located diagnostic"),
                    target_span.span().expect("located"),
                    "{name}: checked attachment must select the actual utterance",
                );
            }
        }
    }
}

/// Guards: Validated reference models round-trip through public JSON. Releasing a validation
///   outcome preserves authored data, and rejected examples distinguish invalidity from an
///   incomplete parse provenance in their presentation.
/// Kind: contract
/// Not a type: Parsed source, admitted diagnostic locations and validation owners carry provenance.
///   Independent JSON import still makes its own admission decision. The reference and diagnostics
///   corpora supply real accepted wire bytes and the distinct flags and text for invalid and incomplete cases.
/// State: [diagnostic-corpus-sources]
/// Concurrency: none
#[test]
fn canonical_validation_proofs_preserve_output_but_not_wire_authority() {
    use talkbank_model::NullErrorSink;
    let parser = TreeSitterParser::new().expect("parser");
    let mut accepted = 0;
    let mut rejected = [0; 2];
    let mut wire_reimported = 0;
    for corpus in [ChatCorpus::reference(), ChatCorpus::specification()] {
        let corpus = corpus.expect("canonical corpus");
        for fixture in corpus.fixtures() {
            let parsed = parser.parse_chat_file_streaming(fixture.source(), &ErrorCollector::new());
            // This is model admission only. It does not erase the independent
            // obligation to reject source parsing errors in a file pipeline.
            let original_wire = serde_json::to_value(&parsed).expect("original model wire");
            // A recovered parse has no editable model, so it never reaches
            // model admission.
            let Ok(parsed) = parsed.into_editable() else {
                continue;
            };
            match parsed.validate_construction(
                talkbank_model::RuleSelection::new(),
                &NullErrorSink,
                TranscriptName::Anonymous,
            ) {
                Ok(proof) => {
                    let wire = serde_json::to_string(&proof).expect("accepted model serialization");
                    // A proof never holds a line that did not parse (construction
                    // admission refuses one), so its JSON always imports back as a
                    // valid transcript: the route that once let a recovered
                    // `@ID` reach a proof whose JSON `from_json` refused is closed.
                    let reimported = talkbank_model::validation::ValidChatFile::from_json(
                        &wire,
                        TranscriptName::Anonymous,
                    )
                    .expect("a valid file's JSON imports as a valid file");
                    assert!(reimported.document().semantic_eq(proof.document()));
                    wire_reimported += 1;
                    let editable = proof.into_unchecked();
                    assert!(
                        serde_json::to_value(&editable).expect("returned model wire")
                            == original_wire,
                        "consuming proof retains authored content"
                    );

                    accepted += 1;
                }
                Err(failure) => {
                    let incomplete = failure.has_incomplete_parse();
                    let message = failure.to_string();
                    assert!(
                        !failure.has_internal_failure(),
                        "canonical source must not fail internally"
                    );
                    assert!(message.starts_with(if incomplete {
                        "model validation incomplete"
                    } else {
                        "model validation failed"
                    }));
                    assert_eq!(
                        message.contains(": unknown or recovered parse provenance"),
                        incomplete
                    );
                    for diagnostic in failure.diagnostics() {
                        assert!(
                            message.contains(&format!(
                                "\n  {} {}",
                                diagnostic.code.as_str(),
                                diagnostic.message
                            )),
                            "{}: rejection presentation retains every diagnostic",
                            fixture.path().display()
                        );
                    }
                    let editable = failure.into_unchecked();
                    assert!(
                        serde_json::to_value(&editable).expect("returned model wire")
                            == original_wire,
                        "repair admission retains rejected content"
                    );
                    rejected[usize::from(incomplete)] += 1;
                }
            }
        }
    }
    eprintln!(
        "canonical proof transport accepted={accepted} invalid={} incomplete={} wire_reimported={wire_reimported}",
        rejected[0], rejected[1]
    );
    assert!(
        accepted > 0 && wire_reimported > 0 && rejected.iter().all(|count| *count > 0),
        "canonical witnesses required: accepted={accepted}, wire_reimported={wire_reimported}, rejected={rejected:?}"
    );
}

#[path = "validation_provenance_corpus.rs"]
mod provenance;
