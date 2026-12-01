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

//! Insta snapshot tests for lexer token streams.
//!
//! These tests produce YAML snapshots of token streams that can be
//! visually inspected to verify correctness, especially for rich tokens
//! with internal structure (`IdFields`, `GraRelation`, `MorWord`, `TypesFields`).

use insta::assert_yaml_snapshot;
use serde::Serialize;
use talkbank_parser_re2c::lexer::{
    COND_GRA_CONTENT, COND_ID_CONTENT, COND_INITIAL, COND_MOR_CONTENT, COND_PHO_CONTENT,
    COND_SIN_CONTENT, COND_TIER_CONTENT, COND_TYPES_CONTENT, Lexer,
};

/// A serializable view of a token for snapshots.
#[derive(Serialize)]
struct TokenView<'source> {
    kind: String,
    text: &'source str,
}

fn lex_snapshot(
    input: &str,
    condition: talkbank_parser_re2c::lexer::StartCondition,
) -> Vec<TokenView<'_>> {
    Lexer::new(input, condition)
        .map(|(tok, _span)| {
            let mut kind = format!("{tok:?}");
            if let Some(payload_start) = kind.find('(') {
                kind.truncate(payload_start);
            }
            TokenView {
                kind,
                text: tok.text(),
            }
        })
        .collect()
}

// ═══════════════════════════════════════════════════════════════
// @ID, verify all 10 fields are captured in one token
// ═══════════════════════════════════════════════════════════════

// Test state re2c-token-snapshots: the native lexer runs in memory on literal source bytes,
// and insta compares against committed snapshot files; it writes a pending .snap.new file only
// when a comparison fails.

// Test concurrency re2c-snapshot-isolation: each test owns its lexer and source; snapshot
// names are unique, so no two tests write the same pending file, and no test changes the
// environment.

/// Guards: Complete ID lexing preserves its authored field token stream.
/// Kind: wire
/// Not a type: `TokenView` now borrows the original token payload and retains the committed Debug projection.
///   Duplicate discriminant formatting and the fabricated question-mark fallback are removed. The full age sex group and role bytes must produce the committed token projection.
/// State: [re2c-token-snapshots]
/// Concurrency: [re2c-snapshot-isolation]
#[test]
fn snapshot_id_full() {
    let tokens = lex_snapshot(
        "@ID:\teng|corpus|CHI|3;00.|female|typical||Child|||\n",
        COND_INITIAL,
    );
    assert_yaml_snapshot!(tokens);
}

/// Guards: Empty ID fields retain the minimal speaker and role token projection.
/// Kind: wire
/// Not a type: `TokenView` now borrows the original token payload and retains the committed Debug projection.
///   Duplicate discriminant formatting and the fabricated question-mark fallback are removed. Consecutive pipes in the MOT header exercise native field extraction.
/// State: [re2c-token-snapshots]
/// Concurrency: [re2c-snapshot-isolation]
#[test]
fn snapshot_id_minimal() {
    let tokens = lex_snapshot("@ID:\teng|corpus|MOT|||||Mother|||\n", COND_INITIAL);
    assert_yaml_snapshot!(tokens);
}

/// Guards: ID content entry lexes its fields without a header prefix.
/// Kind: wire
/// Not a type: `TokenView` now borrows the original token payload and retains the committed Debug projection.
///   Duplicate discriminant formatting and the fabricated question-mark fallback are removed. The body-only start condition must produce the committed projection for the exact ID
///   field bytes.
/// State: [re2c-token-snapshots]
/// Concurrency: [re2c-snapshot-isolation]
#[test]
fn snapshot_id_content_isolated() {
    // Lex just the @ID body (after :\t) in isolation
    let tokens = lex_snapshot(
        "eng|corpus|CHI|3;00.|female|typical||Child|||\n",
        COND_ID_CONTENT,
    );
    assert_yaml_snapshot!(tokens);
}

// ═══════════════════════════════════════════════════════════════
// @Types, verify 3 comma-separated fields
// ═══════════════════════════════════════════════════════════════

/// Guards: Types headers retain their comma-delimited lexical projection.
/// Kind: wire
/// Not a type: `TokenView` now borrows the original token payload and retains the committed Debug projection.
///   Duplicate discriminant formatting and the fabricated question-mark fallback are removed. The longitudinal naturalistic TD bytes exercise the header-to-content lexer
///   transition.
/// State: [re2c-token-snapshots]
/// Concurrency: [re2c-snapshot-isolation]
#[test]
fn snapshot_types() {
    let tokens = lex_snapshot("@Types:\tlongitudinal, naturalistic, TD\n", COND_INITIAL);
    assert_yaml_snapshot!(tokens);
}

