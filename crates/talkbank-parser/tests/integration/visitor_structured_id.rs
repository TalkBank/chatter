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

//! Source contracts for structured ID header lowering.
//!
//! Reference and error-spec bytes exercise complete fields, genuine absence,
//! explicit unsupported sex or socioeconomic values, retained age spelling and
//! truncated native recovery. Truncated IDs yield E316 and unmatched-speaker
//! E522 findings while producing no fabricated ID or Unknown header.

use talkbank_model::ErrorCollector;
use talkbank_model::model::Header;
use talkbank_parser::TreeSitterParser;

// Existing reference-corpus fixtures (NOT hand-authored).
const FULL: &str = include_str!("../../../../corpus/reference/languages/manchester-anne.cha");
const ABSENT: &str = include_str!("../../../../corpus/reference/content/words-markers.cha");

// Examples of the example-file specification (`spec/rules/`), named by what each shows.
const ID_WITH_TWO_FIELDS: &str = include_str!("../../../../spec/rules/E505/id-with-two-fields.cha");
const ID_WITH_TRAILING_SEPARATORS: &str =
    include_str!("../../../../spec/rules/E505/id-with-trailing-separators.cha");
const ID_WITH_FOUR_FIELDS: &str =
    include_str!("../../../../spec/rules/E505/id-with-four-fields.cha");
const E542: &str = include_str!("../../../../spec/rules/E542/unsupported-sex.cha");
const E546: &str = include_str!("../../../../spec/rules/E546/unsupported-value.cha");
const E518: &str = include_str!("../../../../spec/rules/E518/one-digit-day.cha");
const E517: &str = include_str!("../../../../spec/rules/E517/one-digit-month-no-period.cha");

/// Parse `input` at the real streaming boundary and return the `Debug` string of
/// every `Header::ID` / `Header::Unknown` (in document order) plus every collected
/// diagnostic as `(code, message)`.
fn id_headers_and_diags(input: &str) -> (Vec<String>, Vec<(String, String)>) {
    let parser = TreeSitterParser::new().expect("grammar loads");
    let errors = ErrorCollector::new();
    let chat = parser.parse_chat_file_streaming(input, &errors);
    let headers = chat
        .headers()
        .filter(|header| matches!(header, Header::ID(_) | Header::Unknown { .. }))
        .map(|header| format!("{header:?}"))
        .collect();
    let diags = errors
        .into_vec()
        .into_iter()
        .map(|d| (d.code.as_str().to_string(), d.message))
        .collect();
    (headers, diags)
}

/// FULL valid @ID with every optional present (languages, corpus, speaker, age,
/// sex, group, ses, role) reproduces each field's pre-migration payload exactly,
/// with zero parse diagnostics.
/// Guards: Complete ID source retains every authored demographic field.
/// Kind: boundary
/// Not a type: Header source admission owns real native ranges before closed model variants
///   preserve optional fields and explicit rejected content. The fixture observation retains its
///   exact source model and findings together. The manchester-anne reference must decode exact
///   language corpus speaker age sex group SES and role values for all three speakers.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn full_valid_id_preserves_all_fields() {
    let (headers, diags) = id_headers_and_diags(FULL);
    assert_eq!(
        headers,
        vec![
            r#"ID(IDHeader { language: LanguageCodes([LanguageCode("eng")]), corpus: CorpusName("corpus"), speaker: SpeakerCode("CHI"), age: Some(Valid { years: 1, months: Some(10), days: Some(7), raw: "1;10.07" }), sex: Some(Female), group: Some(GroupName("TD")), ses: Some(SesOnly(MC)), role: ParticipantRole("Target_Child"), education: None, custom_field: None })"#.to_string(),
            r#"ID(IDHeader { language: LanguageCodes([LanguageCode("eng")]), corpus: CorpusName("corpus"), speaker: SpeakerCode("MOT"), age: None, sex: Some(Female), group: None, ses: None, role: ParticipantRole("Mother"), education: None, custom_field: None })"#.to_string(),
            r#"ID(IDHeader { language: LanguageCodes([LanguageCode("eng")]), corpus: CorpusName("corpus"), speaker: SpeakerCode("INV"), age: None, sex: None, group: None, ses: None, role: ParticipantRole("Investigator"), education: None, custom_field: None })"#.to_string(),
        ],
        "full @ID must reproduce the pre-migration payloads"
    );
    assert!(
        diags.is_empty(),
        "valid fixture must have zero parse diags: {diags:?}"
    );
}

