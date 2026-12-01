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

//! PERMANENT regression tests, not migration scaffolding.
//!
//! The visitor-driven parser migration these were written during is COMPLETE
//! (shipped 0.3.x). What they pin is the parser's CURRENT observable contract
//! at the real boundary, and every expected value here was captured by RUNNING
//! the parser rather than guessed. Historical "migration" wording below refers
//! to that finished work; these files are not leftovers and must not be deleted
//! as such.
//!
//! Characterization tests for the header-internals layer (Task B2b of the
//! visitor-driven parser migration): `tree_parsing/header/{id/parse,
//! participants,metadata/{media,languages,situation,types}}.rs`.
//!
//! These tests pin the OBSERVABLE behavior of each header's LEVEL-2 field
//! decoding at the real parser boundary (`parse_chat_file_streaming` ->
//! `ChatFile` + collected diagnostics). The migration replaces
//! `TypedTraversal.extract_<kind>_header` / `extract_id_contents` (the OLD
//! `generated_traversal` trait receiver) with the NEW backend's free
//! `extract_<kind>_header` / `extract_id_contents` functions -- which, because
//! the NEW backend does not skip whitespace, model several EXTRA structural
//! positions (interstitial `whitespaces` nodes) that shift the `child_N`
//! field indices for `@ID`/`@Media`/`@Types`. The migration is
//! behavior-preserving: the model and the recovery diagnostics must not
//! change.
//!
//! The VALID case is covered by `headers-speaker-info.cha` (multi-language
//! `@ID` codes, several optional `@ID` fields genuinely absent), read
//! verbatim from `corpus/reference/core/` like the B2a dispatch fixtures.
//! Every MALFORMED fixture below is a minimal hand-written snippet (not a new
//! `.cha` file). Every diagnostic and model value pinned here was captured by
//! RUNNING the pre-migration (OLD-API) parser (`cargo test -p
//! talkbank-parser --test header_internals_migration --no-capture
//!`), not guessed. Several of the malformed fixtures turned
//! out empirically to make the WHOLE header fail tree-sitter's structural
//! parse (becoming a document-level ERROR handled by the already-migrated
//! Task B1 entry point, not a clean header node with an internally-Missing
//! field), rather than exercising the specific `required_field`/"missing
//! contents" diagnostic arms inside these files; that is itself a pinned,
//! real fact about current behavior worth locking down, not a test-design
//! defect, and `participants_missing_role` DOES reach the intended internal
//! (`parse_participant_entry`'s "role cannot be empty" rejection).

use talkbank_model::ErrorCollector;
use talkbank_model::model::Line;
use talkbank_parser::TreeSitterParser;

/// One diagnostic: (code, span start, span end, message).
type Diag = (String, usize, usize, String);

/// Render one line as a stable structural string: the full `{:?}` of the
/// `Header` payload for a header line, `"Utterance"` for an utterance line,
/// or the kept bytes of an unreadable line.
fn line_repr(line: &Line) -> String {
    match line {
        Line::Record(record) => format!("Record({:?})", record.recovery()),
        Line::Unreadable(line) => match line.bytes() {
            talkbank_model::UnreadableBytes::Written(text) => format!("Unreadable({text:?})"),
            talkbank_model::UnreadableBytes::Blank => "Unreadable(blank)".to_owned(),
        },
        Line::Header(header) => format!("{:?}", header.header()),
        Line::Utterance(_) => "Utterance".to_string(),
    }
}

fn line_reprs(lines: &[Line]) -> Vec<String> {
    lines.iter().map(line_repr).collect()
}

/// Parse `input` at the real streaming boundary and return the line
/// representations plus every collected diagnostic as `(code, start, end,
/// message)` tuples.
struct HeaderObservation<'source> {
    source: &'source str,
    chat: talkbank_model::LenientChatFile,
    diags: Vec<Diag>,
}

impl HeaderObservation<'_> {
    fn into_parts(self) -> (Vec<String>, Vec<Diag>) {
        (line_reprs(self.chat.lines().as_slice()), self.diags)
    }

    fn assert_rejected_language_source(
        &self,
        expected: &str,
        failure: talkbank_model::model::LanguageHeaderFailure,
    ) {
        let raw = self
            .chat
            .headers()
            .find_map(|header| {
                let talkbank_model::model::Header::UnparsedLanguages(raw) = header else {
                    return None;
                };
                Some(raw)
            })
            .expect("retained language rejection");
        assert_eq!(raw.source(), expected);
        assert_eq!(raw.failure(), failure);
        let span = raw.location().span().expect("source location");
        assert_eq!(&self.source[span.start()..span.end()], expected);
    }
}

