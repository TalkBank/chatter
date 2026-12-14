//! Structured metadata contracts through real document, fragment and wire boundaries.

use talkbank_model::ReadChatFile as _;
use talkbank_model::model::{ChatFile, Header, Line, SemanticEq, TranscriptName};
use talkbank_model::{ChatParser, CompletedDiagnostics, ErrorCode, ErrorCollector, ErrorSink};
use talkbank_parser::TreeSitterParser;
use talkbank_parser::generated_views::{AsRawNode, SourceMember, TypesHeaderNode};
use talkbank_parser_tests::test_error::strict_parse;

use talkbank_parser_tests::repo_paths::spec_example;

fn metadata(header: &Header) -> bool {
    matches!(
        header,
        Header::Languages { .. } | Header::Types(_) | Header::Situation { .. }
    )
}

/// Guards: metadata headers preserve authored Unicode and ordering through CHAT and JSON
/// Kind: wire
/// Not a type: Private admission retains its source record, while CRLF normalization, Unicode payload ordering and JSON omission of parse health depend on the actual byte adapters.
/// State: [diagnostic-corpus-sources]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn metadata_headers_legal_payloads_preserve_order_unicode_and_wire_trust() {
    let parser = TreeSitterParser::new().expect("parser");
    for name in [
        "rules/E316/multilingual-metadata-with-unicode-situation-text.cha",
        "rules/E316/optional-types-comma-whitespace-preserves-the-same-fields.cha",
    ] {
        let original = spec_example(name);
        for newline in ["\n", "\r\n"] {
            let source = original.replace('\n', newline);
            let file = strict_parse(parser.parse_chat_file(&source)).expect("legal metadata");
            let mut seen = Vec::new();
            for header in file.headers() {
                if let Header::Languages { codes } = header {
                    assert_eq!(
                        codes.iter().map(|code| code.as_str()).collect::<Vec<_>>(),
                        ["eng", "fra", "spa"]
                    );
                    seen.push("languages");
                } else if let Header::Types(types) = header {
                    assert_eq!(
                        [
                            types.design.as_str(),
                            types.activity.as_str(),
                            types.group.as_str()
                        ],
                        ["long", "toyplay", "TD"]
                    );
                    seen.push("types");
                } else if let Header::Situation { text } = header {
                    assert_eq!(text.as_ref(), "café α \u{2014} jeu partagé");
                    seen.push("situation");
                }
            }
            assert_eq!(seen, ["languages", "types", "situation"]);
            let wire: ChatFile = talkbank_parser_tests::test_error::json_import(
                &serde_json::to_string(file.document()).expect("wire"),
            )
            .expect("model admission");
            assert!(file.semantic_eq(&wire));
            let errors = ErrorCollector::new();
            let valid = file
                .align()
                .validated(
                    talkbank_model::RuleSelection::new(),
                    &errors,
                    TranscriptName::Anonymous,
                )
                .expect("valid metadata");
            assert!(errors.is_empty());
            let normalized = valid
                .document()
                .unvalidated_text()
                .into_unvalidated_string();
            let reparsed = strict_parse(parser.parse_chat_file(&normalized)).expect("normal form");
            assert!(valid.document().semantic_eq(&reparsed));
            assert_eq!(
                reparsed.unvalidated_text().into_unvalidated_string(),
                normalized,
                "normalization fixed point"
            );
        }
    }
}

// Test concurrency talkbank-parser-tests-metadata-header-corpus-isolation: each test owns its
// parser, source observations and diagnostics. The source artifacts are immutable and no process
// globals are changed.

// Test state talkbank-parser-tests-metadata-header-corpus-state: read-only canonical metadata
// specs and locally owned native parse/CST/model artifacts supply exact bytes. Each newline
// transport reuses its held original; model imports and field-deletion candidates are in memory.

