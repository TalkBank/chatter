//! Source-backed recovery stays invalid through the public model and JSON boundary.
//!
//! Registered once under the canonical validation family. Each contract exercises
//! both peer parsers; native-only transform recovery remains separately selected.

use talkbank_model::{ChatParser, ErrorCollector, WriteChat};

// Test concurrency talkbank-parser-tests-retained-recovery-corpus-isolation: onceLock publishes
// immutable specs. Each peer backend and source case owns its diagnostics and model.

// Test state talkbank-parser-tests-retained-recovery-corpus-state: committed spec bytes are
// admitted into one immutable process snapshot. Native parser results, JSON imports and
// sanitization outcomes are locally owned, with no real mutable external resource.

/// Guards: Angle groups keep their required-annotation invalidity through both native parsers
/// Kind: boundary
/// Not a type: Registered SpecFile owners retain their authored code and example claims in one
///   immutable OnceLock snapshot, and native models retain explicit recovery variants; model JSON
///   no longer imports a recovered file at all. Eight E342 source examples must retain present or
///   missing required annotations through both native parsers with matching model findings.
/// State: [talkbank-parser-tests-retained-recovery-corpus-state]
/// Concurrency: [talkbank-parser-tests-retained-recovery-corpus-isolation]
#[test]
fn bare_angle_groups_retain_model_invalidity_after_json() {
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum RequiredAnnotation {
        Present,
        Missing,
    }
    fn check(parser: &impl ChatParser) {
        use RequiredAnnotation::{Missing, Present};
        use talkbank_model::ErrorCode;
        // The quotation control is held until its CHECK disagreement is
        // ruled on; its missing-annotation mutant stays.
        for (example, expected) in [
            ("rules/E342/an-angle-group-with-no-annotation.cha", Missing),
            (
                "rules/E342/each-nested-scope-has-its-own-annotation.cha",
                Present,
            ),
            (
                "rules/E342/delete-only-the-inner-annotation-inside-a-quotation.cha",
                Missing,
            ),
            (
                "rules/E342/an-annotated-inner-scope-inside-a-phonological-group.cha",
                Present,
            ),
            (
                "rules/E342/delete-only-the-inner-annotation-inside-a-phonological-group.cha",
                Missing,
            ),
            (
                "rules/E342/an-annotated-inner-scope-inside-a-sign-group.cha",
                Present,
            ),
            (
                "rules/E342/delete-only-the-inner-annotation-inside-a-sign-group.cha",
                Missing,
            ),
        ] {
            let source = talkbank_parser_tests::repo_paths::spec_example(example);
            let findings = ErrorCollector::new();
            let file = parser
                .parse_chat_file(&source, 31, &findings)
                .into_option()
                .unwrap();
            let findings = talkbank_model::CompletedDiagnostics::admit(findings.into_vec())
                .expect("native recovery parse completes");
            assert_eq!(
                findings.diagnostics().iter().any(|error| error.is_error()),
                expected == Missing
            );
            {
                let retained = &file;
                let errors = ErrorCollector::new();
                retained.clone().report(
                    talkbank_model::validation::ReportCoverage::new(
                        talkbank_model::RuleSelection::new(),
                        talkbank_model::validation::AlignmentValidation::Structure,
                    ),
                    &errors,
                    talkbank_model::TranscriptName::Anonymous,
                );
                let completed = talkbank_model::CompletedDiagnostics::admit(errors.into_vec())
                    .expect("model validation completes");
                let diagnostics = completed.diagnostics();
                assert_eq!(
                    diagnostics
                        .iter()
                        .any(|error| error.code == ErrorCode::MissingRequiredElement),
                    expected == Missing,
                    "{} {example}: {diagnostics:?}",
                    parser.parser_name()
                );
                if expected == Present {
                    assert!(diagnostics.is_empty());
                }
            }
        }
    }
    check(&talkbank_parser_re2c::Re2cParser::new());
    check(&talkbank_parser::TreeSitterParser::new().unwrap());
}