/// Valid @ID with ALL optional fields ABSENT (corpus + speaker + role present;
/// age/sex/group/ses/education/custom omitted) keeps every optional model field
/// `None` and emits zero parse diagnostics. THE key preservation case: an absent
/// optional must NOT newly error.
/// Guards: ID source preserves genuinely absent optional demographic fields.
/// Kind: boundary
/// Not a type: Header source admission owns real native ranges before closed model variants
///   preserve optional fields and explicit rejected content. The fixture observation retains its
///   exact source model and findings together. The words-markers reference must keep every empty
///   optional field absent for both CHI and MOT.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn optionals_absent_preserves_unset_fields() {
    let (headers, diags) = id_headers_and_diags(ABSENT);
    assert_eq!(
        headers,
        vec![
            r#"ID(IDHeader { language: LanguageCodes([LanguageCode("eng")]), corpus: CorpusName("corpus"), speaker: SpeakerCode("CHI"), age: None, sex: None, group: None, ses: None, role: ParticipantRole("Child"), education: None, custom_field: None })"#.to_string(),
            r#"ID(IDHeader { language: LanguageCodes([LanguageCode("eng")]), corpus: CorpusName("corpus"), speaker: SpeakerCode("MOT"), age: None, sex: None, group: None, ses: None, role: ParticipantRole("Mother"), education: None, custom_field: None })"#.to_string(),
        ],
        "optionals-absent @ID must keep every optional None"
    );
    assert!(
        diags.is_empty(),
        "absent optionals must not newly error: {diags:?}"
    );
}

/// An unsupported sex value is preserved verbatim as `Sex::Unsupported(..)` (the
/// validator later flags E542); the sex field stays TEXT-based (`Sex::from_text`).
/// Guards: ID parsing preserves unsupported sex spelling as explicit recovery.
/// Kind: boundary
/// Not a type: Header source admission owns real native ranges before closed model variants
///   preserve optional fields and explicit rejected content. The fixture observation retains its
///   exact source model and findings together. The E542 source must retain the raw badsex payload
///   inside the Unsupported sex variant.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn unsupported_sex_preserved_as_unsupported_variant() {
    let (headers, diags) = id_headers_and_diags(E542);
    assert_eq!(
        headers,
        vec![
            r#"ID(IDHeader { language: LanguageCodes([LanguageCode("eng")]), corpus: CorpusName("corpus"), speaker: SpeakerCode("CHI"), age: Some(Valid { years: 3, months: Some(6), days: None, raw: "3;06." }), sex: Some(Unsupported("badsex")), group: None, ses: None, role: ParticipantRole("Target_Child"), education: None, custom_field: None })"#.to_string(),
        ],
        "unsupported sex must be preserved as Unsupported(\"badsex\")"
    );
    assert!(diags.is_empty(), "no parse diag expected: {diags:?}");
}

/// An unsupported ses value is preserved verbatim as `SesValue::Unsupported(..)`
/// (the validator later flags E546); the ses field stays TEXT-based
/// (`SesValue::from_text`).
/// Guards: ID parsing preserves unsupported socioeconomic spelling as explicit recovery.
/// Kind: boundary
/// Not a type: Header source admission owns real native ranges before closed model variants
///   preserve optional fields and explicit rejected content. The fixture observation retains its
///   exact source model and findings together. The E546 source must retain the raw badses payload
///   inside the Unsupported SES variant.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn unsupported_ses_preserved_as_unsupported_variant() {
    let (headers, diags) = id_headers_and_diags(E546);
    assert_eq!(
        headers,
        vec![
            r#"ID(IDHeader { language: LanguageCodes([LanguageCode("eng")]), corpus: CorpusName("corpus"), speaker: SpeakerCode("CHI"), age: Some(Valid { years: 3, months: Some(6), days: None, raw: "3;06." }), sex: Some(Female), group: None, ses: Some(Unsupported("badses")), role: ParticipantRole("Target_Child"), education: None, custom_field: None })"#.to_string(),
        ],
        "unsupported ses must be preserved as Unsupported(\"badses\")"
    );
    assert!(diags.is_empty(), "no parse diag expected: {diags:?}");
}

