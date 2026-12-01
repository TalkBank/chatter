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

//! Characterization and source-range admission tests for @Participants.
//!
//! `parse_participants_header` lives in
//! `tree_parsing/header/participants.rs` and is SHARED by both the line path
//! (`header_parser/dispatch/structured.rs`) and the single-line
//! `header_dispatch/parse.rs` API. Both list and entry traversal use generated
//! positional slots. Entry lowering now admits selected ranges before decoding;
//! it retains typed recovery states and never rematches raw token text.
//!
//! This migration is BEHAVIOUR-PRESERVING: the produced `Header` payloads and
//! every diagnostic must stay byte-identical.
//!
//! These tests pin the OBSERVABLE behaviour at the real parser boundary
//! (`parse_chat_file_streaming` -> `ChatFile` + collected diagnostics) on the
//! existing reference fixtures (NOT hand-authored, NOT guessed):
//!
//! - `@Participants` with three entries (`MOT Mother, CHI Target_Child, FAT Father`):
//!   `heb-conversation.cha` -- exercises the outer repeat loop multiple times.
//! - `@Participants` with two entries, one with a multi-word name
//!   (`NAR Narrator Investigator, CHI Target_Child`): `phon-intervals.cha`
//!   -- exercises the name-word path.
//! - `@Participants` with a single entry (`CHI Child`):
//!   `empty-and-minimal.cha` -- no inner repeat iterations.
//!
//! All asserted values were captured by RUNNING the pre-migration parser. The
//! tests PASS on the current code and MUST STAY GREEN after the outer child-access
//! migration.

use talkbank_model::ErrorCollector;
use talkbank_model::model::Header;
use talkbank_parser::TreeSitterParser;

// Existing reference-corpus fixtures (NOT hand-authored).
const HEB_CONVERSATION: &str =
    include_str!("../../../../corpus/reference/languages/heb-conversation.cha");
const PHON_INTERVALS: &str = include_str!("../../../../corpus/reference/tiers/phon-intervals.cha");
const EMPTY_AND_MINIMAL: &str =
    include_str!("../../../../corpus/reference/edge-cases/empty-and-minimal.cha");

/// Parse `input` at the real streaming boundary and return the `Debug` string of
/// every `Header::Participants` (in document order) plus every collected diagnostic
/// as `(code, message)`.
fn participants_headers_and_diags(input: &str) -> (Vec<String>, Vec<(String, String)>) {
    let parser = TreeSitterParser::new().expect("grammar loads");
    let errors = ErrorCollector::new();
    let chat = parser.parse_chat_file_streaming(input, &errors);
    let headers = chat
        .headers()
        .filter(|header| matches!(header, Header::Participants { .. }))
        .map(|header| format!("{header:?}"))
        .collect();
    let diags = errors
        .into_vec()
        .into_iter()
        .map(|d| (d.code.as_str().to_string(), d.message))
        .collect();
    (headers, diags)
}

/// `@Participants` with three entries exercises the outer repeat loop (multiple
/// comma-separated participants) and must produce the exact pre-migration payload
/// with zero diagnostics.
/// Guards: Participant repetitions retain the exact three-entry declaration.
/// Kind: boundary
/// Not a type: Header source admission owns real native ranges before closed model variants
///   preserve optional fields and explicit rejected content. The fixture observation retains its
///   exact source model and findings together. The Hebrew reference must decode MOT Mother CHI
///   Target_Child and FAT Father in authored order.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn participants_header_three_entries_decodes_to_exact_payload() {
    let (headers, diags) = participants_headers_and_diags(HEB_CONVERSATION);
    assert_eq!(
        headers.len(),
        1,
        "heb-conversation.cha must have exactly one @Participants header: {headers:?}"
    );
    // Captured PRE-MIGRATION by running the parser on this fixture.
    // If this assertion fails before the migration is applied, STOP (BLOCKED).
    assert_eq!(
        headers[0],
        concat!(
            r#"Participants { entries: ParticipantEntries(["#,
            r#"ParticipantEntry { speaker_code: SpeakerCode("MOT"), details: Complete { name: None, role: ParticipantRole("Mother") } }, "#,
            r#"ParticipantEntry { speaker_code: SpeakerCode("CHI"), details: Complete { name: None, role: ParticipantRole("Target_Child") } }, "#,
            r#"ParticipantEntry { speaker_code: SpeakerCode("FAT"), details: Complete { name: None, role: ParticipantRole("Father") } }"#,
            r#"]) }"#,
        ),
        "@Participants three-entry fixture must reproduce the pre-migration payload"
    );
    assert!(
        diags.is_empty(),
        "valid three-entry fixture must have zero diags: {diags:?}"
    );
}

/// `@Participants` with two entries, one carrying a multi-word name, exercises the
/// participant_word path and the two-entry outer loop. Must produce the exact
/// pre-migration payload with zero diagnostics.
/// Guards: Participant name words remain distinct from the declared role.
/// Kind: boundary
/// Not a type: Header source admission owns real native ranges before closed model variants
///   preserve optional fields and explicit rejected content. The fixture observation retains its
///   exact source model and findings together. The phonological interval reference must retain NAR
///   Narrator Investigator and the unnamed CHI Target_Child entry.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn participants_header_two_entries_with_name_decodes_to_exact_payload() {
    let (headers, diags) = participants_headers_and_diags(PHON_INTERVALS);
    assert_eq!(
        headers.len(),
        1,
        "phon-intervals.cha must have exactly one @Participants header: {headers:?}"
    );
    // Captured PRE-MIGRATION by running the parser on this fixture.
    assert_eq!(
        headers[0],
        concat!(
            r#"Participants { entries: ParticipantEntries(["#,
            r#"ParticipantEntry { speaker_code: SpeakerCode("NAR"), details: Complete { name: Some(ParticipantName("Narrator")), role: ParticipantRole("Investigator") } }, "#,
            r#"ParticipantEntry { speaker_code: SpeakerCode("CHI"), details: Complete { name: None, role: ParticipantRole("Target_Child") } }"#,
            r#"]) }"#,
        ),
        "@Participants two-entry with name must reproduce the pre-migration payload"
    );
    assert!(
        diags.is_empty(),
        "valid two-entry fixture must have zero diags: {diags:?}"
    );
}

/// `@Participants` with a single entry (no outer repeat iterations) must produce
/// the exact pre-migration payload with zero diagnostics.
/// Guards: Single participant declarations retain their complete entry payload.
/// Kind: boundary
/// Not a type: Header source admission owns real native ranges before closed model variants
///   preserve optional fields and explicit rejected content. The fixture observation retains its
///   exact source model and findings together. The minimal reference must decode exactly CHI Child
///   with absent personal name and zero parse findings.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn participants_header_single_entry_decodes_to_exact_payload() {
    let (headers, diags) = participants_headers_and_diags(EMPTY_AND_MINIMAL);
    assert_eq!(
        headers.len(),
        1,
        "empty-and-minimal.cha must have exactly one @Participants header: {headers:?}"
    );
    // Captured PRE-MIGRATION by running the parser on this fixture.
    assert_eq!(
        headers[0],
        concat!(
            r#"Participants { entries: ParticipantEntries(["#,
            r#"ParticipantEntry { speaker_code: SpeakerCode("CHI"), details: Complete { name: None, role: ParticipantRole("Child") } }"#,
            r#"]) }"#,
        ),
        "@Participants single-entry must reproduce the pre-migration payload"
    );
    assert!(
        diags.is_empty(),
        "valid single-entry fixture must have zero diags: {diags:?}"
    );
}