fn parse_lines_and_diags(input: &str) -> HeaderObservation<'_> {
    let parser = TreeSitterParser::new().expect("grammar loads");
    let errors = ErrorCollector::new();
    let chat = parser.parse_chat_file_streaming(input, &errors);
    let diags = errors
        .into_vec()
        .into_iter()
        .map(|d| {
            (
                d.code.as_str().to_string(),
                d.location.span().expect("located diagnostic").start(),
                d.location.span().expect("located diagnostic").end(),
                d.message,
            )
        })
        .collect();
    HeaderObservation {
        source: input,
        chat,
        diags,
    }
}

/// Guards: Speaker information headers retain all declared payloads and document order.
/// Kind: boundary
/// Not a type: Header source admission owns real native ranges before closed model variants
///   preserve optional fields and explicit rejected content. The fixture observation retains its
///   exact source model and findings together. The exact speaker-info reference must decode its
///   seventeen headers and utterance rows including special speaker code birth and language fields.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn headers_speaker_info_fixture_parses_with_zero_diagnostics() {
    let input = include_str!("../../../../corpus/reference/core/headers-speaker-info.cha");
    let (reprs, diags) = parse_lines_and_diags(input).into_parts();

    assert!(
        diags.is_empty(),
        "headers-speaker-info.cha must produce zero diagnostics, got: {diags:?}"
    );

    let expected: Vec<&str> = vec![
        r#"Utf8"#,
        r#"Begin"#,
        r#"Languages { codes: LanguageCodes([LanguageCode("eng"), LanguageCode("ara")]) }"#,
        r#"Participants { entries: ParticipantEntries([ParticipantEntry { speaker_code: SpeakerCode("CHI"), details: Complete { name: None, role: ParticipantRole("Child") } }, ParticipantEntry { speaker_code: SpeakerCode("MOT"), details: Complete { name: None, role: ParticipantRole("Mother") } }, ParticipantEntry { speaker_code: SpeakerCode("F_A_T"), details: Complete { name: None, role: ParticipantRole("Father") } }]) }"#,
        r#"ID(IDHeader { language: LanguageCodes([LanguageCode("eng"), LanguageCode("ara")]), corpus: CorpusName("corpus"), speaker: SpeakerCode("CHI"), age: Some(Valid { years: 1, months: Some(8), days: Some(2), raw: "1;08.02" }), sex: Some(Female), group: Some(GroupName("normal")), ses: None, role: ParticipantRole("Child"), education: None, custom_field: None })"#,
        r#"ID(IDHeader { language: LanguageCodes([LanguageCode("eng"), LanguageCode("ara")]), corpus: CorpusName("corpus"), speaker: SpeakerCode("MOT"), age: None, sex: Some(Female), group: None, ses: None, role: ParticipantRole("Mother"), education: None, custom_field: None })"#,
        r#"ID(IDHeader { language: LanguageCodes([LanguageCode("eng"), LanguageCode("ara")]), corpus: CorpusName("corpus"), speaker: SpeakerCode("F_A_T"), age: None, sex: None, group: None, ses: None, role: ParticipantRole("Father"), education: None, custom_field: None })"#,
        r#"Birth { participant: SpeakerCode("CHI"), spacing: Separated, date: Valid(CheckedChatDate { day: 28, month: Jun, year: 2001, raw: "28-JUN-2001" }) }"#,
        r#"Birth { participant: SpeakerCode("MOT"), spacing: Separated, date: Valid(CheckedChatDate { day: 15, month: Mar, year: 1975, raw: "15-MAR-1975" }) }"#,
        r#"Birthplace { participant: SpeakerCode("MOT"), spacing: Separated, place: BirthplaceDescription("Taipei, Taiwan") }"#,
        r#"L1Of { participant: SpeakerCode("F_A_T"), spacing: Separated, language: LanguageCode("ara") }"#,
        r#"Comment { content: CommentContent(BulletContent { segments: BulletContentSegments([Text(BulletContentText { text: "Speaker info headers: @Birth of, @Birthplace of, @L1 of" })]) }) }"#,
        r#"Comment { content: CommentContent(BulletContent { segments: BulletContentSegments([Text(BulletContentText { text: "Constructs: birth_of_header, birthplace_of_header, l1_of_header," }), Continuation, Text(BulletContentText { text: "age_format, multiple @Languages codes, participant with special chars" })]) }) }"#,
        r#"Utterance"#,
        r#"Utterance"#,
        r#"Utterance"#,
        r#"End"#,
    ];
    assert_eq!(
        reprs, expected,
        "headers-speaker-info.cha model output changed"
    );
}

