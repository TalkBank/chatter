//! Async admission contracts over canonical spec inputs, not fabricated models.
#![allow(clippy::expect_used, clippy::panic)]

use talkbank_model::model::{OwnedTranscriptName, SemanticEq};
use talkbank_model::validation::{AsyncValidationError, validate_async};
use talkbank_model::{ErrorCollector, ErrorSink, NullErrorSink, ParseError};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::chat_corpus::ChatCorpus;
use talkbank_parser_tests::repo_paths::workspace_root;
use talkbank_parser_tests::test_error::strict_parse;

/// An external consumer can fail independently of the transcript's validity.
struct PanickingDiagnosticConsumer;

impl ErrorSink for PanickingDiagnosticConsumer {
    fn report(&self, _error: ParseError) {
        panic!("injected diagnostic consumer failure");
    }
}

// Test concurrency talkbank-parser-tests-async-corpus-isolation: every spawned task is awaited.
// Each test owns its runtime, model copies, channels and diagnostic consumer.

// Test state talkbank-parser-tests-async-corpus-state: the owned Tokio test runtime runs real
// blocking validation tasks and locally owned sinks or channels over authored spec bytes.

/// Guards: a panicking diagnostic consumer produces a joined task failure through both async adapters
/// Kind: contract
/// Not a type: The owned model and sink types cannot determine whether the external reporting callback will panic while a real blocking validation task is running.
/// State: [talkbank-parser-tests-async-corpus-state]
/// Concurrency: [talkbank-parser-tests-async-corpus-isolation]
#[tokio::test]
async fn spec_async_consumer_failure_is_a_task_failure_not_a_validation_result() {
    let source =
        std::fs::read_to_string(workspace_root().join("spec/rules/E501/second-languages.cha"))
            .expect("canonical duplicate language header");
    let parser = TreeSitterParser::new().expect("parser");
    let file = strict_parse(parser.parse_chat_file(&source)).expect("cleanly parsed spec input");

    // Neither API may mistake an interrupted diagnostic stream for completed
    // validation. In particular, the admission API must never yield a proof.
    let admission = validate_async(
        file.clone().into(),
        PanickingDiagnosticConsumer,
        OwnedTranscriptName::Anonymous,
    )
    .await;
    assert!(matches!(admission, Err(AsyncValidationError::Join(error)) if error.is_panic()));

    let streamed = talkbank_model::validation::validate_with_rules_async(
        file.into(),
        talkbank_model::validation::RuleSelection::new(),
        PanickingDiagnosticConsumer,
        OwnedTranscriptName::Anonymous,
    )
    .await;
    assert!(matches!(streamed, Err(AsyncValidationError::Join(error)) if error.is_panic()));
}

/// Guards: authored validation inputs retain matching sync and async outcomes and streamed diagnostics
/// Kind: contract
/// Not a type: Immutable source owners prevent fixture mutation, while actual task scheduling and channel delivery must still preserve the authored-rule diagnostic stream and model verdict.
/// State: [talkbank-parser-tests-async-corpus-state]
/// Concurrency: [talkbank-parser-tests-async-corpus-isolation]
#[tokio::test]
async fn spec_async_admission_preserves_sync_proofs_and_refusals() {
    // Every specification example, parsed once for the process and shared:
    // the population is cheap to reuse, and the contract needs both proofs
    // and refusals, which only the whole population is guaranteed to hold.
    let corpus = ChatCorpus::specification().expect("the committed specification examples");
    let parser = TreeSitterParser::new().expect("parser");
    let mut outcomes = [0; 2];
    for entry in corpus.fixtures() {
        let fixture = entry.path().display();
        // This boundary validates cleanly parsed documents. Parse-refusal
        // transport is covered by the synchronous pipeline corpus workflow.
        let Ok(parsed) = entry.parsed_tree_sitter(&parser) else {
            continue;
        };
        let file = talkbank_model::ErrorFreeChatFile::clone(parsed);
        // Each example is validated under its transcript name and its page's
        // rules, as the example harness validates it.
        let owned = entry.owned_transcript_name();
        let name = owned.borrow();
        let errors = ErrorCollector::new();
        let synchronous =
            file.clone()
                .align()
                .validate(talkbank_model::RuleSelection::new(), &errors, name);
        // The custom-rule API is a streamed-diagnostic operation, not a
        // validity proof. Compare its complete stream under authored rules.
        let selected_errors = ErrorCollector::new();
        file.document().clone().report(
            talkbank_model::validation::ReportCoverage::new(
                entry.rules(),
                talkbank_model::validation::AlignmentValidation::Structure,
            ),
            &selected_errors,
            name,
        );
        let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
        talkbank_model::validation::validate_with_rules_async(
            file.clone().into(),
            entry.rules(),
            talkbank_model::errors::AsyncChannelErrorSink::new(sender),
            owned.clone(),
        )
        .await
        .expect("async validation task completes");
        let mut streamed = Vec::new();
        while let Some(diagnostic) = receiver.recv().await {
            streamed.push(diagnostic);
        }
        assert_eq!(
            selected_errors.to_vec(),
            streamed,
            "authored-rule stream: {fixture}"
        );
        // Discarding streamed diagnostics must never manufacture a proof.
        let asynchronous = validate_async(file.into(), NullErrorSink, owned.clone()).await;
        match (synchronous, asynchronous) {
            (Ok(expected), Ok(actual)) => {
                assert_eq!(expected.rules(), actual.rules());
                assert_eq!(expected.name(), actual.name());
                assert_eq!(expected.diagnostics(), actual.diagnostics());
                assert!(expected.document().semantic_eq(actual.document()));
                outcomes[0] += 1;
            }
            (Err(expected), Err(AsyncValidationError::Validation(actual))) => {
                assert_eq!(expected.rules(), actual.rules());
                assert_eq!(expected.name(), actual.name());
                assert_eq!(expected.diagnostics(), actual.diagnostics());
                assert_eq!(
                    expected.has_incomplete_parse(),
                    actual.has_incomplete_parse()
                );
                assert!(expected.document().semantic_eq(actual.document()));
                outcomes[1] += 1;
            }
            (expected, actual) => {
                panic!("async admission differs for {fixture}: {expected:?} / {actual:?}")
            }
        }
    }
    assert!(
        outcomes.iter().all(|count| *count > 0),
        "both proof and refusal required: {outcomes:?}"
    );
}
