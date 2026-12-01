//! Real SQLite/filesystem boundary tests using the canonical authored golden.

use super::refusal::{RejectedDocument, record_rejection};
use super::*;
use sqlx::{SqliteConnection, sqlite::SqliteConnectOptions};
use talkbank_model::{RuleSelection, model::TranscriptName};
use talkbank_parser::TreeSitterParser;
use talkbank_transform::pseudonymize::NameMap;
use tempfile::{NamedTempFile, TempPath};

use crate::commands::pseudonymize::fixture::{EXPECTED, golden};

fn vacant() -> TempPath {
    let path = tempfile::Builder::new()
        .prefix("pseudonymizer-δοκιμή-")
        .tempfile()
        .unwrap()
        .into_temp_path();
    std::fs::remove_file(&path).unwrap();
    path
}

async fn read(path: &Path) -> SqliteConnection {
    SqliteConnection::connect_with(&SqliteConnectOptions::new().filename(path).read_only(true))
        .await
        .unwrap()
}

fn names(parser: &TreeSitterParser) -> NameMap {
    NameMap::from_toml("version = 1\n[[transcripts]]\nkey = 'sample'\n[[transcripts.names]]\noriginal = 'Rose'\nreplacement = 'PersonA'\n", parser).unwrap()
}

// Test concurrency pseudonymize-receipt-isolation: each case owns its paths and SQLite
// connections. Connections are closed before cleanup. Source and name-map owners remain alive
// through borrowed rejection recording, with no global environment changes or shared databases.

// Test state pseudonymize-receipt-state: immutable authored sources drive real parser and
// validation admission. Every rejection or successful publication owns unique temporary SQLite and
// output paths. Read-only SQLite connections qualify actual schema bindings durable status source
// digests and absent output fields. The plan matrix covers four distinct native row encodings and
// has no independently simulated environment failures.

/// Guards: Refused source plans persist proposal provenance without recording applied edits
/// Kind: contract
/// Not a type: InputRejection privately binds an actual admission failure to its exact borrowed
///   input and keeps diagnostic formatting value-free. RejectedDocument has private phase variants.
///   Its sole input admission selects the map key and carries unmapped or actual source rejection
///   evidence. Actual output-plan refusal supplies its own original source. Receipt recording
///   consumes this owner without independent source reason or key arguments.  Actual SQLite row
///   encoding must retain each canonical word MOR WOR and pronunciation refusal domain plus safe
///   proposals while output coordinates and applied counts stay absent. These four sources exercise
///   distinct native schema bindings after input and plan semantics are already admitted.
/// State: [pseudonymize-receipt-state]
/// Concurrency: [pseudonymize-receipt-isolation]
#[tokio::test]
async fn refused_canonical_plans_record_proposals_but_never_applied_edits() {
    let parser = TreeSitterParser::new().unwrap();
    for (source, name, domain) in [
        (
            include_str!("../../../../../../corpus/reference/tiers/pho.cha"),
            "Mommy",
            "pronunciation",
        ),
        (
            include_str!("../../../../../../corpus/reference/tiers/mor-selective-names.cha"),
            "ice",
            "mor",
        ),
        (
            include_str!("../../../../../../corpus/reference/tiers/wor-drift.cha"),
            "hello",
            "wor",
        ),
        (
            include_str!("../../../../../../corpus/reference/annotation/retrace.cha"),
            "tika",
            "word",
        ),
    ] {
        let map = NameMap::from_toml(&format!("version = 1\n[[transcripts]]\nkey = 'sample'\n[[transcripts.names]]\noriginal = '{name}'\nreplacement = 'PersonA'\n"), &parser).unwrap();
        let input = map
            .for_transcript("sample")
            .unwrap()
            .admit_document(
                source,
                TranscriptName::Anonymous,
                RuleSelection::new(),
                &parser,
            )
            .unwrap();
        let rejected = input.prepare_output(&parser).unwrap_err();
        let receipt = vacant();
        record_rejection(&receipt, RejectedDocument::plan("sample", &rejected))
            .await
            .unwrap();
        let mut database = read(&receipt).await;
        let state: (String, Option<String>, Option<String>, i64) = sqlx::query_as(
            "SELECT status, output_path, output_blake3, applied_field_count FROM document_summary",
        )
        .fetch_one(&mut database)
        .await
        .unwrap();
        assert_eq!(state, ("output_refused".to_owned(), None, None, 0));
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM refusal WHERE domain = ?")
            .bind(domain)
            .fetch_one(&mut database)
            .await
            .unwrap();
        assert!(count > 0, "missing refusal domain {domain}");
        if domain != "word" {
            let count: i64 =
                sqlx::query_scalar("SELECT proposed_field_count FROM document_summary")
                    .fetch_one(&mut database)
                    .await
                    .unwrap();
            assert!(
                count > 0,
                "safe proposals must remain reviewable, not applied"
            );
        }
        let invalid: i64 =
            sqlx::query_scalar("SELECT count(*) FROM event WHERE output_start IS NOT NULL")
                .fetch_one(&mut database)
                .await
                .unwrap();
        assert_eq!(invalid, 0);
        database.close().await.unwrap();
    }
}