/// `@ID` with every field after `speaker` entirely absent (no pipes at all
/// past the third field). Empirically this makes the WHOLE `@ID` line fail
/// tree-sitter's structural parse (an ERROR at the document level, handled by
/// the already-migrated Task B1 entry point via
/// `report_top_level_dependent_tier_error`), not a clean `id_header` node
/// with an internally-`Absent` role; `parse_id_header`'s own
/// `required_field`/`optional_field` diagnostic arms are not reached by this
/// fixture (they are documented as malformed-only / effectively unreachable
/// from a structurally-recovered `id_header`, consistent with what is
/// observed here).
const ID_MISSING_TAIL: &str = "\
@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Child
@ID:\teng|corpus|CHI
*CHI:\thello .
@End
";

/// `@Participants` with a participant that has a speaker code but no
/// following role word: exercises the participant-entry "role cannot be
/// empty" rejection (`parse_participant_entry`, the ONE inner malformed case
/// among these fixtures that reaches the intended per-file logic, since the
/// OUTER `extract_participants_header` content read still succeeds).
const PARTICIPANTS_MISSING_ROLE: &str = "\
@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI
@ID:\teng|corpus|CHI|||||Child|||
*CHI:\thello .
@End
";

/// `@Media` with empty contents (nothing after the tab). The body is optional
/// in the grammar, so this is a clean `media_header` node with no body: the
/// one empty-content state, refused by validation (E553), with no parse
/// diagnostic and no recovery node.
const MEDIA_EMPTY_CONTENTS: &str = "\
@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Child
@ID:\teng|corpus|CHI|||||Child|||
@Media:\t
*CHI:\thello .
@End
";

/// `@Languages` with a digit-only token (the `language_code` grammar rule is
/// `/[a-z]{2,4}/`, so `123` cannot match it). Empirically this makes the
/// WHOLE `@Languages` line fail tree-sitter's structural parse (a
/// document-level `E316`), not a clean `languages_header` node reaching
/// `parse_languages_header`'s internals.
const LANGUAGES_DIGIT_TOKEN: &str = "\
@UTF8
@Begin
@Languages:\t123
@Participants:\tCHI Child
@ID:\teng|corpus|CHI|||||Child|||
*CHI:\thello .
@End
";

/// `@Languages` with entirely EMPTY contents (nothing between the tab and the
/// newline). Unlike `LANGUAGES_DIGIT_TOKEN` above, tree-sitter's structural
/// parse of the SURROUNDING `languages_header` succeeds here: empirically
/// (`tree-sitter parse`, `-c` CST dump) this produces a PRESENT, zero-width
/// `languages_contents` node whose only child is a zero-width MISSING
/// `language_code` placeholder at the first (non-repeated) position. That is
/// the pre-existing bug fixture: `parse_languages_header`'s un-migrated inner
/// loop used to read the MISSING placeholder's (empty) `utf8_text` straight
/// into `LanguageCode::new`, which panicked on empty input; the inner loop
/// now refuses the placeholder instead.
const LANGUAGES_EMPTY_CONTENTS: &str = "\
@UTF8
@Begin
@Languages:\t
@Participants:\tCHI Child
@ID:\teng|corpus|CHI|||||Child|||
*CHI:\thello .
@End
";

/// `@Situation` with empty contents. The description is optional in the
/// grammar, so this is a clean `situation_header` with no description: the
/// one empty-content state, refused by validation (E553). Until 2026-10-31
/// recovery inserted a zero-width MISSING `continuation` (E342) and the
/// lowering fabricated an empty description.
const SITUATION_EMPTY_CONTENTS: &str = "\
@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Child
@ID:\teng|corpus|CHI|||||Child|||
@Situation:\t
*CHI:\thello .
@End
";