/// Guards: Metadata fragments preserve document payloads and translated full-header ranges
/// Kind: contract
/// Not a type: Source-bound typed slots and range admission distinguish unreadable or missing
///   metadata fields from complete payloads; native parse findings and unknown JSON provenance
///   retain separate authority. Actual Languages/Types/Situation source under LF/CRLF must match
///   whole-document origin shifts and independent header-fragment payloads.
/// State: [talkbank-parser-tests-metadata-header-corpus-state]
/// Concurrency: [talkbank-parser-tests-metadata-header-corpus-isolation]
#[test]
fn metadata_headers_fragments_agree_with_document_payloads_and_rebasing() {
    let parser = TreeSitterParser::new().expect("parser");
    for name in [
        "rules/E316/multilingual-metadata-with-unicode-situation-text.cha",
        "rules/E316/optional-types-comma-whitespace-preserves-the-same-fields.cha",
    ] {
        let original = spec_example(name);
        for newline in ["\n", "\r\n"] {
            let source = original.replace('\n', newline);
            let file = strict_parse(parser.parse_chat_file(&source)).expect("document");
            for origin in [0, 25] {
                let errors = ErrorCollector::new();
                let shifted = ChatParser::parse_chat_file(&parser, &source, origin, &errors)
                    .into_option()
                    .expect("rebased document");
                assert!(errors.is_empty());
                assert!(file.lines().semantic_eq(shifted.lines()));
                let mut compared = 0;
                for (original, rebased) in file.lines().iter().zip(shifted.lines().iter()) {
                    let (Line::Header(header), Line::Header(shifted)) = (original, rebased) else {
                        continue;
                    };
                    let (span, shifted_span) = (header.location(), shifted.location());
                    if !metadata(header.as_ref()) {
                        continue;
                    }
                    assert_eq!(
                        shifted_span.span().expect("located").start(),
                        span.span().expect("located").start() + origin
                    );
                    assert_eq!(
                        shifted_span.span().expect("located").end(),
                        span.span().expect("located").end() + origin
                    );
                    let fragment = &source[span.span().expect("located").start()
                        ..span.span().expect("located").end()];
                    let errors = ErrorCollector::new();
                    let parsed = ChatParser::parse_header(&parser, fragment, origin, &errors)
                        .into_option()
                        .expect("native header fragment");
                    assert!(errors.is_empty(), "{name}: {:?}", errors.to_vec());
                    assert!(header.as_ref().semantic_eq(&parsed));
                    compared += 1;
                }
                assert_eq!(compared, 3, "all three metadata families actually compared");
            }
        }
    }
}

/// Guards: Source-bound Types field deletion reproduces the authored truncation and rejects header
///   construction
/// Kind: contract
/// Not a type: Source-bound typed slots and range admission distinguish unreadable or missing
///   metadata fields from complete payloads; native parse findings and unknown JSON provenance
///   retain separate authority. Typed native design/group ranges must yield exactly the golden
///   truncated source, a real CST error and explicit UnparsableContent without inventing a Types
///   payload.
/// State: [talkbank-parser-tests-metadata-header-corpus-state]
/// Concurrency: [talkbank-parser-tests-metadata-header-corpus-isolation]
#[test]
fn metadata_headers_types_truncation_is_source_owned_and_not_fabricated() {
    let parser = TreeSitterParser::new().expect("parser");
    let source = spec_example("rules/E316/multilingual-metadata-with-unicode-situation-text.cha");
    let errors = ErrorCollector::new();
    let (file, owner) = parser.parse_chat_file_with_source(&source, &errors);
    assert!(errors.is_empty());
    assert!(
        file.headers()
            .any(|header| matches!(header, Header::Types(_)))
    );
    let owner = owner.expect("source owner");
    let mut candidates = Vec::new();
    for node in owner.root().expect("root").descendants() {
        let node = node.expect("readable source");
        let Some(types) = node.typed::<TypesHeaderNode>() else {
            continue;
        };
        let mut cursor = types.raw_node().walk();
        let view =
            talkbank_parser::generated_views::types_header::SourceView::of(types, &mut cursor)
                .expect("types placement");
        let fields = view.body().part2().expect("control type fields");
        let SourceMember::Present(design) = fields.types_design() else {
            panic!("control design")
        };
        let SourceMember::Present(group) = fields.types_group() else {
            panic!("control group")
        };
        assert_eq!(design.source(), source);
        assert_eq!(design.text(), "long");
        assert_eq!(group.text(), "TD");
        let mut candidate = source.clone();
        candidate.replace_range(
            design.raw_node().end_byte()..group.raw_node().end_byte(),
            "",
        );
        candidates.push(candidate);
    }
    assert_eq!(
        candidates,
        [spec_example(
            "rules/E316/truncating-types-after-design-removes-the-required-activity.cha"
        )],
        "authored truncation deletes only the source-bound trailing Types fields"
    );
    let errors = ErrorCollector::new();
    let (mut recovered, owner) = parser.parse_chat_file_with_source(&candidates[0], &errors);
    assert!(
        !recovered
            .headers()
            .any(|header| matches!(header, Header::Types(_))),
        "document recovery cannot invent a complete Types header"
    );
    assert!(
        owner
            .expect("recovery source")
            .root_node()
            .node()
            .has_error()
    );
    assert!(
        errors
            .to_vec()
            .iter()
            .any(|error| error.code == ErrorCode::UnparsableContent)
    );
    // Model checks do not recertify the original bytes. ParseProduct/strict
    // admission above owns the document-level recovery diagnostic.
    recovered.report(
        talkbank_model::validation::ReportCoverage::new(
            talkbank_model::RuleSelection::new(),
            talkbank_model::validation::AlignmentValidation::Structure,
        ),
        &errors,
        TranscriptName::Anonymous,
    );
    CompletedDiagnostics::admit(errors.into_vec()).expect("authored fault is not producer failure");
}

