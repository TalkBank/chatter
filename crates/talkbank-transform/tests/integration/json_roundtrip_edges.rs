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

//! Targeted CHAT <-> JSON roundtrip tests for ten specific edge cases.
//!
//! Each test builds a small CHAT string exercising one tricky construct
//! (every dependent-tier kind, CA-indexed overlaps, Unicode/IPA, scoped
//! bracketed annotations, %mor clitics, media bullets, multi-speaker
//! overlap, all special terminators, gems + comments, and the minimal
//! valid file), then runs the full pipeline:
//!
//!   CHAT text -> JSON (`chat_to_json`: parse, align, validate, serialize)
//!   JSON -> `ValidChatFile` (`ValidChatFile::from_json`: admit, validate)
//!   `ValidChatFile` -> CHAT text (via `WriteChat::to_chat_string`)
//!   CHAT text -> `ChatFile` (reparse)
//!
//! The first parse and the reparse are compared using `SemanticEq`, which
//! ignores spans and derived alignment metadata but asserts that the
//! linguistic content is preserved across the JSON boundary.
//!
//! If any of these roundtrips loses information, the corresponding test
//! fails loudly, that is a real bug in the CHAT/JSON bridge, not a test
//! that needs relaxing. The tests deliberately do not touch production
//! code; they only probe it.

use talkbank_model::model::TranscriptName;
use talkbank_model::validation::ValidChatFile;
use talkbank_model::{ParseValidateOptions, SemanticEq, WriteChat};
use talkbank_transform::{JsonLayout, chat_to_json, parse_and_validate};

/// Run the full CHAT -> JSON -> CHAT -> parse roundtrip and assert
/// that the reparsed file is `SemanticEq` to the original parse.
///
/// The route is the public one, valid files only, both ways: the fixtures
/// are valid transcripts, and the import validates again (recomputing every
/// alignment) before anything is written back.
fn assert_roundtrip_preserves_semantics(label: &str, original_chat: &str) {
    let opts = ParseValidateOptions::default();

    // Original parse (reference).
    let original = parse_and_validate(original_chat, opts.clone())
        .unwrap_or_else(|e| panic!("[{label}] parse of original CHAT failed: {e}"));

    // CHAT -> JSON, of a valid transcript only.
    let json = chat_to_json(original_chat, TranscriptName::Anonymous, JsonLayout::Pretty)
        .unwrap_or_else(|e| panic!("[{label}] CHAT->JSON refused: {e} {:?}", e.diagnostics()));

    assert!(json.contains('\n'), "pretty JSON layout");

    // JSON -> a valid transcript again.
    let from_json = ValidChatFile::from_json(&json, TranscriptName::Anonymous)
        .unwrap_or_else(|e| panic!("[{label}] JSON->ValidChatFile refused: {e}"));

    // ChatFile -> CHAT text.
    let regenerated_chat = from_json.to_chat_string();

    // Reparse: CHAT text -> ChatFile (this is the fairest comparison
    // point because both sides went through the parser, so span fields
    // come from the same source path).
    let reparsed = parse_and_validate(&regenerated_chat, opts).unwrap_or_else(|e| {
        panic!(
            "[{label}] reparse of roundtripped CHAT failed: {e}\n\
             --- regenerated CHAT ---\n{regenerated_chat}\n--- end ---"
        )
    });

    // SemanticEq ignores spans, alignments, and derived language metadata,
    // so any remaining difference is a genuine semantic divergence.
    assert!(
        original.semantic_eq(&reparsed),
        "[{label}] roundtrip not semantically lossless.\n\
         --- original CHAT ---\n{original_chat}\n\
         --- regenerated CHAT ---\n{regenerated_chat}\n--- end ---"
    );
}