/// `@Types` with only the design field present (activity and group absent).
/// Empirically this makes the WHOLE `@Types` line fail tree-sitter's
/// structural parse (a document-level `E316`), not a clean `types_header`
/// node reaching `parse_types_header`'s "missing activity field"
/// short-circuit.
const TYPES_MISSING_ACTIVITY_AND_GROUP: &str = "\
@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Child
@ID:\teng|corpus|CHI|||||Child|||
@Types:\tlong
*CHI:\thello .
@End
";

/// Guards: Truncated ID source retains structural recovery without inventing fields.
/// Kind: boundary
/// Not a type: Header source admission owns real native ranges before closed model variants
///   preserve optional fields and explicit rejected content. The fixture observation retains its
///   exact source model and findings together. The raw eng-corpus-CHI ID must emit E316 at its
///   actual extent; the participant join's E522 is validation's, not the parser's.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn id_missing_tail_keeps_structural_recovery_without_a_fabricated_header() {
    let (reprs, diags) = parse_lines_and_diags(ID_MISSING_TAIL).into_parts();

    let expected: Vec<&str> = vec![
        r#"Utf8"#,
        r#"Begin"#,
        r#"Languages { codes: LanguageCodes([LanguageCode("eng")]) }"#,
        r#"Participants { entries: ParticipantEntries([ParticipantEntry { speaker_code: SpeakerCode("CHI"), details: Complete { name: None, role: ParticipantRole("Child") } }]) }"#,
        r#"Unreadable("@ID:\teng|corpus|CHI")"#,
        r#"Utterance"#,
        r#"End"#,
    ];
    assert_eq!(reprs, expected, "id_missing_tail model output changed");

    assert_eq!(
        diags,
        vec![(
            "E316".to_string(),
            54,
            73,
            "Unparsable content at file level: '@ID:\teng|corpus|CHI'".to_string(),
        ),],
        "id_missing_tail diagnostics changed, got: {diags:?}"
    );
}

/// Guards: Missing participant roles remain explicit model recovery.
/// Kind: boundary
/// Not a type: Header source admission owns real native ranges before closed model variants
///   preserve optional fields and explicit rejected content. The fixture observation retains its
///   exact source model and findings together. The raw CHI-only declaration must retain MissingRole
///   and one E513 at bytes forty-four through forty-seven.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn participants_missing_role_retains_explicit_entry_with_e513() {
    let (reprs, diags) = parse_lines_and_diags(PARTICIPANTS_MISSING_ROLE).into_parts();

    let expected: Vec<&str> = vec![
        r#"Utf8"#,
        r#"Begin"#,
        r#"Languages { codes: LanguageCodes([LanguageCode("eng")]) }"#,
        r#"Participants { entries: ParticipantEntries([ParticipantEntry { speaker_code: SpeakerCode("CHI"), details: MissingRole }]) }"#,
        r#"ID(IDHeader { language: LanguageCodes([LanguageCode("eng")]), corpus: CorpusName("corpus"), speaker: SpeakerCode("CHI"), age: None, sex: None, group: None, ses: None, role: ParticipantRole("Child"), education: None, custom_field: None })"#,
        r#"Utterance"#,
        r#"End"#,
    ];
    assert_eq!(
        reprs, expected,
        "participants_missing_role model output changed"
    );

    assert_eq!(
        diags,
        vec![(
            "E513".to_string(),
            44,
            47,
            "Participant role cannot be empty".to_string(),
        ),],
        "participants_missing_role diagnostics changed, got: {diags:?}"
    );
}

/// Guards: Empty Media source retains explicit empty-content identity.
/// Kind: boundary
/// Not a type: Header source admission owns real native ranges before closed model variants
///   preserve optional fields and explicit rejected content. The fixture observation retains its
///   exact source model and findings together. The raw Media header with no body must retain
///   Structured Media EmptyContent and zero parse findings.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn media_empty_contents_is_empty_content_without_a_fabricated_header() {
    let (reprs, diags) = parse_lines_and_diags(MEDIA_EMPTY_CONTENTS).into_parts();

    let expected: Vec<&str> = vec![
        r#"Utf8"#,
        r#"Begin"#,
        r#"Languages { codes: LanguageCodes([LanguageCode("eng")]) }"#,
        r#"Participants { entries: ParticipantEntries([ParticipantEntry { speaker_code: SpeakerCode("CHI"), details: Complete { name: None, role: ParticipantRole("Child") } }]) }"#,
        r#"ID(IDHeader { language: LanguageCodes([LanguageCode("eng")]), corpus: CorpusName("corpus"), speaker: SpeakerCode("CHI"), age: None, sex: None, group: None, ses: None, role: ParticipantRole("Child"), education: None, custom_field: None })"#,
        r#"EmptyContent(Plain { kind: Structured(Media), separator: WrittenSeparator })"#,
        r#"Utterance"#,
        r#"End"#,
    ];
    assert_eq!(reprs, expected, "media_empty_contents model output changed");

    assert!(
        diags.is_empty(),
        "media_empty_contents diagnostics changed, got: {diags:?}"
    );
}