/// Guards: A joined utterance reports one located, readable missing-newline finding even when
///   recovery retains both turns and defers the absent trailer to validation.
/// Kind: boundary
/// Not a type: RecoverySubtree distinguishes actual ERROR and MISSING nodes, and wrapper
///   admission accounts for structural children. Only the native grammar can establish where a
///   missing newline lands and whether the two authored turns survive the different EOF forms.
///   The emitted message's spacing is an observable presentation contract.
/// State: [talkbank-parser-tests-retained-recovery-corpus-state]
/// Concurrency: [talkbank-parser-tests-retained-recovery-corpus-isolation]
#[test]
fn joined_utterances_keep_inner_recovery_when_end_is_absent() {
    use talkbank_model::{CompletedDiagnostics, ErrorCode, RuleSelection, Span, TranscriptName};

    let fixture = include_str!(
        "../../../../spec/rules/E342/a-joined-utterance-before-a-flattened-final-tier-still-needs.cha"
    );
    let parser = talkbank_parser::TreeSitterParser::new().expect("grammar");
    let boundary = fixture.rfind("*CHI:").expect("second tier start");
    for source in [fixture, fixture.trim_end_matches('\n')] {
        let sink = ErrorCollector::new();
        let file = parser.parse_chat_file_streaming(source, &sink);
        let parsed = CompletedDiagnostics::admit(sink.into_vec()).expect("native parse completed");
        let [finding] = parsed.diagnostics() else {
            panic!("expected only the joined-tier syntax finding: {parsed:?}");
        };
        assert_eq!(finding.code, ErrorCode::MissingRequiredElement);
        assert_eq!(finding.location.span(), Some(Span::new(boundary, boundary)));
        assert_eq!(
            finding.message,
            "Missing required 'newline': the document is incomplete here and was only \
             parsed via tree-sitter recovery (recovery is not validity)"
        );
        let retained: Vec<_> = file
            .utterances()
            .map(|utterance| utterance.main.to_chat())
            .collect();
        assert_eq!(retained, ["*CHI:\thello ?", "*CHI:\tyes ."]);

        let validated = file
            .review_with_policy(RuleSelection::new(), TranscriptName::Anonymous)
            .expect("validation completed");
        let [finding] = validated.diagnostics() else {
            panic!(
                "expected only the missing-trailer finding: {:?}",
                validated.diagnostics()
            );
        };
        assert_eq!(finding.code, ErrorCode::MissingEndHeader);
        let eof = source.len();
        assert_eq!(finding.location.span(), Some(Span::new(eof, eof)));
    }
}

