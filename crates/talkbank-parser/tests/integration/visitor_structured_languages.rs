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

//! Reference contracts for the source-bound @Languages header decoder.
//!
//! `parse_languages_header` lives in
//! `tree_parsing/header/metadata/languages.rs` and is SHARED by both the line path
//! (`header_parser/dispatch/structured.rs`) and the single-line
//! `header_dispatch/parse.rs` API. Generated source-associated fields own both
//! contents selection and the repeated code list. These contracts preserve
//! model payloads and CHAT diagnostics across ownership improvements.
//!
//! These tests pin the OBSERVABLE behaviour at the real parser boundary
//! (`parse_chat_file_streaming` -> `ChatFile` + collected diagnostics) on the
//! existing reference fixtures (NOT hand-authored, NOT guessed):
//!
//! - `@Languages` with two codes (`eng, spa`):      `multi-language.cha`
//! - `@Languages` with three codes (`eng, hrv, spa`): `linkers-multiple.cha`
//! - `@Languages` with a single code (`eng`):        `empty-and-minimal.cha`
//!
//! All asserted values were captured by RUNNING the pre-migration parser. The
//! tests retain those observable contracts independently of decoder internals.

use talkbank_model::ErrorCollector;
use talkbank_model::model::Header;
use talkbank_parser::TreeSitterParser;

// Existing reference-corpus fixtures (NOT hand-authored).
const MULTI_LANGUAGE: &str =
    include_str!("../../../../corpus/reference/edge-cases/multi-language.cha");
const LINKERS_MULTIPLE: &str =
    include_str!("../../../../corpus/reference/content/linkers-multiple.cha");
const EMPTY_AND_MINIMAL: &str =
    include_str!("../../../../corpus/reference/edge-cases/empty-and-minimal.cha");

/// Parse `input` at the real streaming boundary and return the `Debug` string of
/// every `Header::Languages` (in document order) plus every collected diagnostic as
/// `(code, message)`.
fn languages_headers_and_diags(input: &str) -> (Vec<String>, Vec<(String, String)>) {
    let parser = TreeSitterParser::new().expect("grammar loads");
    let errors = ErrorCollector::new();
    let chat = parser.parse_chat_file_streaming(input, &errors);
    let headers = chat
        .headers()
        .filter(|header| matches!(header, Header::Languages { .. }))
        .map(|header| format!("{header:?}"))
        .collect();
    let diags = errors
        .into_vec()
        .into_iter()
        .map(|d| (d.code.as_str().to_string(), d.message))
        .collect();
    (headers, diags)
}

/// `@Languages` with two codes exercises the inner repeat loop (the Repeat(Seq)
/// limit path) and must produce the exact pre-migration payload with zero diagnostics.
/// Guards: Two-code language declarations preserve exact source order.
/// Kind: boundary
/// Not a type: Header source admission owns real native ranges before closed model variants
///   preserve optional fields and explicit rejected content. The fixture observation retains its
///   exact source model and findings together. The multi-language reference must decode eng then
///   spa and emit no parse findings.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn languages_header_two_codes_decodes_to_exact_payload() {
    let (headers, diags) = languages_headers_and_diags(MULTI_LANGUAGE);
    // Assert this fixture has exactly one @Languages header.
    assert_eq!(
        headers.len(),
        1,
        "multi-language.cha must have exactly one @Languages header: {headers:?}"
    );
    // Capture PRE-MIGRATION: Header::Languages with codes ["eng", "spa"].
    // If this assertion ever fails before the migration is applied, STOP (BLOCKED).
    // Note: the `codes` field uses the `LanguageCodes` newtype wrapper in Debug output.
    assert_eq!(
        headers[0],
        r#"Languages { codes: LanguageCodes([LanguageCode("eng"), LanguageCode("spa")]) }"#,
        "@Languages eng+spa must reproduce the pre-migration payload"
    );
    assert!(
        diags.is_empty(),
        "valid two-code fixture must have zero diags: {diags:?}"
    );
}

/// `@Languages` with three codes exercises the inner repeat loop (multiple
/// Repeat(Seq) iterations) and must produce the exact pre-migration payload with
/// zero diagnostics.
/// Guards: Three-code language declarations preserve every repeated code.
/// Kind: boundary
/// Not a type: Header source admission owns real native ranges before closed model variants
///   preserve optional fields and explicit rejected content. The fixture observation retains its
///   exact source model and findings together. The multiple-linker reference must decode eng hrv
///   and spa in their original declaration order.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn languages_header_three_codes_decodes_to_exact_payload() {
    let (headers, diags) = languages_headers_and_diags(LINKERS_MULTIPLE);
    assert_eq!(
        headers.len(),
        1,
        "linkers-multiple.cha must have exactly one @Languages header: {headers:?}"
    );
    // Capture PRE-MIGRATION: Header::Languages with codes ["eng", "hrv", "spa"].
    // Note: the `codes` field uses the `LanguageCodes` newtype wrapper in Debug output.
    assert_eq!(
        headers[0],
        r#"Languages { codes: LanguageCodes([LanguageCode("eng"), LanguageCode("hrv"), LanguageCode("spa")]) }"#,
        "@Languages eng+hrv+spa must reproduce the pre-migration payload"
    );
    assert!(
        diags.is_empty(),
        "valid three-code fixture must have zero diags: {diags:?}"
    );
}

/// `@Languages` with a single code (no inner repeat loop iterations) must produce
/// the exact pre-migration payload with zero diagnostics.
/// Guards: Single-code language declarations retain their admitted payload.
/// Kind: boundary
/// Not a type: Header source admission owns real native ranges before closed model variants
///   preserve optional fields and explicit rejected content. The fixture observation retains its
///   exact source model and findings together. The minimal reference must decode exactly one eng
///   code with no native parse findings.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn languages_header_single_code_decodes_to_exact_payload() {
    let (headers, diags) = languages_headers_and_diags(EMPTY_AND_MINIMAL);
    assert_eq!(
        headers.len(),
        1,
        "empty-and-minimal.cha must have exactly one @Languages header: {headers:?}"
    );
    // Capture PRE-MIGRATION: Header::Languages with codes ["eng"].
    // Note: the `codes` field uses the `LanguageCodes` newtype wrapper in Debug output.
    assert_eq!(
        headers[0], r#"Languages { codes: LanguageCodes([LanguageCode("eng")]) }"#,
        "@Languages single code must reproduce the pre-migration payload"
    );
    assert!(
        diags.is_empty(),
        "valid single-code fixture must have zero diags: {diags:?}"
    );
}