/// Guards: Numeric language source retains rejected syntax and its original range.
/// Kind: boundary
/// Not a type: Header source admission owns real native ranges before closed model variants
///   preserve optional fields and explicit rejected content. The fixture observation retains its
///   exact source model and findings together. The actual Languages 123 bytes must yield
///   UnparsedLanguages Syntax and the exact E316 document-level diagnostic from one parse.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn languages_digit_token_yields_e316_via_document_level_recovery() {
    let observed = parse_lines_and_diags(LANGUAGES_DIGIT_TOKEN);
    observed.assert_rejected_language_source(
        "@Languages:\t123",
        talkbank_model::model::LanguageHeaderFailure::Syntax,
    );
    let (mut reprs, diags) = observed.into_parts();
    reprs.retain(|line| !line.starts_with("UnparsedLanguages("));

    let expected: Vec<&str> = vec![
        r#"Utf8"#,
        r#"Begin"#,
        r#"Participants { entries: ParticipantEntries([ParticipantEntry { speaker_code: SpeakerCode("CHI"), details: Complete { name: None, role: ParticipantRole("Child") } }]) }"#,
        r#"ID(IDHeader { language: LanguageCodes([LanguageCode("eng")]), corpus: CorpusName("corpus"), speaker: SpeakerCode("CHI"), age: None, sex: None, group: None, ses: None, role: ParticipantRole("Child"), education: None, custom_field: None })"#,
        r#"Utterance"#,
        r#"End"#,
    ];
    assert_eq!(
        reprs, expected,
        "languages_digit_token model output changed"
    );

    assert_eq!(
        diags,
        vec![(
            "E316".to_string(),
            13,
            28,
            "Unparsable content at file level: '@Languages:\t123'".to_string(),
        ),],
        "languages_digit_token diagnostics changed, got: {diags:?}"
    );
}

/// Regression pin for the pre-existing panic bug (see `LANGUAGES_EMPTY_CONTENTS`'s
/// doc comment): a MISSING `language_code` at the required first position of
/// `languages_contents` used to reach `LanguageCode::new` with empty text and
/// panic. After the fix, `parse_languages_header`'s inner loop is migrated to
/// the typed `NodeSlot`-exhaustive template, so the MISSING placeholder is
/// type-distinct from Present and is reported as a diagnostic instead.
/// Guards: Empty language source retains rejected list recovery and its insertion point.
/// Kind: boundary
/// Not a type: Header source admission owns real native ranges before closed model variants
///   preserve optional fields and explicit rejected content. The fixture observation retains its
///   exact source model and findings together. The empty Languages bytes must yield
///   UnparsedLanguages List and one native missing-language E342 at byte twenty-five.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn languages_empty_contents_reports_missing_language_code_not_panic() {
    let observed = parse_lines_and_diags(LANGUAGES_EMPTY_CONTENTS);
    observed.assert_rejected_language_source(
        "@Languages:\t\n",
        talkbank_model::model::LanguageHeaderFailure::List,
    );
    let (mut reprs, diags) = observed.into_parts();
    reprs.retain(|line| !line.starts_with("UnparsedLanguages("));

    let expected: Vec<&str> = vec![
        r#"Utf8"#,
        r#"Begin"#,
        r#"Participants { entries: ParticipantEntries([ParticipantEntry { speaker_code: SpeakerCode("CHI"), details: Complete { name: None, role: ParticipantRole("Child") } }]) }"#,
        r#"ID(IDHeader { language: LanguageCodes([LanguageCode("eng")]), corpus: CorpusName("corpus"), speaker: SpeakerCode("CHI"), age: None, sex: None, group: None, ses: None, role: ParticipantRole("Child"), education: None, custom_field: None })"#,
        r#"Utterance"#,
        r#"End"#,
    ];
    assert_eq!(
        reprs, expected,
        "languages_empty_contents model output changed"
    );

    // ONE E342 at the zero-width span: the region-level `check_not_missing`
    // diagnostic. The whole-tree backstop's own candidate for the same MISSING
    // node is suppressed, since 2026-09-08, by a dedup that treats a region
    // diagnostic zero-width at the candidate's point and of the same code as
    // covering it; until then only span overlap counted, a zero-width span
    // overlaps nothing, and this test pinned two diagnostics for one node as
    // the documented "zero-width MISSING dedup asymmetry".
    assert_eq!(
        diags,
        vec![
            (
                "E342".to_string(),
                25,
                25,
                "Tree-sitter error recovery: MISSING 'language_code' node inserted in languages_contents".to_string(),
            ),
        ],
        "languages_empty_contents diagnostics changed, got: {diags:?}"
    );
}

