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

//! Recovery and diagnostic contracts over specification examples.
//!
//! Each test here reads committed examples under `spec/rules/` and pins a
//! contract the claim tables do not state: what the native recovery tree
//! looks like, which source survives, which sibling tiers stay intact.
//! Whether each example satisfies its claim is the example harness's
//! business (`example_specification.rs`), not this file's.
use talkbank_model::ReadChatFile as _;
use talkbank_model::model::{FileStem, TranscriptName};

use talkbank_model::ErrorCollector;
use talkbank_parser::TreeSitterParser;

#[path = "nested_group_recovery_corpus.rs"]
mod nested_group_recovery_contracts;

#[path = "word_body_recovery_corpus.rs"]
mod word_body_recovery_contracts;

#[path = "retained_recovery_corpus.rs"]
mod retained_recovery_contracts;

#[path = "retained_tier_recovery_corpus.rs"]
mod retained_tier_recovery_contracts;

#[path = "language_declaration_corpus.rs"]
mod language_declaration_contracts;

#[path = "shortened_marker_corpus.rs"]
mod shortened_marker_contracts;

#[path = "participant_recovery_corpus.rs"]
mod participant_recovery_contracts;

#[path = "id_recovery_corpus.rs"]
mod id_recovery_contracts;

#[path = "interposed_word_corpus.rs"]
mod interposed_word_contracts;

// Test concurrency talkbank-parser-tests-validation-error-corpus-isolation: local
// parser/sink/model ownership and immutable source artifacts; no output publication.

// Test state talkbank-parser-tests-validation-error-corpus-state: read-only committed specification
// examples; per-source parse/model reviews retain their findings. Opt-in controls consume the same
// parse after withdrawing only policy computations.