/// Guards: Receipt classification retains exact rejected source digests and clean output
/// Kind: journey
/// Not a type: InputRejection privately binds an actual admission failure to its exact borrowed
///   input and keeps diagnostic formatting value-free. RejectedDocument has private phase variants.
///   Its sole input admission selects the map key and carries unmapped or actual source rejection
///   evidence. Actual output-plan refusal supplies its own original source. Receipt recording
///   consumes this owner without independent source reason or key arguments.  Actual private SQLite
///   bytes must distinguish unmapped input refused input and a clean zero-edit written result.
///   Source hashes must equal the carried canonical input and the successful output must preserve
///   its authored bytes.
/// State: [pseudonymize-receipt-state]
/// Concurrency: [pseudonymize-receipt-isolation]
#[tokio::test]
async fn unmapped_invalid_and_zero_findings_are_distinct_receipts() {
    const CLEAN: &str =
        include_str!("../../../../../../corpus/reference/languages/eng-conversation.cha");
    const INVALID: &str = include_str!("../../../../../../spec/rules/E706/one-mor-item-extra.cha");
    let parser = TreeSitterParser::new().unwrap();
    let map = names(&parser);
    let missing = vacant();
    let unmapped = RejectedDocument::admit(
        &map,
        "missing",
        CLEAN,
        TranscriptName::Anonymous,
        RuleSelection::new(),
        &parser,
    )
    .unwrap_err();
    record_rejection(&missing, unmapped).await.unwrap();
    let invalid = vacant();
    let rejected = RejectedDocument::admit(
        &map,
        "sample",
        INVALID,
        TranscriptName::Anonymous,
        RuleSelection::new(),
        &parser,
    )
    .unwrap_err();
    record_rejection(&invalid, rejected).await.unwrap();
    for (path, expected, source) in [
        (&missing, "unmapped", CLEAN),
        (&invalid, "input_refused", INVALID),
    ] {
        let mut database = read(path).await;
        let state: (String, Option<String>, i64) = sqlx::query_as(
            "SELECT status, output_blake3, applied_field_count FROM document_summary",
        )
        .fetch_one(&mut database)
        .await
        .unwrap();
        assert_eq!(state, (expected.to_owned(), None, 0));
        let digest: String = sqlx::query_scalar("SELECT source_blake3 FROM document")
            .fetch_one(&mut database)
            .await
            .unwrap();
        assert_eq!(digest, blake3::hash(source.as_bytes()).to_hex().as_str());
        database.close().await.unwrap();
    }
    let input = map
        .for_transcript("sample")
        .unwrap()
        .admit_document(
            CLEAN,
            TranscriptName::Anonymous,
            RuleSelection::new(),
            &parser,
        )
        .unwrap();
    let document = input.prepare_output(&parser).unwrap();
    let output = vacant();
    let receipt = vacant();
    PreparedPublication::prepare(&document, &output, &receipt, "sample")
        .await
        .unwrap()
        .publish()
        .await
        .unwrap();
    let mut database = read(&receipt).await;
    let state: (String, i64, i64) =
        sqlx::query_as("SELECT status, no_findings, applied_field_count FROM document_summary")
            .fetch_one(&mut database)
            .await
            .unwrap();
    assert_eq!(state, ("written".to_owned(), 1, 0));
    assert_eq!(std::fs::read_to_string(&output).unwrap(), CLEAN);
    database.close().await.unwrap();
}