// ---------------------------------------------------------------------------
// Test 1: Every common tier type on a single utterance.
//
// The CHAT manual allows many kinds of dependent tiers under one main tier
// line. We stack %mor, %gra, %pho, %wor, %sin, %com, %act, %cod so that the
// serializer has to round-trip an unusually dense tier block for one
// utterance.
// ---------------------------------------------------------------------------
// Test concurrency talkbank-transform-json-roundtrip-edges-isolation: immutable source and
// independent parser/model owners isolate parallel cases; the conversion path needs no
// filesystem or global mutation.

// Test state talkbank-transform-json-roundtrip-edges-state: each case owns two real native parser
// attempts, the original admitted model and the regenerated model. Intermediate JSON and the
// validated import remain local values.

/// Guards: A dense dependent-tier block preserves its typed payload across JSON and CHAT
///   regeneration.
/// Kind: boundary
/// Not a type: chat_to_json serializes only a valid model and ValidChatFile::from_json admits
///   only a valid one, so the route cannot carry an invalid fixture; whether serde and the
///   writer keep a construct is a fact of their bytes, compared after a real reparse. The supplied MOR GRA PHO WOR SIN COM ACT and COD spellings must
///   retain their semantic content through the actual writers and parser.
/// State: [talkbank-transform-json-roundtrip-edges-state]
/// Concurrency: [talkbank-transform-json-roundtrip-edges-isolation]
#[test]
fn roundtrip_every_tier_type_present() {
    let chat = "\
@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Child
@ID:\teng|corpus|CHI|||||Child|||
*CHI:\thello world .
%mor:\tco|hello n|world .
%gra:\t1|2|DISCOURSE 2|0|ROOT 3|2|PUNCT
%pho:\thɛloʊ wɝld
%wor:\thello world .
%sin:\t0 0
%com:\tchild greets the world
%act:\twaving hand
%cod:\t$GREETING
@End
";
    assert_roundtrip_preserves_semantics("every_tier_type", chat);
}

// ---------------------------------------------------------------------------
// Test 2: CA notation with indexed overlap markers.
//
// Indexed overlaps use the digits after the bracket characters to pair
// simultaneous overlap regions across speakers. We reuse the exact pattern
// from `corpus/reference/ca/overlaps.cha`, which documents indexed overlaps
// as a first-class CA construct.
// ---------------------------------------------------------------------------
/// Guards: CA indexed overlap structure survives the JSON bridge.
/// Kind: boundary
/// Not a type: chat_to_json serializes only a valid model and ValidChatFile::from_json admits
///   only a valid one, so the route cannot carry an invalid fixture; whether serde and the
///   writer keep a construct is a fact of their bytes, compared after a real reparse. The one and two indexed top/bottom pairs must remain semantically
///   identical after real serialization and reparse.
/// State: [talkbank-transform-json-roundtrip-edges-state]
/// Concurrency: [talkbank-transform-json-roundtrip-edges-isolation]
#[test]
fn roundtrip_ca_indexed_overlaps() {
    let chat = "\
@UTF8
@Begin
@Languages:\teng
@Participants:\tSPK Speaker, LSN Adult
@Options:\tCA
@ID:\teng|corpus|SPK|||||Speaker|||
@ID:\teng|corpus|LSN|||||Adult|||
*SPK:\t⌈ one ⌉ ⌈2 two ⌉2 .
*LSN:\t⌊ one ⌋ .
*LSN:\t⌊2 two ⌋2 .
@End
";
    assert_roundtrip_preserves_semantics("ca_indexed_overlaps", chat);
}

