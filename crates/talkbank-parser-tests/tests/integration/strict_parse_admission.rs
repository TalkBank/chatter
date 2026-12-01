//! Test-instrument admission contracts, not canonical CHAT coverage.

use talkbank_model::model::TranscriptName;
use talkbank_model::{ErrorCode, LenientChatFile, NullErrorSink, ParseError, RuleSelection, Span};
use talkbank_parser::{ParseProduct, TreeSitterParser};
use talkbank_parser_tests::test_error::{ParseProductTestExt, strict_parse};

// Test state talkbank-parser-tests-strict-parse-admission-state: one embedded canonical CHAT
// source supplies the model, while diagnostic vectors are owned producer-effect doubles. No
// filesystem or process effects.

/// Guards: fixture extraction preserves a built model carrying error diagnostics.
/// Kind: contract
/// Not a type: the fixture extractor deliberately accepts raw producer outcomes and its handling of the supplied diagnostics is observable.
/// State: [talkbank-parser-tests-strict-parse-admission-state]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn fixture_extraction_preserves_a_built_model_despite_diagnostics() {
    let original = reference();
    let product = ParseProduct::Built {
        file: original.clone(),
        diagnostics: vec![syntax()],
    };
    assert_eq!(product.expect_built(), original);
}

// Test concurrency talkbank-parser-tests-strict-parse-admission-isolation: none, each case owns
// its diagnostic values.

// Test state talkbank-parser-tests-strict-parse-admission-state-2: none, owned unbuildable
// producer outcomes and diagnostic batches exercise rejection without a parser or model.

/// Guards: unbuildable fixture extraction reports the producer finding.
/// Kind: contract
/// Not a type: this test harness panic is the adapter outcome for a supplied unbuildable product, whose diagnostic text must remain visible.
/// State: [talkbank-parser-tests-strict-parse-admission-state-2]
/// Concurrency: [talkbank-parser-tests-strict-parse-admission-isolation]
#[test]
#[should_panic(expected = "input finding")]
fn fixture_extraction_reports_unbuildable_diagnostics() {
    ParseProduct::Unbuildable {
        diagnostics: vec![syntax()],
    }
    .expect_built();
}

fn reference() -> LenientChatFile {
    let product = TreeSitterParser::new()
        .expect("grammar")
        .parse_chat_file(include_str!(
            "../../../../corpus/reference/core/basic-conversation.cha"
        ));
    assert!(product.diagnostics().is_empty());
    product.expect_built()
}

/// An error-severity input finding (E303, an invalidity).
fn syntax() -> ParseError {
    ParseError::at_span(ErrorCode::SyntaxError, Span::new(0, 1), "input finding")
}

/// A warning-severity input finding (W347, unmodeled).
fn warning() -> ParseError {
    ParseError::at_span(
        ErrorCode::UnresolvedOverlapStart,
        Span::new(0, 1),
        "input warning",
    )
}

/// Guards: an internal producer failure beside a warning rejects strict admission, keeping both.
/// Kind: boundary
/// Not a type: raw producer diagnostics are runtime values, so completion admission must classify the supplied internal code and keep the batch it refuses.
/// State: [talkbank-parser-tests-strict-parse-admission-state]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn internal_fault_rejects_strict_admission() {
    let fault = ParseError::internal("injected producer failure", Span::new(1, 2));
    let diagnostics = vec![warning(), fault];
    let result = strict_parse(ParseProduct::Built {
        file: reference(),
        diagnostics: diagnostics.clone(),
    });
    assert_eq!(
        result.expect_err("internal kind must reject").errors,
        diagnostics
    );
}