// Test concurrency pseudonymize-receipt-isolation-2: golden computation is shared through
// OnceLock. Every journey owns unique output and database cleanup guards and closes its read
// connections before advancing publication or dropping those paths. No shared database or parent
// environment mutation is used.

// Test state pseudonymize-receipt-state-2: each journey uses the shared immutable admitted golden
// proof and distinct owned output and SQLite paths. Real read-only SQLite connections qualify
// committed visibility and status transitions. Real filesystem reads qualify output preservation
// and Unix permission behavior. Native resources establish the coordinated adapter protocol rather
// than a raw semantic decision matrix.

/// Guards: Committed receipt rows precede output publication and retain applied edit provenance
/// Kind: journey
/// Not a type: The immutable fixture graph retains its NameMap, admitted source/CST/model and
///   completed stable PseudonymizedDocument in distinct OnceLock owners with genuine static
///   borrows. No raw model or independently paired source constructs the output. PendingOutput
///   consumes into InstalledOutput and consuming synchronization alone constructs PublishedOutput.
///   PreparedPublication retains its exact staged output and committed SQLite receipt.  Actual
///   SQLite commit visibility exact fifteen edit rows report-only possessive content output digest
///   publication status and Unix receipt permissions must match the authored source-bound output.
/// State: [pseudonymize-receipt-state-2]
/// Concurrency: [pseudonymize-receipt-isolation-2]
#[tokio::test]
async fn committed_evidence_precedes_publication_and_carries_actual_edits() {
    let document = golden();
    let output = vacant();
    let receipt = vacant();
    let prepared = PreparedPublication::prepare(document, &output, &receipt, "sample")
        .await
        .unwrap();
    assert!(!output.exists());
    let mut database = read(&receipt).await;
    let state: String = sqlx::query_scalar("SELECT status FROM document")
        .fetch_one(&mut database)
        .await
        .unwrap();
    assert_eq!(state, "prepared");
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM event WHERE decision = 'replace'")
        .fetch_one(&mut database)
        .await
        .unwrap();
    assert_eq!(count, 15);
    let possessive: String =
        sqlx::query_scalar("SELECT original FROM event WHERE decision = 'possessive_review'")
            .fetch_one(&mut database)
            .await
            .unwrap();
    assert_eq!(possessive, "rose’s");
    let observed: Vec<(i64, i64, String, String)> = sqlx::query_as("SELECT source_start, source_end, original, replacement FROM event WHERE decision = 'replace' ORDER BY id").fetch_all(&mut database).await.unwrap();
    for (record, edit) in observed.iter().zip(document.edits()) {
        assert_eq!(
            record.0,
            i64::try_from(edit.original_range().start).unwrap()
        );
        assert_eq!(record.1, i64::try_from(edit.original_range().end).unwrap());
        assert_eq!(record.2, edit.original());
        assert_eq!(record.3, edit.replacement());
    }
    database.close().await.unwrap();
    prepared.publish().await.unwrap();
    assert_eq!(std::fs::read_to_string(&output).unwrap(), EXPECTED);
    let mut database = read(&receipt).await;
    let state: String = sqlx::query_scalar("SELECT status FROM document")
        .fetch_one(&mut database)
        .await
        .unwrap();
    assert_eq!(state, "written");
    let digest: String = sqlx::query_scalar("SELECT output_blake3 FROM document")
        .fetch_one(&mut database)
        .await
        .unwrap();
    assert_eq!(digest, blake3::hash(EXPECTED.as_bytes()).to_hex().as_str());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&receipt).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    database.close().await.unwrap();
}