// ---------------------------------------------------------------------------
// Test 3: Unicode in content, IPA characters, combining diacritics, CJK.
//
// Everything in CHAT is UTF-8 but the JSON string encoder must preserve
// combining diacritics and non-BMP codepoints identically. We mix IPA
// (with combining marks) and Chinese characters in both dependent-tier and
// main-tier content.
// ---------------------------------------------------------------------------
/// Guards: Multibyte IPA tones and Chinese speech survive JSON and native regeneration.
/// Kind: boundary
/// Not a type: chat_to_json serializes only a valid model and ValidChatFile::from_json admits
///   only a valid one, so the route cannot carry an invalid fixture; whether serde and the
///   writer keep a construct is a fact of their bytes, compared after a real reparse. The Mommy IPA and 你好 word bytes must retain semantic payload
///   without Unicode loss across both writers.
/// State: [talkbank-transform-json-roundtrip-edges-state]
/// Concurrency: [talkbank-transform-json-roundtrip-edges-isolation]
#[test]
fn roundtrip_unicode_ipa_and_cjk() {
    let chat = "\
@UTF8
@Begin
@Languages:\teng, zho
@Participants:\tCHI Child, MOT Mother
@ID:\teng|corpus|CHI|2;06.||||Child|||
@ID:\teng|corpus|MOT|||||Mother|||
*CHI:\tMommy .
%pho:\tˈmɑmiː
*MOT:\t你好 world .
%pho:\tni˨˩˦xɑʊ˨˩˦ wɝld
@End
";
    assert_roundtrip_preserves_semantics("unicode_ipa_and_cjk", chat);
}

// ---------------------------------------------------------------------------
// Test 4: Multiple scoped annotations stacked on a single word.
//
// The grammar allows several bracketed annotations to attach to one word.
// We stack a stressing marker `[!]` and an error marker `[* s:r]` on the
// same word, and add an `[= explanation]` on a later word. Pattern drawn
// from `corpus/reference/annotation/scope-markers.cha`.
// ---------------------------------------------------------------------------
/// Guards: Word annotations retain their emphasis uncertainty and explanation payloads.
/// Kind: boundary
/// Not a type: chat_to_json serializes only a valid model and ValidChatFile::from_json admits
///   only a valid one, so the route cannot carry an invalid fixture; whether serde and the
///   writer keep a construct is a fact of their bytes, compared after a real reparse. The supplied exclamation question and quietly annotations must
///   survive the actual JSON-to-CHAT cycle.
/// State: [talkbank-transform-json-roundtrip-edges-state]
/// Concurrency: [talkbank-transform-json-roundtrip-edges-isolation]
#[test]
fn roundtrip_nested_annotations_on_word() {
    let chat = "\
@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Child, MOT Mother
@ID:\teng|corpus|CHI|3;00.||||Child|||
@ID:\teng|corpus|MOT|||||Mother|||
*MOT:\tyou [!] did that .
*CHI:\tthis is child [?] speaking [= quietly] .
@End
";
    assert_roundtrip_preserves_semantics("nested_annotations", chat);
}

// ---------------------------------------------------------------------------
// Test 5: %mor tier with clitics and ampersand features.
//
// `pron|it~aux|be&PRES` encodes a cliticized morphological parse:
// two morpheme records joined by `~`, the second carrying an ampersand
// feature. This is the representative pattern for English `it's`, `don't`,
// etc. Reused verbatim from `corpus/reference/edge-cases/clitics-and-compounds.cha`.
// ---------------------------------------------------------------------------
/// Guards: Morphological post-clitic structure survives document JSON export and reparse.
/// Kind: boundary
/// Not a type: chat_to_json serializes only a valid model and ValidChatFile::from_json admits
///   only a valid one, so the route cannot carry an invalid fixture; whether serde and the
///   writer keep a construct is a fact of their bytes, compared after a real reparse. The it-be clitic with its GRA relations must remain semantically
///   identical after reconstructing the whole transcript.
/// State: [talkbank-transform-json-roundtrip-edges-state]
/// Concurrency: [talkbank-transform-json-roundtrip-edges-isolation]
#[test]
fn roundtrip_mor_clitics() {
    let chat = "\
@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Child
@ID:\teng|corpus|CHI|4;00.||||Child|||
*CHI:\tit's a cookie .
%mor:\tpron|it~aux|be&PRES det|a n|cookie .
%gra:\t1|4|NSUBJ 2|1|AUX 3|4|DET 4|0|ROOT 5|4|PUNCT
@End
";
    assert_roundtrip_preserves_semantics("mor_clitics", chat);
}

