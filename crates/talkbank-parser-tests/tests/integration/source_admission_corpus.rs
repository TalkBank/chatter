//! Parsed source ownership travels with complete admission, not replacement alone.

use talkbank_model::NullErrorSink;
use talkbank_model::model::TranscriptName;
use talkbank_parser::TreeSitterParser;
use talkbank_transform::{AdmittedSourceChat, parse_source_with_parser};

const SOURCE: &str = include_str!("../../../../corpus/reference/languages/eng-conversation.cha");

/// Guards: producer preservation retains CRLF source and normalized model after ownership transfer
/// Kind: wire
/// Not a type: AdmittedSourceChat binds valid model, exact source and policy; only the consuming
///   preservation handoff issues unchanged-output authority, and into_owned retains the same
///   evidence. Exact unchanged source bytes differ legitimately from model serialization.
/// State: none
/// Concurrency: none
#[test]
fn producer_preservation_handoff_keeps_source_bytes_and_model_without_reparsing() {
    let source = SOURCE.replace('\n', "\r\n");
    let parser = TreeSitterParser::new().expect("grammar loads");
    let admitted = parser
        .admit_planned_tiers(&source, TranscriptName::Anonymous, |_| None)
        .expect("complete source is valid");
    let talkbank_parser::AdmittedDisposition::Preserved(preserved) = admitted.into_disposition()
    else {
        panic!("no replacement was selected");
    };
    let output = AdmittedSourceChat::from_preservation(preserved);
    assert_eq!(output.source(), source);
    assert_eq!(
        output
            .document()
            .unvalidated_text()
            .into_unvalidated_string(),
        SOURCE
    );
    let owned = output.into_owned();
    drop(source);
    assert_eq!(owned.source(), SOURCE.replace('\n', "\r\n"));
    assert_eq!(
        owned
            .document()
            .unvalidated_text()
            .into_unvalidated_string(),
        SOURCE
    );
}

/// Guards: source admission retains trailing comment spaces after original buffer drop
/// Kind: wire
/// Not a type: AdmittedSourceChat binds valid model, exact source and policy; only the consuming
///   preservation handoff issues unchanged-output authority, and into_owned retains the same
///   evidence. Owned source bytes must preserve whitespace absent from semantic rendering.
/// State: none
/// Concurrency: none
#[test]
fn source_admission_preserves_exact_bytes_and_can_own_them() {
    let source = SOURCE.replace("@End", "@Comment:\tkept   \n@End");
    let parsed =
        parse_source_with_parser(&TreeSitterParser::new().expect("grammar loads"), &source);
    assert!(parsed.document().is_some());
    let admitted = parsed
        .admit(TranscriptName::Anonymous, &NullErrorSink)
        .expect("the reference and ordinary comment are valid");
    assert_eq!(admitted.source(), source);
    let owned = admitted.into_owned();
    drop(source);
    assert!(owned.source().contains("kept   \n"));
    assert!(owned.document().utterances().next().is_some());
    assert!(owned.into_source().contains("kept   \n"));
}

/// Guards: duplicate-language recovery cannot acquire accepted source-output capability
/// Kind: boundary
/// Not a type: AdmittedSourceChat binds valid model, exact source and policy; only the consuming
///   preservation handoff issues unchanged-output authority, and into_owned retains the same
///   evidence. Real malformed header bytes must be refused at source admission.
/// State: none
/// Concurrency: none
#[test]
fn invalid_source_cannot_acquire_unchanged_output_authority() {
    let source = SOURCE.replace("@Languages:\teng", "@Languages:\teng\n@Languages:\teng");
    assert_ne!(source, SOURCE, "the deliberate duplicate must be inserted");
    let parsed =
        parse_source_with_parser(&TreeSitterParser::new().expect("grammar loads"), &source);
    assert!(parsed.document().is_some(), "recovery is not admission");
    assert!(
        parsed
            .admit(TranscriptName::Anonymous, &NullErrorSink)
            .is_err()
    );
}