/// Guards: Receipt and output collisions preserve files and record publication failure
/// Kind: contract
/// Not a type: The immutable fixture graph retains its NameMap, admitted source/CST/model and
///   completed stable PseudonymizedDocument in distinct OnceLock owners with genuine static
///   borrows. No raw model or independently paired source constructs the output. PendingOutput
///   consumes into InstalledOutput and consuming synchronization alone constructs PublishedOutput.
///   PreparedPublication retains its exact staged output and committed SQLite receipt.  Actual
///   database creation refuses alias and existing receipt paths. A destination created after
///   committed preparation must preserve its bytes and durably record publication_failed.
/// State: [pseudonymize-receipt-state-2]
/// Concurrency: [pseudonymize-receipt-isolation-2]
#[tokio::test]
async fn existing_receipt_alias_and_publication_race_do_not_clobber() {
    let document = golden();
    let output = vacant();
    assert!(matches!(
        PreparedPublication::prepare(document, &output, &output, "sample").await,
        Err(ReceiptError::Destination)
    ));
    assert!(!output.exists());
    let existing = NamedTempFile::new().unwrap();
    std::fs::write(existing.path(), "protected receipt").unwrap();
    assert!(matches!(
        PreparedPublication::prepare(document, &output, existing.path(), "sample").await,
        Err(ReceiptError::Destination)
    ));
    assert_eq!(
        std::fs::read_to_string(existing.path()).unwrap(),
        "protected receipt"
    );
    let receipt = vacant();
    let prepared = PreparedPublication::prepare(document, &output, &receipt, "sample")
        .await
        .unwrap();
    std::fs::write(&output, "protected output").unwrap();
    assert!(matches!(
        prepared.publish().await,
        Err(ReceiptError::Publication)
    ));
    assert_eq!(
        std::fs::read_to_string(&output).unwrap(),
        "protected output"
    );
    let mut database = read(&receipt).await;
    let state: String = sqlx::query_scalar("SELECT status FROM document")
        .fetch_one(&mut database)
        .await
        .unwrap();
    assert_eq!(state, "publication_failed");
    database.close().await.unwrap();
}

/// Guards: Abandoned committed preparation retains an honest prepared receipt
/// Kind: contract
/// Not a type: The immutable fixture graph retains its NameMap, admitted source/CST/model and
///   completed stable PseudonymizedDocument in distinct OnceLock owners with genuine static
///   borrows. No raw model or independently paired source constructs the output. PendingOutput
///   consumes into InstalledOutput and consuming synchronization alone constructs PublishedOutput.
///   PreparedPublication retains its exact staged output and committed SQLite receipt.  Dropping
///   the combined owner must remove unpublished staging while actual SQLite readback preserves
///   prepared status and the output path stays absent.
/// State: [pseudonymize-receipt-state-2]
/// Concurrency: [pseudonymize-receipt-isolation-2]
#[tokio::test]
async fn abandoning_prepared_output_retains_honest_receipt_without_output() {
    let document = golden();
    let output = vacant();
    let receipt = vacant();
    drop(
        PreparedPublication::prepare(document, &output, &receipt, "sample")
            .await
            .unwrap(),
    );
    assert!(!output.exists());
    let mut database = read(&receipt).await;
    let state: String = sqlx::query_scalar("SELECT status FROM document")
        .fetch_one(&mut database)
        .await
        .unwrap();
    assert_eq!(state, "prepared");
    database.close().await.unwrap();
}