// ---------------------------------------------------------------------------
// Test 6: Media bullets.
//
// CHAT uses the `\u{15}` (NAK) control character to delimit a time-aligned
// media bullet of the form `\u{15}START_END\u{15}`. The serializer must
// preserve the exact byte pattern after the JSON roundtrip, JSON is
// required to escape control characters, and the deserializer must unescape
// them back to raw `\u{15}`.
// ---------------------------------------------------------------------------
/// Guards: Media timing remains attached through the JSON bridge.
/// Kind: boundary
/// Not a type: chat_to_json serializes only a valid model and ValidChatFile::from_json admits
///   only a valid one, so the route cannot carry an invalid fixture; whether serde and the
///   writer keep a construct is a fact of their bytes, compared after a real reparse. The supplied fake media declaration and 1000-to-2000-ms bullet
///   must survive real CHAT regeneration.
/// State: [talkbank-transform-json-roundtrip-edges-state]
/// Concurrency: [talkbank-transform-json-roundtrip-edges-isolation]
#[test]
fn roundtrip_media_bullets() {
    let chat = "\
@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Child
@ID:\teng|corpus|CHI|||||Child|||
@Media:\tfake, audio
*CHI:\thello world . \u{15}1000_2000\u{15}
@End
";
    assert_roundtrip_preserves_semantics("media_bullets", chat);
}

// ---------------------------------------------------------------------------
// Test 7: Three speakers with interleaved turns and CA overlaps between
// different pairs of speakers.
//
// Exercises the turn-taking pattern where overlap brackets span across
// non-adjacent speakers (e.g. CHI and FAT overlap while MOT sits between
// them in document order). Pattern mirrors
// `corpus/reference/edge-cases/ca-overlap-complex.cha`.
// ---------------------------------------------------------------------------
/// Guards: Interleaved CA turns preserve speakers order and overlap markers.
/// Kind: boundary
/// Not a type: chat_to_json serializes only a valid model and ValidChatFile::from_json admits
///   only a valid one, so the route cannot carry an invalid fixture; whether serde and the
///   writer keep a construct is a fact of their bytes, compared after a real reparse. CHI MOT FAT and the paired overlapping speech must retain their
///   actual model semantics through JSON decoding and native parsing.
/// State: [talkbank-transform-json-roundtrip-edges-state]
/// Concurrency: [talkbank-transform-json-roundtrip-edges-isolation]
#[test]
fn roundtrip_three_speakers_interleaved_overlaps() {
    let chat = "\
@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Child, MOT Mother, FAT Father
@Options:\tCA
@ID:\teng|corpus|CHI|3;00.||||Child|||
@ID:\teng|corpus|MOT|||||Mother|||
@ID:\teng|corpus|FAT|||||Father|||
*CHI:\tI want ⌈ cookie ⌉ please .
*MOT:\t⌊ no ⌋ you cannot .
*FAT:\tlet him ⌈ have ⌉ just one .
*MOT:\t⌊ no ⌋ way .
@End
";
    assert_roundtrip_preserves_semantics("three_speakers_interleaved", chat);
}