/// Guards: Empty postcodes retain their original source, InvalidPostcode and admission refusal
/// Kind: boundary
/// Not a type: Registered SpecFile owners retain their authored code and example claims in one
///   immutable OnceLock snapshot, and native models retain explicit recovery variants; the
///   recorded recovery refuses even a hand-built ParseProduct with the findings dropped.
///   E363 missing and present controls must preserve one
///   observed postcode in each peer parser, report InvalidPostcode and select UnparsedPostcode
///   refusal only for empty content.
/// State: [talkbank-parser-tests-retained-recovery-corpus-state]
/// Concurrency: [talkbank-parser-tests-retained-recovery-corpus-isolation]
#[test]
fn recognized_empty_postcodes_retain_source_and_invalidity() {
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum ExpectedContent {
        Present,
        Missing,
    }
    fn check(parser: &impl ChatParser) {
        use ExpectedContent::{Missing, Present};
        for (name, expected) in [
            ("rules/E363/a-postcode-of-spaces-only.cha", Missing),
            ("rules/E363/a-postcode-with-content.cha", Present),
            (
                "rules/E363/padding-inside-a-postcode-is-trimmed.cha",
                Present,
            ),
        ] {
            let source = talkbank_parser_tests::repo_paths::spec_example(name);
            let source = source.as_str();
            let findings = ErrorCollector::new();
            let file = parser
                .parse_chat_file(source, 43, &findings)
                .into_option()
                .unwrap();
            let findings = talkbank_model::CompletedDiagnostics::admit(findings.into_vec())
                .expect("native recovery parse completes");
            assert_eq!(
                findings.diagnostics().iter().any(|error| error.is_error()),
                expected == Missing
            );
            // A product assembled by hand with its findings dropped
            // (`ParseProduct`'s variants are public) is refused by the
            // recovery the parse recorded; a control is admitted,
            // validated and sanitized.
            let admission =
                talkbank_model::ErrorFreeChatFile::admit(talkbank_model::ParseProduct::Built {
                    file: file.clone(),
                    diagnostics: Vec::new(),
                });
            match expected {
                Missing => assert!(
                    matches!(
                        admission,
                        Err(talkbank_model::ParseRefusal::UnreportedRecovery(_))
                    ),
                    "{}: the recovery record refuses the product",
                    parser.parser_name()
                ),
                Present => {
                    let valid = admission
                        .expect("a control parses clean")
                        .align()
                        .validated(
                            talkbank_model::RuleSelection::new(),
                            &talkbank_model::NullErrorSink,
                            talkbank_model::model::TranscriptName::Anonymous,
                        )
                        .expect("a control is valid");
                    assert!(
                        talkbank_transform::redact::sanitize(
                            valid,
                            &talkbank_transform::redact::SanitizationPolicy::strict(),
                            &talkbank_model::NullErrorSink,
                        )
                        .is_ok()
                    );
                }
            }

            {
                let retained = &file;
                let postcodes = retained
                    .utterances()
                    .next()
                    .unwrap()
                    .main
                    .content
                    .ending
                    .postcodes();
                assert_eq!(
                    postcodes.len(),
                    1,
                    "{} dropped the observed postcode",
                    parser.parser_name()
                );
                if expected == Missing {
                    assert_eq!(postcodes[0].to_chat_string(), "[+  ]");
                }
                let validation = ErrorCollector::new();
                retained.clone().report(
                    talkbank_model::validation::ReportCoverage::new(
                        talkbank_model::RuleSelection::new(),
                        talkbank_model::validation::AlignmentValidation::Structure,
                    ),
                    &validation,
                    talkbank_model::TranscriptName::Anonymous,
                );
                let completed = talkbank_model::CompletedDiagnostics::admit(validation.into_vec())
                    .expect("model validation completes");
                let errors = completed.diagnostics();
                assert_eq!(
                    errors
                        .iter()
                        .any(|error| error.code == talkbank_model::ErrorCode::InvalidPostcode),
                    expected == Missing,
                    "{} postcode invalidity was lost: {errors:?}",
                    parser.parser_name()
                );
                if expected == Present {
                    assert!(errors.is_empty());
                }
            }
        }
    }
    check(&talkbank_parser_re2c::Re2cParser::new());
    check(&talkbank_parser::TreeSitterParser::new().unwrap());
}