/// Guards: Types body entry preserves its three lexical fields.
/// Kind: wire
/// Not a type: `TokenView` now borrows the original token payload and retains the committed Debug projection.
///   Duplicate discriminant formatting and the fabricated question-mark fallback are removed. The cross toyplay TD bytes exercise direct body entry independently of the header
///   transition.
/// State: [re2c-token-snapshots]
/// Concurrency: [re2c-snapshot-isolation]
#[test]
fn snapshot_types_content_isolated() {
    let tokens = lex_snapshot("cross, toyplay, TD\n", COND_TYPES_CONTENT);
    assert_yaml_snapshot!(tokens);
}

// ═══════════════════════════════════════════════════════════════
// @Languages, comma-separated language codes
// ═══════════════════════════════════════════════════════════════

/// Guards: Multiple language declarations retain their lexical sequence.
/// Kind: wire
/// Not a type: `TokenView` now borrows the original token payload and retains the committed Debug projection.
///   Duplicate discriminant formatting and the fabricated question-mark fallback are removed. The eng fra zho comma-delimited byte sequence has a committed native token
///   projection.
/// State: [re2c-token-snapshots]
/// Concurrency: [re2c-snapshot-isolation]
#[test]
fn snapshot_languages() {
    let tokens = lex_snapshot("@Languages:\teng, fra, zho\n", COND_INITIAL);
    assert_yaml_snapshot!(tokens);
}

// ═══════════════════════════════════════════════════════════════
// @Participants, structured speaker+name entries
// ═══════════════════════════════════════════════════════════════

/// Guards: Participant declarations retain all three speaker-role pairs.
/// Kind: wire
/// Not a type: `TokenView` now borrows the original token payload and retains the committed Debug projection.
///   Duplicate discriminant formatting and the fabricated question-mark fallback are removed. Exact CHI MOT FAT labels and role spellings exercise native participant token
///   extraction.
/// State: [re2c-token-snapshots]
/// Concurrency: [re2c-snapshot-isolation]
#[test]
fn snapshot_participants() {
    let tokens = lex_snapshot(
        "@Participants:\tCHI Target_Child, MOT Mother, FAT Father\n",
        COND_INITIAL,
    );
    assert_yaml_snapshot!(tokens);
}

// ═══════════════════════════════════════════════════════════════
// @Media, filename, type, status
// ═══════════════════════════════════════════════════════════════

/// Guards: Media header lexing preserves filename and audio type.
/// Kind: wire
/// Not a type: `TokenView` now borrows the original token payload and retains the committed Debug projection.
///   Duplicate discriminant formatting and the fabricated question-mark fallback are removed. The recording audio bytes exercise the media state transition.
/// State: [re2c-token-snapshots]
/// Concurrency: [re2c-snapshot-isolation]
#[test]
fn snapshot_media_simple() {
    let tokens = lex_snapshot("@Media:\trecording, audio\n", COND_INITIAL);
    assert_yaml_snapshot!(tokens);
}

/// Guards: Media lexing retains the explicit missing video status.
/// Kind: wire
/// Not a type: `TokenView` now borrows the original token payload and retains the committed Debug projection.
///   Duplicate discriminant formatting and the fabricated question-mark fallback are removed. The third media field is a native byte interpretation that the closed token kind
///   cannot establish.
/// State: [re2c-token-snapshots]
/// Concurrency: [re2c-snapshot-isolation]
#[test]
fn snapshot_media_with_status() {
    let tokens = lex_snapshot("@Media:\trecording, video, missing\n", COND_INITIAL);
    assert_yaml_snapshot!(tokens);
}

// ═══════════════════════════════════════════════════════════════
// %mor, rich MorWord tokens
// ═══════════════════════════════════════════════════════════════

/// Guards: MOR lexing preserves pronoun verb noun inflection and terminator tokens.
/// Kind: wire
/// Not a type: `TokenView` now borrows the original token payload and retains the committed Debug projection.
///   Duplicate discriminant formatting and the fabricated question-mark fallback are removed. The I want cookie-PL sequence has a committed lexical projection separate from
///   shared-model parsing.
/// State: [re2c-token-snapshots]
/// Concurrency: [re2c-snapshot-isolation]
#[test]
fn snapshot_mor_simple() {
    let tokens = lex_snapshot("pro|I v|want n|cookie-PL .\n", COND_MOR_CONTENT);
    assert_yaml_snapshot!(tokens);
}