/// Guards: warning-only parse admission retains original warnings, complete model outcomes, policy, name and document-shaped JSON through shared accepted and rejected ownership.
/// Kind: wire
/// Not a type: private constructors retain the evidence, while diagnostic severity and serialized JSON values originate at runtime boundaries.
/// State: [talkbank-parser-tests-strict-parse-admission-state]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn completed_findings_keep_the_strict_severity_policy() {
    let original = reference();
    for diagnostics in [vec![], vec![warning()]] {
        let admitted = strict_parse(ParseProduct::Built {
            file: original.clone(),
            diagnostics: diagnostics.clone(),
        })
        .expect("completed warning-only parse");
        let policy = RuleSelection::new();
        let name = TranscriptName::for_path(std::path::Path::new("basic-conversation.cha"));
        let attempt = admitted
            .align()
            .observe_validation(policy, &NullErrorSink, name);
        let validation = attempt.validation_result().expect("successful observation");
        assert_eq!(validation.rules(), policy);
        assert_eq!(validation.name(), name);
        assert_eq!(attempt.warnings(), diagnostics);
        let shared = attempt.into_shared();
        // Alignment adds computed metadata; the transcript is unchanged.
        assert!(talkbank_model::SemanticEq::semantic_eq(
            shared.document().lines(),
            original.lines()
        ));
        assert_eq!(shared.warnings(), diagnostics);
        assert_eq!(
            shared
                .validation_result()
                .expect("shared valid record")
                .rules(),
            policy
        );
        assert_eq!(
            shared
                .validation_result()
                .expect("shared valid record")
                .name(),
            name
        );
        assert!(
            shared
                .validation_result()
                .expect("shared valid record")
                .diagnostics()
                .is_empty()
        );
    }
    let invalid = TreeSitterParser::new()
        .expect("grammar")
        .parse_chat_file(include_str!("../../../../spec/rules/E514/empty-corpus.cha"))
        .expect_built();
    let warnings = vec![warning()];
    let parsed = strict_parse(ParseProduct::Built {
        file: invalid,
        diagnostics: warnings.clone(),
    })
    .expect("invalid model has clean syntax");
    let policy = RuleSelection::new();
    let name = TranscriptName::Anonymous;
    let attempt = parsed
        .align()
        .observe_validation(policy, &NullErrorSink, name);
    assert_eq!(attempt.warnings(), warnings);
    let failure = attempt
        .validation_result()
        .expect_err("model invalidity remains observable");
    assert_eq!(failure.rules(), policy);
    assert_eq!(failure.name(), name);
    assert!(
        failure
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == ErrorCode::EmptyIDCorpus)
    );
    let before = serde_json::to_value(attempt.document()).expect("observed model wire");
    let rejected = attempt.into_shared();
    let failure = rejected
        .validation_result()
        .expect_err("required admission rejects invalidity");
    assert_eq!(rejected.warnings(), warnings);
    assert_eq!(failure.rules(), policy);
    assert_eq!(
        serde_json::to_value(rejected.document()).expect("rejected model wire"),
        before
    );

    let diagnostics = vec![warning(), syntax()];
    let rejected = strict_parse(ParseProduct::Built {
        file: original,
        diagnostics: diagnostics.clone(),
    })
    .expect_err("error-severity finding");
    assert_eq!(rejected.errors, diagnostics);
}

/// Guards: an unbuildable producer outcome is refused with all supplied diagnostics.
/// Kind: boundary
/// Not a type: raw producer outcomes include empty and warning-only diagnostic vectors, whose refusal must remain lossless.
/// State: [talkbank-parser-tests-strict-parse-admission-state-2]
/// Concurrency: [talkbank-parser-tests-strict-parse-admission-isolation]
#[test]
fn unbuildable_never_becomes_success() {
    let fault = ParseError::internal("injected producer failure", Span::new(1, 2));
    for diagnostics in [vec![], vec![warning()], vec![syntax()], vec![fault]] {
        let rejected = strict_parse(ParseProduct::Unbuildable {
            diagnostics: diagnostics.clone(),
        })
        .expect_err("absence of a model cannot pass");
        assert_eq!(rejected.errors, diagnostics);
    }
}

/// Guards: a parse holding a recovery header is refused an editable model, the refusal names the
///   header's place and keeps the model, and a completed repair edit retains the original parse
///   warnings.
/// Kind: boundary
/// Not a type: the recovery header comes from authored E316 bytes, so the refusal must name its
///   concrete place; a repair is an edit whose admission must keep the source's warnings.
/// State: embedded canonical and authored E316 sources supply the models, and a diagnostic value doubles a warning-only producer observation. The parser and candidates are locally owned.
/// Concurrency: none, each candidate and its refusal belong to this test.
#[test]
fn recovery_header_has_no_editable_model_and_repair_keeps_warnings() {
    use talkbank_model::{ErrorFreeChatFile, SemanticEq};
    let original = reference();
    let warning = warning();
    let admitted = ErrorFreeChatFile::admit(ParseProduct::Built {
        file: original.clone(),
        diagnostics: vec![warning.clone()],
    })
    .expect("warning-only source");
    let parser = TreeSitterParser::new().expect("grammar");
    let recovered = parser
        .parse_chat_file(include_str!(
            "../../../../spec/rules/E316/replace-a-language-list-comma-with-a-semicolon.cha"
        ))
        .expect_built();
    let refusal = recovered
        .into_editable()
        .expect_err("a recovery header has no editable model");
    assert_eq!(refusal.recovered().path().to_string(), "lines[2]");
    assert!(
        refusal
            .file()
            .headers()
            .any(|header| matches!(header, talkbank_model::Header::UnparsedLanguages(_)))
    );
    let mut repair = admitted.edit_copy();
    *repair.document_mut() = original.clone().into_editable().expect("clean fixture");
    let repaired = repair.admit().expect("the repair holds no recovery");
    assert!(repaired.document().lines().semantic_eq(original.lines()));
    assert_eq!(repaired.warnings(), &[warning]);

    assert!(
        repaired
            .utterances()
            .all(|utterance| utterance.parse_health().is_unknown()
                && utterance.alignments().is_none())
    );
}