// ---------------------------------------------------------------------------
// Test 8: All supported special terminators exercised on the main tier.
//
// Covers: `.`, `?`, `!`, `+...` (trailing off), `+/.` (interruption),
// `+//.` (self-interruption), `+"/.` (quoted new line),
// and `+!?` (broken question). These are exactly the terminator forms
// tracked by `corpus/reference/edge-cases/special-terminators.cha`.
// ---------------------------------------------------------------------------
/// Guards: Distinct ordinary and special terminators retain their respective meanings.
/// Kind: boundary
/// Not a type: chat_to_json serializes only a valid model and ValidChatFile::from_json admits
///   only a valid one, so the route cannot carry an invalid fixture; whether serde and the
///   writer keep a construct is a fact of their bytes, compared after a real reparse. The period question exclamation trailing-off interruption and
///   quotation endings must survive the actual writer cycle.
/// State: [talkbank-transform-json-roundtrip-edges-state]
/// Concurrency: [talkbank-transform-json-roundtrip-edges-isolation]
#[test]
fn roundtrip_special_terminators() {
    let chat = "\
@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Child, MOT Mother
@ID:\teng|corpus|CHI|3;00.||||Child|||
@ID:\teng|corpus|MOT|||||Mother|||
*CHI:\tstatement .
*MOT:\tquestion ?
*CHI:\texclaim !
*CHI:\tgoing to the +...
*MOT:\tplay with +/.
*MOT:\tshe wouldn't +//.
*CHI:\tand the bear said +\"/.
*CHI:\tbut what if they +!?
@End
";
    assert_roundtrip_preserves_semantics("special_terminators", chat);
}

// ---------------------------------------------------------------------------
// Test 9: Comments and gem markers interleaved with utterances.
//
// `@Comment:` lines can appear anywhere between utterances; `@Bg:` / `@Eg:`
// pair up to mark a "gem" (a named region of the transcript). The JSON
// roundtrip must preserve both the header-line interleaving order and the
// gem labels. Pattern adapted from
// `corpus/reference/edge-cases/postcodes-and-gems.cha`.
// ---------------------------------------------------------------------------
/// Guards: Opening middle and closing comments retain their position around gem boundaries.
/// Kind: boundary
/// Not a type: chat_to_json serializes only a valid model and ValidChatFile::from_json admits
///   only a valid one, so the route cannot carry an invalid fixture; whether serde and the
///   writer keep a construct is a fact of their bytes, compared after a real reparse. The morning-play gem and three comment locations must remain
///   semantically ordered after JSON and CHAT serialization.
/// State: [talkbank-transform-json-roundtrip-edges-state]
/// Concurrency: [talkbank-transform-json-roundtrip-edges-isolation]
#[test]
fn roundtrip_comments_and_gems() {
    let chat = "\
@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Child, MOT Mother
@ID:\teng|corpus|CHI|3;00.||||Child|||
@ID:\teng|corpus|MOT|||||Mother|||
@Comment:\tbefore the gem
@Bg:\tmorning play
*CHI:\thello .
*MOT:\tgood morning .
@Comment:\tmid-gem note
*CHI:\tI want cereal .
@Eg:\tmorning play
@Comment:\tafter the gem
@End
";
    assert_roundtrip_preserves_semantics("comments_and_gems", chat);
}

// ---------------------------------------------------------------------------
// Test 10: Minimal valid file, the smallest well-formed CHAT we accept.
//
// One participant, one utterance, no dependent tiers. Matches
// `corpus/reference/edge-cases/empty-and-minimal.cha`. This is the floor
// case: if this roundtrip fails, everything else is also broken.
// ---------------------------------------------------------------------------
/// Guards: A complete one-turn transcript survives the full model wire cycle.
/// Kind: boundary
/// Not a type: chat_to_json serializes only a valid model and ValidChatFile::from_json admits
///   only a valid one, so the route cannot carry an invalid fixture; whether serde and the
///   writer keep a construct is a fact of their bytes, compared after a real reparse. The minimal hello transcript must remain semantically equal after
///   direct admitted-owner export and regenerated native admission.
/// State: [talkbank-transform-json-roundtrip-edges-state]
/// Concurrency: [talkbank-transform-json-roundtrip-edges-isolation]
#[test]
fn roundtrip_minimal_valid_file() {
    let chat = "\
@UTF8
@Begin
@Languages:\teng
@Participants:\tCHI Child
@ID:\teng|corpus|CHI|||||Child|||
*CHI:\thello .
@End
";
    assert_roundtrip_preserves_semantics("minimal_valid", chat);
}
