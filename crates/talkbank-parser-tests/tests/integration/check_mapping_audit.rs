use talkbank_parser_tests::{check_mapping_audit::report, test_error::TestError};

// Test concurrency talkbank-parser-tests-check-mapping-audit-isolation: no shared mutable state or
// output publication.

// Test state talkbank-parser-tests-check-mapping-audit-state: canonical manifest/reference/report
// files are immutable inputs; adversarial inventories are local JSON values.

/// Guards: rendered assessment equals its committed book page
/// Kind: contract
/// Not a type: Assessment admission derives completion from a nonempty unique inventory;
///   code-reference mapping remains a curated mapping rather than runtime parity evidence.
///   Independent current manifest and committed report bytes can drift.
/// State: [talkbank-parser-tests-check-mapping-audit-state]
/// Concurrency: [talkbank-parser-tests-check-mapping-audit-isolation]
#[test]
fn assessment_book_is_current() -> Result<(), TestError> {
    let root = talkbank_repo::root()
        .expect("runtime chatter checkout")
        .join("crates/talkbank-parser-tests");
    let actual = talkbank_parser_tests::check_mapping_audit::assessment_report(
        &root.join("tests/check_parity/manifest.json"),
    )?;
    assert_eq!(
        actual,
        std::fs::read_to_string(
            root.join("../../book/src/architecture/errors-and-validation/check-parity-audit.md")
        )?
    );
    Ok(())
}

/// Guards: reopened gap changes completion while duplicate/empty inventories refuse
/// Kind: boundary
/// Not a type: Assessment admission derives completion from a nonempty unique inventory;
///   code-reference mapping remains a curated mapping rather than runtime parity evidence. Raw JSON
///   can contradict nonempty identity/completion evidence.
/// State: [talkbank-parser-tests-check-mapping-audit-state]
/// Concurrency: [talkbank-parser-tests-check-mapping-audit-isolation]
#[test]
fn assessment_completion_is_derived_and_invalid_inventories_are_refused() -> Result<(), TestError> {
    use talkbank_parser_tests::check_mapping_audit::assessment_report_json;
    let source = std::fs::read_to_string(
        talkbank_repo::root()
            .expect("runtime chatter checkout")
            .join("crates/talkbank-parser-tests/tests/check_parity/manifest.json"),
    )?;
    let mut value: serde_json::Value = serde_json::from_str(&source)?;
    value["entries"][0]["status"] = "gap".into();
    let reopened = assessment_report_json(&serde_json::to_string(&value)?)?;
    assert!(reopened.contains("Assessment incomplete"));
    assert!(reopened.contains("1 unresolved gaps"));
    value["entries"][1] = value["entries"][0].clone();
    assert!(assessment_report_json(&serde_json::to_string(&value)?).is_err());
    value["entries"] = serde_json::json!([]);
    assert!(assessment_report_json(&serde_json::to_string(&value)?).is_err());
    Ok(())
}

/// Guards: mapping report is current and explicitly avoids verified runtime parity claims
/// Kind: contract
/// Not a type: Assessment admission derives completion from a nonempty unique inventory;
///   code-reference mapping remains a curated mapping rather than runtime parity evidence. Artifact
///   wording must retain the distinction between mappings and behavioral evidence.
/// State: [talkbank-parser-tests-check-mapping-audit-state]
/// Concurrency: [talkbank-parser-tests-check-mapping-audit-isolation]
#[test]
fn mapping_inventory_is_current_and_does_not_claim_runtime_parity() -> Result<(), TestError> {
    let manifest = talkbank_repo::root()
        .expect("runtime chatter checkout")
        .join("crates/talkbank-parser-tests");
    let actual = report(&manifest.join("clan-check-reference/check-error-codes.json"))?;
    let committed =
        std::fs::read_to_string(manifest.join("../../docs/audits/check-parity-audit.md"))?;
    assert_eq!(actual, committed);
    assert!(actual.contains("curated mapping"));
    assert!(!actual.contains("| full |"));
    assert!(actual.contains("reports no verified-parity count"));
    Ok(())
}

/// Guards: Duplicate and out-of-range CHECK identities refuse reference admission.
/// Kind: boundary
/// Not a type: An admitted row carries CheckErrorNumber, which cannot name an unknown definition.
///   The incoming JSON may supply zero, a number beyond the definitions, or two rows for CHECK 6.
///   The report must return the corresponding input refusal before joining the rows.
/// State: none
/// Concurrency: none
#[test]
fn invalid_reference_identities_are_rejected() {
    use talkbank_parser_tests::check_mapping_audit::report_json;
    let duplicate = r#"{"codes":[
        {"code":6,"messages":["Begin"],"n_call_sites":1},
        {"code":6,"messages":["Begin"],"n_call_sites":1}
    ]}"#;
    assert!(
        report_json(duplicate)
            .expect_err("duplicate reference rows must refuse")
            .to_string()
            .contains("duplicate CHECK code 6")
    );
    for number in [0, 162, u16::MAX] {
        let reference =
            format!(r#"{{"codes":[{{"code":{number},"messages":["Begin"],"n_call_sites":1}}]}}"#);
        assert!(
            report_json(&reference)
                .expect_err("unknown reference identity must refuse")
                .to_string()
                .contains(&format!("unknown CHECK code {number}"))
        );
    }
}