/// Guards: Freecode recovery preserves exact source and depth-local invalidity
/// Kind: boundary
/// Not a type: Registered SpecFile owners retain their authored code and example claims in one
///   immutable OnceLock snapshot, and native models retain explicit recovery variants; the
///   recorded recovery refuses even a hand-built ParseProduct with the findings dropped.
///   Ten E316 freecode controls at different nesting depths
///   must retain the authored empty or note spelling, avoid a fabricated EmptyUtterance and
///   select admission refusal consistently across peer parsers.
/// State: [talkbank-parser-tests-retained-recovery-corpus-state]
/// Concurrency: [talkbank-parser-tests-retained-recovery-corpus-isolation]
#[test]
fn freecode_recovery_preserves_source_and_invalidity_at_every_depth() {
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum ExpectedContent {
        Present,
        Missing,
    }
    fn check(parser: &impl ChatParser) {
        use ExpectedContent::{Missing, Present};
        for (example, expected) in [
            ("rules/E316/a-blank-freecode-on-a-main-tier.cha", Missing),
            ("rules/E316/a-nonempty-freecode-on-a-main-tier.cha", Present),
            (
                "rules/E316/a-blank-freecode-on-a-annotated-angle-group.cha",
                Missing,
            ),
            (
                "rules/E316/a-nonempty-freecode-on-a-annotated-angle-group.cha",
                Present,
            ),
            ("rules/E316/a-blank-freecode-on-a-quotation.cha", Missing),
            ("rules/E316/a-nonempty-freecode-on-a-quotation.cha", Present),
            (
                "rules/E316/a-blank-freecode-on-a-phonological-group.cha",
                Missing,
            ),
            (
                "rules/E316/a-nonempty-freecode-on-a-phonological-group.cha",
                Present,
            ),
            ("rules/E316/a-blank-freecode-on-a-sign-group.cha", Missing),
            (
                "rules/E316/a-nonempty-freecode-on-a-sign-group.cha",
                Present,
            ),
        ] {
            let source = talkbank_parser_tests::repo_paths::spec_example(example);
            let source = source.as_str();
            let findings = ErrorCollector::new();
            let file = parser
                .parse_chat_file(source, 43, &findings)
                .into_option()
                .unwrap();
            let findings = talkbank_model::CompletedDiagnostics::admit(findings.into_vec())
                .expect("native recovery parse completes");
            assert_eq!(
                findings.diagnostics().iter().any(|error| error.is_error()),
                expected == Missing,
                "{} {example}: {:?}",
                parser.parser_name(),
                findings.diagnostics()
            );
            // A product assembled by hand with its findings dropped
            // (`ParseProduct`'s variants are public) is refused by the
            // recovery the parse recorded; a control is admitted,
            // validated and sanitized.
            let admission =
                talkbank_model::ErrorFreeChatFile::admit(talkbank_model::ParseProduct::Built {
                    file: file.clone(),
                    diagnostics: Vec::new(),
                });
            match expected {
                Missing => assert!(
                    matches!(
                        admission,
                        Err(talkbank_model::ParseRefusal::UnreportedRecovery(_))
                    ),
                    "{}: the recovery record refuses the product",
                    parser.parser_name()
                ),
                Present => {
                    let valid = admission
                        .expect("a control parses clean")
                        .align()
                        .validated(
                            talkbank_model::RuleSelection::new(),
                            &talkbank_model::NullErrorSink,
                            talkbank_model::model::TranscriptName::Anonymous,
                        )
                        .expect("a control is valid");
                    assert!(
                        talkbank_transform::redact::sanitize(
                            valid,
                            &talkbank_transform::redact::SanitizationPolicy::strict(),
                            &talkbank_model::NullErrorSink,
                        )
                        .is_ok()
                    );
                }
            }

            {
                let retained = &file;
                let mut codes = Vec::new();
                for utterance in retained.utterances() {
                    talkbank_model::alignment::helpers::walk_content(
                        &utterance.main.content.content,
                        None,
                        &mut |item| {
                            if let talkbank_model::alignment::helpers::ContentItem::Freecode(code) =
                                item
                            {
                                codes.push(code.to_chat_string());
                            }
                        },
                    );
                }
                let spelling = match expected {
                    Missing => "[^  ]",
                    Present => "[^ note]",
                };
                assert_eq!(
                    codes,
                    [spelling],
                    "{} {example} lost freecode source",
                    parser.parser_name()
                );
                let validation = ErrorCollector::new();
                retained.clone().report(
                    talkbank_model::validation::ReportCoverage::new(
                        talkbank_model::RuleSelection::new(),
                        talkbank_model::validation::AlignmentValidation::Structure,
                    ),
                    &validation,
                    talkbank_model::TranscriptName::Anonymous,
                );
                let completed = talkbank_model::CompletedDiagnostics::admit(validation.into_vec())
                    .expect("model validation completes");
                let errors = completed.diagnostics();
                assert_eq!(
                    errors
                        .iter()
                        .any(|e| e.code == talkbank_model::ErrorCode::UnparsableContent),
                    expected == Missing,
                    "{} {example}: {errors:?}",
                    parser.parser_name()
                );
                assert!(
                    !errors
                        .iter()
                        .any(|e| e.code == talkbank_model::ErrorCode::EmptyUtterance)
                );
                if expected == Present {
                    assert!(errors.is_empty());
                }
            }
        }
    }
    check(&talkbank_parser_re2c::Re2cParser::new());
    check(&talkbank_parser::TreeSitterParser::new().unwrap());
}