/// Guards: Language syntax and registry faults preserve their producing stage and wire refusal
/// Kind: wire
/// Not a type: Source-bound typed slots and range admission distinguish unreadable or missing
///   metadata fields from complete payloads; ValidChatFile::from_json is the one import door. Four
///   E316/E507/E519 source cases must retain their original error, and their JSON must be refused
///   at the stage of the fault: no import for a header that did not parse, a validation refusal
///   with the same code and no invented producer failure for a registry fault.
/// State: [talkbank-parser-tests-metadata-header-corpus-state]
/// Concurrency: [talkbank-parser-tests-metadata-header-corpus-isolation]
#[test]
fn metadata_headers_language_faults_survive_wire_without_false_validity() {
    enum FaultStage {
        Parse,
        Model,
    }
    let parser = TreeSitterParser::new().expect("parser");
    let spec = talkbank_parser_tests::repo_paths::spec_example;
    for (name, source, code, stage) in [
        (
            "rules/E316/replace-a-language-list-comma-with-a-semicolon.cha",
            spec_example("rules/E316/replace-a-language-list-comma-with-a-semicolon.cha"),
            ErrorCode::UnparsableContent,
            FaultStage::Parse,
        ),
        (
            "rules/E316/duplicate-a-language-list-comma.cha",
            spec_example("rules/E316/duplicate-a-language-list-comma.cha"),
            ErrorCode::EmptyLanguagesHeader,
            FaultStage::Parse,
        ),
        (
            "rules/E507/tab-and-nothing",
            spec("rules/E507/tab-and-nothing.cha"),
            ErrorCode::EmptyLanguagesHeader,
            FaultStage::Parse,
        ),
        (
            "rules/E519/unknown-code-in-languages",
            talkbank_parser_tests::repo_paths::spec_example(
                "rules/E519/unknown-code-in-languages.cha",
            ),
            ErrorCode::InvalidLanguageCode,
            FaultStage::Model,
        ),
    ] {
        let product = parser.parse_chat_file(&source);
        match stage {
            FaultStage::Parse => assert!(
                product.has_error_diagnostics(),
                "{name}: source admission must retain the parse fault"
            ),
            FaultStage::Model => assert!(
                !product.has_error_diagnostics(),
                "{name}: code membership is a model policy"
            ),
        }
        let errors = ErrorCollector::new();
        let talkbank_parser::ParseProduct::Built { file, diagnostics } = product else {
            panic!("these authored faults retain a model")
        };
        for diagnostic in diagnostics {
            errors.report(diagnostic);
        }
        let wire = serde_json::to_string(&file).expect("wire");
        file.clone().report(
            talkbank_model::validation::ReportCoverage::new(
                talkbank_model::RuleSelection::new(),
                talkbank_model::validation::AlignmentValidation::Structure,
            ),
            &errors,
            TranscriptName::Anonymous,
        );
        let completed = CompletedDiagnostics::admit(errors.into_vec()).expect("data fault");
        assert!(
            completed
                .diagnostics()
                .iter()
                .any(|error| error.code == code),
            "{name}: original fault remains explicit"
        );
        // The wire never certifies the fault away: a language header that
        // did not parse has no import, and a registry fault is refused by
        // validation with its own code.
        match (
            talkbank_model::validation::ValidChatFile::from_json(&wire, TranscriptName::Anonymous),
            stage,
        ) {
            (
                Err(talkbank_model::validation::JsonImportRefusal::Recovered(_)),
                FaultStage::Parse,
            ) => {}
            (
                Err(talkbank_model::validation::JsonImportRefusal::Rejected(failure)),
                FaultStage::Model,
            ) => {
                assert!(file.lines().semantic_eq(failure.document().lines()));
                assert!(failure.diagnostics().iter().any(|error| error.code == code));
                assert!(!failure.has_internal_failure());
            }
            (other, _) => panic!("{name}: the wire must refuse the fault by its stage: {other:?}"),
        }
    }
}

/// Guards: Malformed Types atoms retain explicit parse refusal and completed diagnostic evidence
/// Kind: contract
/// Not a type: Source-bound typed slots and range admission distinguish unreadable or missing
///   metadata fields from complete payloads; native parse findings and unknown JSON provenance
///   retain separate authority. The three E316 malformed atom specimens must retain
///   UnparsableContent and fail strict product admission without treating authored invalidity as an
///   internal error.
/// State: [talkbank-parser-tests-metadata-header-corpus-state]
/// Concurrency: [talkbank-parser-tests-metadata-header-corpus-isolation]
#[test]
fn metadata_headers_malformed_types_keep_source_refusal_and_noninternal_diagnostics() {
    let parser = TreeSitterParser::new().expect("parser");
    for name in [
        "rules/E316/internal-whitespace-is-not-an-activity-atom.cha",
        "rules/E316/punctuation-is-not-part-of-a-types-group-atom.cha",
        "rules/E316/unicode-free-text-cannot-extend-a-types-group-atom.cha",
    ] {
        let source = spec_example(name);
        let product = parser.parse_chat_file(&source);
        assert!(
            product.has_error_diagnostics(),
            "{name}: source admission refuses malformed atoms"
        );
        let completed = CompletedDiagnostics::admit(product.diagnostics().to_vec())
            .expect("authored invalidity, not internal failure");
        assert!(
            completed
                .diagnostics()
                .iter()
                .any(|error| error.code == ErrorCode::UnparsableContent)
        );
        assert!(strict_parse(product).is_err());
    }
}