/// Recovery carrier choice is a native producer observation. The policy
/// boundary is that a close reached over an ERROR never becomes the bare
/// shortcut.
/// Guards: malformed code-switch source preserves native slot recovery exact diagnostics and
///   surviving language scope
/// Kind: boundary
/// Not a type: Typed source-bound CST slots retain actual recovery, explicit model recovery
///   variants cannot acquire admitted validity, and ModelReview carries completed findings while
///   withdrawal permits a distinct rule scope without reparsing. Where recovery places the ERROR
///   (before the close or outside the annotation) and source-label extents remain native behavior.
/// State: [talkbank-parser-tests-validation-error-corpus-state]
/// Concurrency: [talkbank-parser-tests-validation-error-corpus-isolation]
#[test]
fn code_switch_annotation_recovery_specs_preserve_native_refusal_and_source() {
    use talkbank_model::ErrorCode;
    use talkbank_model::model::{ContentAnnotation, Descend};
    use talkbank_parser::generated_views::{
        AsRawNode, CodeSwitchAnnotationNode, SourceMember, code_switch_annotation::Choice0,
    };

    #[derive(Debug)]
    enum Native {
        Explicit(&'static str),
        Shortcut,
        ErrorBeforeClose(&'static str),
        OutsideAnnotation,
    }
    enum Verdict {
        Clean,
        Scoped(&'static str),
        GrammarOnly,
    }
    let cases = [
        (
            "explicit-code-switch-annotation-with-a-preceding-comment.cha",
            Native::Explicit("spa"),
            Verdict::Clean,
        ),
        (
            "an-explicit-word-code-switch-marker-with-no-language-code.cha",
            Native::ErrorBeforeClose(":"),
            Verdict::Scoped("[@s:]"),
        ),
        (
            "an-explicit-group-code-switch-marker-with-no-language-code.cha",
            Native::ErrorBeforeClose(":"),
            Verdict::Scoped("[@s:]"),
        ),
        (
            "a-doubled-colon-in-an-explicit-code-switch-annotation.cha",
            Native::ErrorBeforeClose("::spa"),
            Verdict::Scoped("[@s::spa]"),
        ),
        (
            "a-malformed-explicit-code-switch-annotation-after-a-quotatio.cha",
            Native::ErrorBeforeClose(":"),
            Verdict::Scoped("[@s:]"),
        ),
        (
            "a-malformed-explicit-code-switch-annotation-after-an-event.cha",
            Native::ErrorBeforeClose(":"),
            Verdict::Scoped("[@s:]"),
        ),
        (
            "a-malformed-explicit-code-switch-annotation-after-an-action.cha",
            Native::ErrorBeforeClose(":"),
            Verdict::Scoped("[@s:]"),
        ),
        (
            "a-split-language-code-in-a-code-switch-annotation.cha",
            Native::ErrorBeforeClose(":sp a"),
            Verdict::Scoped("[@s:sp a]"),
        ),
        (
            "a-code-switch-annotation-missing-its-closing-bracket.cha",
            Native::OutsideAnnotation,
            Verdict::GrammarOnly,
        ),
        (
            "bare-code-switch-annotation-has-genuine-optional-absence.cha",
            Native::Shortcut,
            Verdict::Clean,
        ),
    ];
    let parser = TreeSitterParser::new().expect("parser");
    let mut failures = Vec::new();
    for (index, native, verdict) in cases {
        let source =
            talkbank_parser_tests::repo_paths::spec_example(&format!("rules/E375/{index}"));
        let parsed = parser.parse_source(&source).expect("native parse");
        let root = parsed.root().expect("producing source");
        let mut carriers = Vec::new();
        for source_node in root.descendants() {
            let source_node = source_node.expect("native readable range");
            let Some(annotation) = source_node.typed::<CodeSwitchAnnotationNode>() else {
                continue;
            };
            let view = talkbank_parser::generated_views::code_switch_annotation::SourceView::of(
                annotation,
            )
            .expect("annotation placement");
            let observed = match view.body().part1() {
                Choice0::Alternative0(SourceMember::Present(_))
                | Choice0::Alternative1(SourceMember::Present(_)) => {
                    let texts: Vec<_> = view
                        .walk()
                        .children()
                        .iter()
                        .filter(|(child, _)| child.raw_node().is_error())
                        .map(|(child, _)| child.text())
                        .collect();
                    if texts.is_empty() {
                        "shortcut".to_owned()
                    } else {
                        format!("error-before-close:{}", texts.concat())
                    }
                }
                Choice0::Alternative2(group) => match group.code() {
                    SourceMember::Present(code) => format!("explicit:{}", code.text()),
                    other @ (SourceMember::Missing(_) | SourceMember::Absent) => {
                        format!("code-recovery:{other:?}")
                    }
                },
                other @ (Choice0::Alternative0(SourceMember::Missing(_) | SourceMember::Absent)
                | Choice0::Alternative1(SourceMember::Missing(_) | SourceMember::Absent)
                | Choice0::Absent) => format!("close-recovery:{other:?}"),
            };
            carriers.push(observed);
        }
        let expected_carriers = match native {
            Native::Explicit(code) => vec![format!("explicit:{code}")],
            Native::Shortcut => vec!["shortcut".to_owned()],
            Native::ErrorBeforeClose(text) => vec![format!("error-before-close:{text}")],
            Native::OutsideAnnotation => Vec::new(),
        };
        if carriers != expected_carriers {
            failures.push(format!("{index}: native {native:?}, got {carriers:?}"));
        }

        let sink = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(&source, &sink);
        let diagnostics = sink.into_vec();
        let diagnostic_codes: Vec<_> = diagnostics.iter().map(|error| error.code).collect();
        let expected_diagnostics: &[ErrorCode] = match verdict {
            Verdict::Clean => &[],
            Verdict::Scoped(_) => &[ErrorCode::ContentAnnotationParseError],
            Verdict::GrammarOnly => &[ErrorCode::UnparsableContent],
        };
        if diagnostic_codes != expected_diagnostics {
            failures.push(format!("{index}: parse diagnostics {diagnostic_codes:?}"));
        }
        let scoped: Vec<_> = diagnostics
            .iter()
            .filter(|error| error.code == ErrorCode::ContentAnnotationParseError)
            .collect();
        match verdict {
            Verdict::Clean => {
                if !diagnostics.is_empty() {
                    failures.push(format!("{index}: clean control {diagnostics:?}"));
                }
                file.clone()
                    .into_editable()
                    .expect("clean fixture")
                    .validate_construction(
                        talkbank_model::RuleSelection::new(),
                        &ErrorCollector::new(),
                        TranscriptName::Anonymous,
                    )
                    .expect("clean control admits the real language scope");
            }
            Verdict::Scoped(spelling) => {
                let labels: Vec<_> = scoped
                    .iter()
                    .map(|error| {
                        let span = error.location.span().expect("located diagnostic");
                        source.get(span.start()..span.end())
                    })
                    .collect();
                if labels != [Some(spelling)] {
                    failures.push(format!("{index}: scoped source labels {labels:?}"));
                }
            }
            Verdict::GrammarOnly => {
                if !scoped.is_empty() {
                    failures.push(format!(
                        "{index}: broader recovery invented E375: {scoped:?}"
                    ));
                }
            }
        }
        if !matches!(verdict, Verdict::Clean) {
            if matches!(verdict, Verdict::GrammarOnly)
                && !diagnostics
                    .iter()
                    .any(|error| error.code == ErrorCode::UnparsableContent)
            {
                failures.push(format!("{index}: grammar recovery lost: {diagnostics:?}"));
            }
            if talkbank_parser_tests::test_error::strict_parse(parser.parse_chat_file(&source))
                .is_ok()
            {
                failures.push(format!("{index}: strict source workflow accepted recovery"));
            }
        }
        let validation = ErrorCollector::new();
        file.report(
            talkbank_model::validation::ReportCoverage::new(
                talkbank_model::RuleSelection::new(),
                talkbank_model::validation::AlignmentValidation::Structure,
            ),
            &validation,
            TranscriptName::Anonymous,
        );
        let validation_errors = validation.into_vec();
        let validation_sites: Vec<_> = validation_errors
            .iter()
            .map(|error| {
                let span = error.location.span().expect("located diagnostic");
                (error.code.to_string(), source.get(span.start()..span.end()))
            })
            .collect();
        // A group's language governs each word: validation diagnoses the
        // two affected word spans, not one annotation-level registry fault.
        let expected_validation = match native {
            Native::Explicit("sp") => vec![
                ("E519".to_owned(), Some("casa")),
                ("E519".to_owned(), Some("azul")),
            ],
            Native::Explicit(_)
            | Native::Shortcut
            | Native::ErrorBeforeClose(_)
            | Native::OutsideAnnotation => Vec::new(),
        };
        if validation_sites != expected_validation {
            failures.push(format!(
                "{index}: registry/validation source sites {validation_sites:?}"
            ));
        }
        let mut switches = Vec::new();
        for utterance in file.utterances() {
            for item in &utterance.main.content.content {
                item.structure().walk(&mut |structure| {
                    for annotation in structure.scoped_annotations() {
                        if let ContentAnnotation::CodeSwitch(_) = annotation {
                            switches.push(annotation.to_string());
                        }
                    }
                    Descend::Into
                });
            }
        }
        let expected_switches = match native {
            Native::Explicit(code) => vec![format!("[@s:{code}]")],
            Native::Shortcut => vec!["[@s]".to_owned()],
            Native::ErrorBeforeClose(_) | Native::OutsideAnnotation => Vec::new(),
        };
        if switches != expected_switches {
            failures.push(format!("{index}: recovered scopes {switches:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Independent syntax faults must survive both recovery and typed validation.
/// Guards: every retained speaker site reports independent length and character faults
/// Kind: boundary
/// Not a type: Typed source-bound CST slots retain actual recovery, explicit model recovery
///   variants cannot acquire admitted validity, and ModelReview carries completed findings while
///   withdrawal permits a distinct rule scope without reparsing. Raw source can violate multiple
///   admission rules at once and must retain both actual findings.
/// State: [talkbank-parser-tests-validation-error-corpus-state]
/// Concurrency: [talkbank-parser-tests-validation-error-corpus-isolation]
#[test]
fn speaker_boundary_specs_report_length_and_ascii_faults_independently() {
    use talkbank_model::ErrorCode;
    let parser = TreeSitterParser::new().expect("parser");
    for (example, length_fault, character_fault) in [
        (
            "rules/E307/seven-ascii-characters-are-within-the-supported-limit.cha",
            false,
            false,
        ),
        (
            "rules/E307/appending-one-ascii-character-exceeds-the-limit.cha",
            true,
            false,
        ),
        (
            "rules/E307/accent-in-the-seventh-character.cha",
            false,
            true,
        ),
        ("rules/E307/eight-characters-with-an-accent.cha", true, true),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(example);
        let sink = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(&source, &sink);
        file.report(
            talkbank_model::validation::ReportCoverage::new(
                talkbank_model::RuleSelection::new(),
                talkbank_model::validation::AlignmentValidation::Structure,
            ),
            &sink,
            TranscriptName::Anonymous,
        );
        let diagnostics = sink.into_vec();
        let mut sites = std::collections::BTreeMap::<(usize, usize), (bool, bool)>::new();
        for error in diagnostics
            .iter()
            .filter(|error| error.code == ErrorCode::InvalidSpeaker)
        {
            let span = error.location.span().expect("located diagnostic");
            let faults = sites.entry((span.start(), span.end())).or_default();
            if error.message.contains("exceeds maximum length") {
                faults.0 = true;
            } else if error.message.contains("contains invalid character") {
                faults.1 = true;
            } else {
                panic!("unclassified speaker finding: {error:?}");
            }
        }
        assert_eq!(
            !sites.is_empty(),
            length_fault || character_fault,
            "example {example}: {diagnostics:?}"
        );
        for (span, faults) in sites {
            assert_eq!(
                faults,
                (length_fault, character_fault),
                "each retained code needs every applicable finding: example {example}, span {span:?}"
            );
        }
    }
}

/// Named rule counts and source spans survive nested traversal and recovery.
/// Guards: E770 counts exact leading bullets while retaining source timing and recovery
/// Kind: boundary
/// Not a type: Typed source-bound CST slots retain actual recovery, explicit model recovery
///   variants cannot acquire admitted validity, and ModelReview carries completed findings while
///   withdrawal permits a distinct rule scope without reparsing. Runtime source placement across
///   nested scopes determines independent diagnostic sites.
/// State: [talkbank-parser-tests-validation-error-corpus-state]
/// Concurrency: [talkbank-parser-tests-validation-error-corpus-isolation]
#[test]
fn leading_bullet_specs_preserve_scope_diagnostics_and_timing() {
    use talkbank_model::ErrorCode;

    let parser = TreeSitterParser::new().expect("parser");
    /// Whether the example parses cleanly or only by recovery.
    #[derive(PartialEq)]
    enum Parse {
        Clean,
        Recovered,
    }
    // Each example, its number of leading-bullet findings, and its parse.
    for (example, expected, parse_kind) in [
        (
            "rules/E770/leading-bullet-before-later-speech.cha",
            1,
            Parse::Clean,
        ),
        (
            "rules/E770/explicit-zero-establishes-nonverbal-material.cha",
            0,
            Parse::Clean,
        ),
        (
            "rules/E770/an-event-establishes-material.cha",
            0,
            Parse::Clean,
        ),
        (
            "rules/E770/a-pause-establishes-timed-material.cha",
            0,
            Parse::Clean,
        ),
        (
            "rules/E770/a-retraced-group-cannot-conceal-a-leading-bullet.cha",
            1,
            Parse::Clean,
        ),
        (
            "rules/E770/material-inside-a-retraced-group-precedes-its-bullet.cha",
            0,
            Parse::Clean,
        ),
        (
            "rules/E770/a-linker-does-not-supply-preceding-material.cha",
            1,
            Parse::Clean,
        ),
        (
            "rules/E770/each-leading-bullet-retains-its-own-invalid-scope.cha",
            2,
            Parse::Clean,
        ),
        (
            "rules/E770/recovered-material-before-a-bullet.cha",
            0,
            Parse::Recovered,
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(example);
        let sink = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(&source, &sink);
        let parse = sink.into_vec();
        assert_eq!(
            parse.is_empty(),
            parse_kind == Parse::Clean,
            "example {example}: {parse:?}"
        );
        let sink = ErrorCollector::new();
        file.report(
            talkbank_model::validation::ReportCoverage::complete(),
            &sink,
            TranscriptName::Named(FileStem::from_stem("leading-bullet").expect("a stem")),
        );
        let diagnostics = sink.into_vec();
        let leading: Vec<_> = diagnostics
            .iter()
            .filter(|error| error.code == ErrorCode::TimingBulletBeforeContent)
            .collect();
        assert_eq!(
            leading.len(),
            expected,
            "example {example}: {diagnostics:?}"
        );
        for (index, error) in leading.iter().enumerate() {
            let span = error.location.span().expect("located diagnostic");
            assert_eq!(
                &source[span.start()..span.end()],
                ["\u{15}100_200\u{15}", "\u{15}200_300\u{15}"][index]
            );
        }
        if parse_kind == Parse::Clean {
            assert_eq!(
                file.unvalidated_text().into_unvalidated_string(),
                source,
                "example {example}"
            );
        }
    }
}

/// Parsing and serialization preserve each timing scope, including invalid tiers.
/// Guards: internal and terminal bullet roles retain exact source serialization
/// Kind: wire
/// Not a type: Typed source-bound CST slots retain actual recovery, explicit model recovery
///   variants cannot acquire admitted validity, and ModelReview carries completed findings while
///   withdrawal permits a distinct rule scope without reparsing. The native grammar must preserve
///   separate timing roles instead of promoting one to another.
/// State: [talkbank-parser-tests-validation-error-corpus-state]
/// Concurrency: [talkbank-parser-tests-validation-error-corpus-isolation]
#[test]
fn bullet_retention_specs_preserve_each_timing_scope() {
    use talkbank_model::model::UtteranceContent;
    let parser = TreeSitterParser::new().expect("parser");
    /// Whether the utterance ends with a terminal bullet.
    #[derive(PartialEq)]
    enum Terminal {
        Bullet,
        None,
    }
    // Each example, its number of internal bullets, and its ending.
    for (example, internal_count, terminal) in [
        (
            "rules/E305/two-trailing-bullets-on-an-unterminated-utterance.cha",
            1,
            Terminal::Bullet,
        ),
        (
            "rules/E305/an-internal-bullet-before-a-terminator-stays-internal.cha",
            1,
            Terminal::None,
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(example);
        let errors = ErrorCollector::new();
        let file = parser.parse_chat_file_streaming(&source, &errors);
        assert!(errors.into_vec().is_empty(), "example {example}");
        let utterance = file.utterances().next().expect("one utterance");
        let content = &utterance.main.content;
        assert_eq!(
            content
                .content
                .iter()
                .filter(|item| matches!(item, UtteranceContent::InternalBullet(_)))
                .count(),
            internal_count,
            "example {example}"
        );
        assert_eq!(
            content.bullet.is_some(),
            terminal == Terminal::Bullet,
            "example {example}"
        );
        assert_eq!(
            file.unvalidated_text().into_unvalidated_string(),
            source,
            "retain every timing scope: example {example}"
        );
    }
}

/// Named spec inputs preserve normalization-side advice without turning
/// canonical equivalence into a filename mismatch or modifying source bytes.
/// Guards: W109 identifies file/media/both Unicode sides without E531 or source rewrite
/// Kind: policy
/// Not a type: Typed source-bound CST slots retain actual recovery, explicit model recovery
///   variants cannot acquire admitted validity, and ModelReview carries completed findings while
///   withdrawal permits a distinct rule scope without reparsing. Exact stored-name metadata and
///   source Unicode spellings determine independent warning prose.
/// State: [talkbank-parser-tests-validation-error-corpus-state]
/// Concurrency: [talkbank-parser-tests-validation-error-corpus-isolation]
#[test]
fn media_normalization_specs_identify_the_noncanonical_side() {
    use talkbank_model::ErrorCode;
    let examples = talkbank_parser_tests::example_claims::ExampleDirectory::rule(
        ErrorCode::MediaFilenameNonCanonicalUnicode,
    )
    .expect("the W109 rule directory");
    let parser = TreeSitterParser::new().expect("parser");
    for (fixture, expected_message) in [
        (
            "decomposed-transcript-name.cha",
            "The file name uses a nonstandard Unicode spelling (such as a letter plus a separate accent mark); rename it to \"Höchste.cha\" using the standard spelling.",
        ),
        (
            "decomposed-media-name.cha",
            "The @Media name uses a nonstandard Unicode spelling (such as a letter plus a separate accent mark); use \"Schlüssel\".",
        ),
        (
            "both-decomposed-in-different-orders.cha",
            "The @Media name uses a nonstandard Unicode spelling (such as a letter plus a separate accent mark); use \"ạ́\". The file name uses a nonstandard Unicode spelling (such as a letter plus a separate accent mark); rename it to \"ạ́.cha\" using the standard spelling.",
        ),
        (
            "both-decomposed-identically.cha",
            "The @Media name uses a nonstandard Unicode spelling (such as a letter plus a separate accent mark); use \"Schlüssel\". The file name uses a nonstandard Unicode spelling (such as a letter plus a separate accent mark); rename it to \"Schlüssel.cha\" using the standard spelling.",
        ),
    ] {
        let row = examples
            .examples()
            .iter()
            .find(|row| row.file().as_os_str() == fixture)
            .expect("canonical normalization example");
        let source = row.read().expect("canonical fixture");
        let errors = ErrorCollector::new();
        let mut file = parser.parse_chat_file_streaming(&source, &errors);
        assert!(errors.into_vec().is_empty(), "clean syntax: {fixture}");
        let errors = ErrorCollector::new();
        file.report(
            talkbank_model::validation::ReportCoverage::complete(),
            &errors,
            row.transcript_name(),
        );
        let diagnostics = errors.into_vec();
        assert!(
            !diagnostics
                .iter()
                .any(|error| error.code == ErrorCode::MediaFilenameMismatch)
        );
        let warnings: Vec<_> = diagnostics
            .iter()
            .filter(|error| error.code == ErrorCode::MediaFilenameNonCanonicalUnicode)
            .collect();
        assert_eq!(warnings.len(), 1, "{fixture}: {diagnostics:?}");
        assert_eq!(warnings[0].message, expected_message);
        assert_eq!(
            file.unvalidated_text().into_unvalidated_string(),
            source,
            "normalization advice is not a repair"
        );
    }
}

/// Parse recovery is a refusal, but must not discard healthy sibling tiers.
/// The unreadable tier itself leaves a marker in its place, which writes no
/// line.
/// Guards: unreadable tier retains its slot marker and one E316 while healthy siblings survive
/// Kind: boundary
/// Not a type: Typed source-bound CST slots retain actual recovery, explicit model recovery
///   variants cannot acquire admitted validity, and ModelReview carries completed findings while
///   withdrawal permits a distinct rule scope without reparsing. Actual malformed body bytes must
///   not fabricate empty data or corrupt adjacent source tiers.
/// State: [talkbank-parser-tests-validation-error-corpus-state]
/// Concurrency: [talkbank-parser-tests-validation-error-corpus-isolation]
#[test]
fn free_text_recovery_specs_preserve_unaffected_sibling_tiers() {
    use talkbank_model::ErrorCode;
    use talkbank_model::model::{DependentTier, WriteChat};
    enum Admission {
        Clean,
        /// The tier, by its line prefix, whose body cannot be read.
        Recovered {
            label: &'static str,
        },
    }
    let parser = TreeSitterParser::new().expect("parser");
    for (example, admission) in [
        (
            "rules/E330/valid-text-in-all-three-free-text-body-dispatch-families.cha",
            Admission::Clean,
        ),
        (
            "rules/E330/insert-a-bare-bullet-opener-only-in-the-comment-body.cha",
            Admission::Recovered { label: "%com:" },
        ),
        (
            "rules/E330/insert-a-bare-bullet-opener-only-in-the-user-defined-body.cha",
            Admission::Recovered { label: "%xnote:" },
        ),
    ] {
        let source = talkbank_parser_tests::repo_paths::spec_example(example);
        let errors = ErrorCollector::new();
        let file = parser.parse_chat_file_streaming(&source, &errors);
        let diagnostics = errors.into_vec();
        let utterance = file.utterances().next().expect("unaffected main tier");
        let labels: Vec<_> = utterance
            .dependent_tiers
            .iter()
            .map(|tier| tier.kind())
            .collect();
        match admission {
            Admission::Clean => {
                assert!(diagnostics.is_empty(), "{diagnostics:?}");
                assert_eq!(labels, ["eng", "com", "xnote"]);
                assert_eq!(file.unvalidated_text().into_unvalidated_string(), source);
            }
            Admission::Recovered { label } => {
                // One E316, at the NAK that does not begin a media bullet.
                let codes: Vec<_> = diagnostics.iter().map(|error| error.code).collect();
                assert_eq!(codes, [ErrorCode::UnparsableContent]);
                let span = diagnostics[0].location.span().expect("located diagnostic");
                assert_eq!(&source[span.start()..span.end()], "\u{15}");
                // Every tier keeps its slot; the damaged one as a marker.
                assert_eq!(labels, ["eng", "com", "xnote"]);
                let start = source.find(label).expect("authored damaged tier");
                let end = start + source[start..].find('\n').expect("tier newline") + 1;
                let kind = label.trim_start_matches('%').trim_end_matches(':');
                let marker = utterance
                    .dependent_tiers
                    .iter()
                    .find_map(|entry| {
                        let DependentTier::UnreadableText(marker) = &entry.tier else {
                            return None;
                        };
                        Some(marker)
                    })
                    .expect("the unreadable tier leaves a marker");
                assert_eq!(marker.label(), kind);
                let located = marker.location().span().expect("located marker");
                assert!(located.start() == start && located.end() <= end);
                assert!(
                    !file
                        .unvalidated_text()
                        .into_unvalidated_string()
                        .contains(label),
                    "the marker writes no line"
                );
                assert!(
                    diagnostics.iter().all(|error| error
                        .location
                        .span()
                        .expect("located diagnostic")
                        .start()
                        >= start
                        && error.location.span().expect("located diagnostic").end() <= end),
                    "{diagnostics:?}"
                );
                // A malformed body is rejected, not rewritten as an empty
                // dependent tier that would acquire a fabricated E756.
                let validation = ErrorCollector::new();
                let mut recovered = file.clone();
                recovered.report(
                    talkbank_model::validation::ReportCoverage::complete(),
                    &validation,
                    TranscriptName::Anonymous,
                );
                assert!(
                    !validation
                        .into_vec()
                        .iter()
                        .any(|error| error.code == ErrorCode::EmptyDependentTier)
                );
                for sibling in utterance
                    .dependent_tiers
                    .iter()
                    .filter(|tier| !label.starts_with(&format!("%{}:", tier.kind())))
                {
                    assert!(
                        source.contains(&sibling.to_chat_string()),
                        "recovery changed a healthy sibling"
                    );
                }
            }
        }
    }
}

/// An empty comment header is empty content, not a recovered body, and must
/// not become a serialized continuation.
/// Guards: empty comment stays explicit empty content while its actual continuation control
///   survives
/// Kind: boundary
/// Not a type: Typed source-bound CST slots retain actual recovery, explicit model recovery
///   variants cannot acquire admitted validity, and ModelReview carries completed findings while
///   withdrawal permits a distinct rule scope without reparsing. Source absence versus written
///   continuation determines different model/diagnostic behavior.
/// State: [talkbank-parser-tests-validation-error-corpus-state]
/// Concurrency: [talkbank-parser-tests-validation-error-corpus-isolation]
#[test]
fn comment_recovery_does_not_invent_continuations() {
    use talkbank_model::model::{EmptyHeader, PlainKind, StructuredKind};
    use talkbank_model::{ErrorCode, Header};

    let parser = TreeSitterParser::new().expect("parser");
    let source = talkbank_parser_tests::repo_paths::spec_example(
        "rules/E342/an-empty-comment-header-cannot-invent-a-continuation.cha",
    );
    let errors = ErrorCollector::new();
    let mut file = parser.parse_chat_file_streaming(&source, &errors);
    let diagnostics = errors.into_vec();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert!(
        file.headers()
            .all(|header| !matches!(header, Header::Comment { .. })),
        "no comment body was written: {}",
        file.unvalidated_text().into_unvalidated_string()
    );
    assert!(file.headers().any(|header| matches!(
        header,
        Header::EmptyContent(EmptyHeader::Plain {
            kind: PlainKind::Structured(StructuredKind::Comment),
            ..
        })
    )));
    assert_eq!(
        file.unvalidated_text().into_unvalidated_string(),
        source,
        "written as authored"
    );
    let utterance = file.utterances().next().expect("healthy sibling utterance");
    assert_eq!(utterance.dependent_tiers.len(), 1);
    assert_eq!(utterance.dependent_tiers[0].kind(), "com");
    let errors = ErrorCollector::new();
    file.report(
        talkbank_model::validation::ReportCoverage::complete(),
        &errors,
        TranscriptName::Anonymous,
    );
    let codes: Vec<_> = errors.into_vec().iter().map(|error| error.code).collect();
    assert!(codes.contains(&ErrorCode::EmptyDependentTier), "{codes:?}");
    assert!(codes.contains(&ErrorCode::EmptyHeaderContent), "{codes:?}");

    let source = talkbank_parser_tests::repo_paths::spec_example(
        "rules/E342/a-written-comment-continuation-remains-content.cha",
    );
    let errors = ErrorCollector::new();
    let file = parser.parse_chat_file_streaming(&source, &errors);
    assert!(errors.into_vec().is_empty());
    assert_eq!(file.unvalidated_text().into_unvalidated_string(), source);
}
