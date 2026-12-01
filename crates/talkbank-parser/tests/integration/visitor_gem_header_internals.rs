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

//! Characterization tests for the GEM-header per-kind functions' INTERNAL
//! child-access (Task 2e, the third LEVEL-2 header family).
//!
//! Task 2b moved the header-KIND dispatch onto the generated `classify_header`
//! classifier. Task 2e migrates the GEM family's INTERNAL content access off the
//! local `find_child_by_kind(header_actual, FREE_TEXT)` scan onto the generated,
//! typed, POSITIONAL `extract_<kind>(node).child_2` slot (reached through the
//! `HeaderTraversal` ZST seam established by 2b). The GEM family is:
//!
//! - `@Bg` (`bg_header`)  : optional `free_text` child (`BgHeaderChildren.child_2:
//!   Option<FreeTextNode>`), parsed via
//!   `parse_optional_gem_label` -> `BeginGem`, always; an `@Bg` never lowers
//!   as `LazyGem` (an earlier draft's colon rule, gone since 2026-09-09).
//! - `@Eg` (`eg_header`)  : optional `free_text` child (`EgHeaderChildren.child_2:
//!   Option<FreeTextNode>`), parsed via
//!   `parse_optional_gem_label` -> `EndGem`.
//! - `@G`  (`g_header`)   : required `free_text` child (`GHeaderChildren.child_2:
//!   NodeSlot<FreeTextNode>`), parsed via
//!   `parse_optional_gem_label` -> `LazyGem`.
//!
//! This is BEHAVIOUR-PRESERVING: the produced `Header` payloads and every
//! diagnostic must stay byte-identical. These tests pin the OBSERVABLE behaviour
//! at the real parser boundary (`parse_chat_file_streaming` -> `ChatFile` +
//! collected diagnostics). All asserted values were captured by RUNNING the
//! pre-migration parser on the existing reference fixtures (NOT hand-authored,
//! NOT guessed). The tests PASS on the current code and MUST STAY GREEN after the
//! child-access migration.

use talkbank_model::ErrorCollector;
use talkbank_model::model::Header;
use talkbank_parser::TreeSitterParser;

// Existing reference-corpus fixtures (NOT hand-authored) covering every GEM
// header shape needed: `@Bg` WITH a label, `@Eg` WITH a label, `@Bg`/`@Eg`
// WITHOUT a label (optional-absent path), and `@G` WITH a label.
const POSTCODES_AND_GEMS: &str =
    include_str!("../../../../corpus/reference/edge-cases/postcodes-and-gems.cha");

/// Whether `h` is one of the 3 GEM header variants migrated in Task 2e.
fn is_gem(h: &Header) -> bool {
    matches!(
        h,
        Header::BeginGem { .. } | Header::EndGem { .. } | Header::LazyGem { .. }
    )
}

/// Parse `input` at the real streaming boundary and return the `Debug` string of
/// every GEM header (in document order) plus every collected diagnostic as
/// `(code, message)`.
fn gem_headers_and_diags(input: &str) -> (Vec<String>, Vec<(String, String)>) {
    let parser = TreeSitterParser::new().expect("grammar loads");
    let errors = ErrorCollector::new();
    let chat = parser.parse_chat_file_streaming(input, &errors);
    let headers = chat
        .headers()
        .filter(|header| is_gem(header))
        .map(|header| format!("{header:?}"))
        .collect();
    let diags = errors
        .into_vec()
        .into_iter()
        .map(|d| (d.code.as_str().to_string(), d.message))
        .collect();
    (headers, diags)
}

// Test concurrency test-owns-parser-trees-isolation: each test owns its parser trees and findings. Source
// bytes are immutable.

// Test state locally-owned-native-parser-state: a locally owned native parser and collector observe immutable
// embedded reference bytes or a declared raw empty-header control. No filesystem resources are
// used.

/// `@Bg` WITH a label and `@Eg` WITH a label: the optional `free_text` child is
/// present, so `parse_optional_gem_label` extracts the `rest_of_line` text and
/// returns it as the `GemLabel`.
/// Guards: Labeled gem boundaries retain source labels and ordering.
/// Kind: boundary
/// Not a type: Typed header alternatives retain admitted source ranges and explicit presence or
///   recovery after native lowering. The type cannot choose the raw bytes native grammar
///   recognizes. The postcodes-and-gems reference must retain morning-play and reading-time labels
///   on their matching begin and end rows.
/// State: [locally-owned-native-parser-state]
/// Concurrency: [test-owns-parser-trees-isolation]
#[test]
fn bg_and_eg_with_labels_decode_to_exact_payloads() {
    let (headers, diags) = gem_headers_and_diags(POSTCODES_AND_GEMS);
    assert_eq!(
        headers,
        vec![
            r#"BeginGem { label: Some(GemLabel("morning play")) }"#.to_string(),
            r#"EndGem { label: Some(GemLabel("morning play")) }"#.to_string(),
            r#"BeginGem { label: Some(GemLabel("reading time")) }"#.to_string(),
            r#"EndGem { label: Some(GemLabel("reading time")) }"#.to_string(),
        ],
        "gem-header content access must reproduce the pre-migration payloads"
    );
    assert!(
        diags.is_empty(),
        "valid fixture must have zero diags: {diags:?}"
    );
}