/// An out-of-pattern age is preserved with its admitted numeric components and
/// original text; the validator later flags E517. The parse produces the model, not an
/// error.
/// Guards: ID parsing retains original age spelling alongside numeric components.
/// Kind: boundary
/// Not a type: Header source admission owns real native ranges before closed model variants
///   preserve optional fields and explicit rejected content. The fixture observation retains its
///   exact source model and findings together. The E517 raw three-semicolon-zero age must keep both
///   the original text and parsed year and month values.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn out_of_pattern_age_preserved_as_raw() {
    let (headers, diags) = id_headers_and_diags(E517);
    assert_eq!(
        headers,
        vec![
            r#"ID(IDHeader { language: LanguageCodes([LanguageCode("eng")]), corpus: CorpusName("corpus"), speaker: SpeakerCode("CHI"), age: Some(Valid { years: 3, months: Some(0), days: None, raw: "3;0" }), sex: None, group: None, ses: None, role: ParticipantRole("Target_Child"), education: None, custom_field: None })"#.to_string(),
        ],
        "out-of-pattern age must be preserved with raw text"
    );
    assert!(diags.is_empty(), "no parse diag expected: {diags:?}");
}

/// An all-optionals-absent @ID (E518 fixture) parses to its exact payload with
/// no parse diagnostic. Until 2026-09-03 the fixture also put an utterance
/// after `@End`, and this test pinned the resulting E501 as "unrelated"; the
/// fixture now differs from the legal form in the date alone.
/// Guards: Generated ID source retains its declared identity and absent optionals.
/// Kind: boundary
/// Not a type: Header source admission owns real native ranges before closed model variants
///   preserve optional fields and explicit rejected content. The fixture observation retains its
///   exact source model and findings together. The E518 source must decode the actual CHI
///   Target_Child identity without fabricating demographics or reporting parse findings.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn auto_generated_id_preserves_fields() {
    let (headers, diags) = id_headers_and_diags(E518);
    assert_eq!(
        headers,
        vec![
            r#"ID(IDHeader { language: LanguageCodes([LanguageCode("eng")]), corpus: CorpusName("corpus"), speaker: SpeakerCode("CHI"), age: None, sex: None, group: None, ses: None, role: ParticipantRole("Target_Child"), education: None, custom_field: None })"#.to_string(),
        ],
        "auto-generated @ID must reproduce its payload"
    );
    assert!(
        diags.is_empty(),
        "no parse diag expected once the fixture no longer places content after @End: {diags:?}"
    );
}

/// Malformed / truncated @ID lines that cannot form a valid `id_header` CST node
/// retain structural E316 recovery and never reach `parse_id_header`:
/// no `Header::ID` or `Header::Unknown` is fabricated from the ERROR's text.
/// Guards: Truncated ID source cannot fabricate an admitted header payload.
/// Kind: boundary
/// Not a type: Header source admission owns real native ranges before closed model variants
///   preserve optional fields and explicit rejected content. The fixture observation retains its
///   exact source model and findings together. Three canonical E505 inputs must yield no ID or
///   Unknown header and preserve the parser's E316 finding; the participant join's E522 is
///   validation's and never reaches the parse sink.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn malformed_truncated_id_reports_recovery_without_an_id_header() {
    let expected_diags = ["E316"];
    for (name, src) in [
        ("id-with-two-fields", ID_WITH_TWO_FIELDS),
        ("id-with-trailing-separators", ID_WITH_TRAILING_SEPARATORS),
        ("id-with-four-fields", ID_WITH_FOUR_FIELDS),
    ] {
        let (headers, diags) = id_headers_and_diags(src);
        assert!(
            headers.is_empty(),
            "{name}: malformed @ID must not yield an ID/Unknown header, got {headers:?}"
        );
        assert_eq!(
            diags
                .iter()
                .map(|(code, _)| code.as_str())
                .collect::<Vec<_>>(),
            expected_diags,
            "{name}: canonical E505 examples are subsumed by structural E316"
        );
    }
}