/// Guards: MOR clitic lexing preserves its auxiliary feature sequence.
/// Kind: wire
/// Not a type: `TokenView` now borrows the original token payload and retains the committed Debug projection.
///   Duplicate discriminant formatting and the fabricated question-mark fallback are removed. The tilde-linked it and be-Fin-Ind-Pres-S3 bytes exercise clitic extraction.
/// State: [re2c-token-snapshots]
/// Concurrency: [re2c-snapshot-isolation]
#[test]
fn snapshot_mor_with_clitic() {
    let tokens = lex_snapshot("pron|it~aux|be-Fin-Ind-Pres-S3 .\n", COND_MOR_CONTENT);
    assert_yaml_snapshot!(tokens);
}

/// Guards: MOR subcategories preserve colon-qualified categories.
/// Kind: wire
/// Not a type: `TokenView` now borrows the original token payload and retains the committed Debug projection.
///   Duplicate discriminant formatting and the fabricated question-mark fallback are removed. The pro:sub and det:art bytes must retain the intended token boundaries.
/// State: [re2c-token-snapshots]
/// Concurrency: [re2c-snapshot-isolation]
#[test]
fn snapshot_mor_subcategory() {
    let tokens = lex_snapshot("pro:sub|I det:art|the .\n", COND_MOR_CONTENT);
    assert_yaml_snapshot!(tokens);
}

// ═══════════════════════════════════════════════════════════════
// %gra, rich GraRelation tokens
// ═══════════════════════════════════════════════════════════════

/// Guards: GRA lexing retains the complete dependency relation sequence.
/// Kind: wire
/// Not a type: `TokenView` now borrows the original token payload and retains the committed Debug projection.
///   Duplicate discriminant formatting and the fabricated question-mark fallback are removed. Six authored index-head-relation triples exercise native relation token extraction.
/// State: [re2c-token-snapshots]
/// Concurrency: [re2c-snapshot-isolation]
#[test]
fn snapshot_gra() {
    let tokens = lex_snapshot(
        "1|4|NSUBJ 2|1|AUX 3|4|NSUBJ 4|0|ROOT 5|4|OBJ 6|4|PUNCT\n",
        COND_GRA_CONTENT,
    );
    assert_yaml_snapshot!(tokens);
}

// ═══════════════════════════════════════════════════════════════
// %pho, phonological words
// ═══════════════════════════════════════════════════════════════

/// Guards: Phonetic lexing preserves IPA and compound marker bytes.
/// Kind: wire
/// Not a type: `TokenView` now borrows the original token payload and retains the committed Debug projection.
///   Duplicate discriminant formatting and the fabricated question-mark fallback are removed. The wɑ+kɪŋ and hɛloʊ glyphs exercise native UTF-8 tokenization.
/// State: [re2c-token-snapshots]
/// Concurrency: [re2c-snapshot-isolation]
#[test]
fn snapshot_pho() {
    let tokens = lex_snapshot("wɑ+kɪŋ hɛloʊ .\n", COND_PHO_CONTENT);
    assert_yaml_snapshot!(tokens);
}

// ═══════════════════════════════════════════════════════════════
// %sin, sign/gesture
// ═══════════════════════════════════════════════════════════════

/// Guards: Gesture lexing preserves coded and plain sign tokens.
/// Kind: wire
/// Not a type: `TokenView` now borrows the original token payload and retains the committed Debug projection.
///   Duplicate discriminant formatting and the fabricated question-mark fallback are removed. The g:toy:dpoint hold give byte sequence has a committed native lexical projection.
/// State: [re2c-token-snapshots]
/// Concurrency: [re2c-snapshot-isolation]
#[test]
fn snapshot_sin() {
    let tokens = lex_snapshot("g:toy:dpoint hold give\n", COND_SIN_CONTENT);
    assert_yaml_snapshot!(tokens);
}

// ═══════════════════════════════════════════════════════════════
// Main tier, full token stream
// ═══════════════════════════════════════════════════════════════

/// Guards: Main-tier entry transitions through speaker words and terminator.
/// Kind: wire
/// Not a type: `TokenView` now borrows the original token payload and retains the committed Debug projection.
///   Duplicate discriminant formatting and the fabricated question-mark fallback are removed. The complete CHI hello world line exercises prefix-driven native state selection.
/// State: [re2c-token-snapshots]
/// Concurrency: [re2c-snapshot-isolation]
#[test]
fn snapshot_main_tier_simple() {
    let tokens = lex_snapshot("*CHI:\thello world .\n", COND_INITIAL);
    assert_yaml_snapshot!(tokens);
}

/// Guards: Main-tier lexing retains compound-word segmentation.
/// Kind: wire
/// Not a type: `TokenView` now borrows the original token payload and retains the committed Debug projection.
///   Duplicate discriminant formatting and the fabricated question-mark fallback are removed. The ice+cream source bytes exercise compound marker boundaries inside a full main
///   tier.
/// State: [re2c-token-snapshots]
/// Concurrency: [re2c-snapshot-isolation]
#[test]
fn snapshot_main_tier_compound() {
    let tokens = lex_snapshot("*CHI:\tI want ice+cream .\n", COND_INITIAL);
    assert_yaml_snapshot!(tokens);
}