/// Guards: Empty Situation source retains explicit text empty-content identity.
/// Kind: boundary
/// Not a type: Header source admission owns real native ranges before closed model variants
///   preserve optional fields and explicit rejected content. The fixture observation retains its
///   exact source model and findings together. The raw Situation header with no body must remain
///   Text Situation EmptyContent without an invented description.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn situation_empty_contents_is_empty_content_not_an_empty_description() {
    let (reprs, diags) = parse_lines_and_diags(SITUATION_EMPTY_CONTENTS).into_parts();

    let expected: Vec<&str> = vec![
        r#"Utf8"#,
        r#"Begin"#,
        r#"Languages { codes: LanguageCodes([LanguageCode("eng")]) }"#,
        r#"Participants { entries: ParticipantEntries([ParticipantEntry { speaker_code: SpeakerCode("CHI"), details: Complete { name: None, role: ParticipantRole("Child") } }]) }"#,
        r#"ID(IDHeader { language: LanguageCodes([LanguageCode("eng")]), corpus: CorpusName("corpus"), speaker: SpeakerCode("CHI"), age: None, sex: None, group: None, ses: None, role: ParticipantRole("Child"), education: None, custom_field: None })"#,
        r#"EmptyContent(Plain { kind: Text(Situation), separator: WrittenSeparator })"#,
        r#"Utterance"#,
        r#"End"#,
    ];
    assert_eq!(
        reprs, expected,
        "situation_empty_contents model output changed"
    );

    assert!(
        diags.is_empty(),
        "situation_empty_contents diagnostics changed, got: {diags:?}"
    );
}

/// Guards: Incomplete Types source retains explicit unsupported header recovery.
/// Kind: boundary
/// Not a type: Header source admission owns real native ranges before closed model variants
///   preserve optional fields and explicit rejected content. The fixture observation retains its
///   exact source model and findings together. The literal long-only Types body must retain its
///   original text and one E316 over bytes ninety-five through ninety-nine.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn types_missing_activity_and_group_yields_e316_via_document_level_recovery() {
    let (reprs, diags) = parse_lines_and_diags(TYPES_MISSING_ACTIVITY_AND_GROUP).into_parts();

    let expected: Vec<&str> = vec![
        r#"Utf8"#,
        r#"Begin"#,
        r#"Languages { codes: LanguageCodes([LanguageCode("eng")]) }"#,
        r#"Participants { entries: ParticipantEntries([ParticipantEntry { speaker_code: SpeakerCode("CHI"), details: Complete { name: None, role: ParticipantRole("Child") } }]) }"#,
        r#"ID(IDHeader { language: LanguageCodes([LanguageCode("eng")]), corpus: CorpusName("corpus"), speaker: SpeakerCode("CHI"), age: None, sex: None, group: None, ses: None, role: ParticipantRole("Child"), education: None, custom_field: None })"#,
        r#"Unknown { text: NonEmpty(NonEmptyString("@Types:\tlong")), parse_reason: Some("Malformed or unsupported header content"), suggested_fix: None }"#,
        r#"Utterance"#,
        r#"End"#,
    ];
    assert_eq!(
        reprs, expected,
        "types_missing_activity_and_group model output changed"
    );

    // The field group is optional in the grammar, so the ERROR now sits
    // inside the header, where the field group belongs, and is reported at
    // its own span; the header is not lowered, as before.
    assert_eq!(
        diags,
        vec![(
            "E316".to_string(),
            95,
            99,
            "Unparsable content: 'long'".to_string(),
        ),],
        "types_missing_activity_and_group diagnostics changed, got: {diags:?}"
    );
}