/// Guards: Main-tier annotations preserve retrace and explanation token order.
/// Kind: wire
/// Not a type: `TokenView` now borrows the original token payload and retains the committed Debug projection.
///   Duplicate discriminant formatting and the fabricated question-mark fallback are removed. The repeated the retrace and dog explanation delimiters must retain the committed
///   sequence.
/// State: [re2c-token-snapshots]
/// Concurrency: [re2c-snapshot-isolation]
#[test]
fn snapshot_main_tier_annotations() {
    let tokens = lex_snapshot("*CHI:\tthe the [/] dog [= puppy] .\n", COND_INITIAL);
    assert_yaml_snapshot!(tokens);
}

/// Guards: Rich main-tier tokens preserve filler shortening form lengthening and postcode spelling.
/// Kind: wire
/// Not a type: `TokenView` now borrows the original token payload and retains the committed Debug projection.
///   Duplicate discriminant formatting and the fabricated question-mark fallback are removed. The combined um cause mama no trailing-off sequence exercises state interactions
///   absent from isolated leaf checks.
/// State: [re2c-token-snapshots]
/// Concurrency: [re2c-snapshot-isolation]
#[test]
fn snapshot_main_tier_rich() {
    let tokens = lex_snapshot(
        "*CHI:\t&-um (be)cause mama@f no:: +... [+ bch]\n",
        COND_INITIAL,
    );
    assert_yaml_snapshot!(tokens);
}

/// Guards: CA main-tier lexing retains the rising intonation glyph.
/// Kind: wire
/// Not a type: `TokenView` now borrows the original token payload and retains the committed Debug projection.
///   Duplicate discriminant formatting and the fabricated question-mark fallback are removed. The exact ⇗ UTF-8 bytes exercise the explicitly supported CA vocabulary.
/// State: [re2c-token-snapshots]
/// Concurrency: [re2c-snapshot-isolation]
#[test]
fn snapshot_main_tier_ca() {
    let tokens = lex_snapshot("*SPK:\trising to high ⇗\n", COND_INITIAL);
    assert_yaml_snapshot!(tokens);
}

// ═══════════════════════════════════════════════════════════════
// Full file snippet
// ═══════════════════════════════════════════════════════════════

/// Guards: Full-file lexing preserves header main-tier and MOR transitions together.
/// Kind: wire
/// Not a type: `TokenView` now borrows the original token payload and retains the committed Debug projection.
///   Duplicate discriminant formatting and the fabricated question-mark fallback are removed. The actual complete file sequence must retain its committed token order across lexer
///   states.
/// State: [re2c-token-snapshots]
/// Concurrency: [re2c-snapshot-isolation]
#[test]
fn snapshot_full_file_snippet() {
    let tokens = lex_snapshot(
        "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Child, MOT Mother\n@ID:\teng|corpus|CHI|3;00.||||Child|||\n*CHI:\thello .\n%mor:\tn|hello .\n@End\n",
        COND_INITIAL,
    );
    assert_yaml_snapshot!(tokens);
}

// ═══════════════════════════════════════════════════════════════
// Tier content with bullets
// ═══════════════════════════════════════════════════════════════

/// Guards: Dependent-tier content lexing preserves embedded timing delimiters.
/// Kind: wire
/// Not a type: `TokenView` now borrows the original token payload and retains the committed Debug projection.
///   Duplicate discriminant formatting and the fabricated question-mark fallback are removed. Raw U+0015 and `100_200` bytes require native tokenization at the generic tier entry.
/// State: [re2c-token-snapshots]
/// Concurrency: [re2c-snapshot-isolation]
#[test]
fn snapshot_tier_with_bullet() {
    let tokens = lex_snapshot(
        "some text \u{0015}100_200\u{0015} more text\n",
        COND_TIER_CONTENT,
    );
    assert_yaml_snapshot!(tokens);
}

/// Guards: Comment lexing preserves the following tabbed continuation.
/// Kind: wire
/// Not a type: `TokenView` now borrows the original token payload and retains the committed Debug projection.
///   Duplicate discriminant formatting and the fabricated question-mark fallback are removed. Physical newline and tab bytes must remain in the committed token projection.
/// State: [re2c-token-snapshots]
/// Concurrency: [re2c-snapshot-isolation]
#[test]
fn snapshot_comment_with_continuation() {
    let tokens = lex_snapshot(
        "@Comment:\tThis is a long comment\n\tthat continues here\n",
        COND_INITIAL,
    );
    assert_yaml_snapshot!(tokens);
}
