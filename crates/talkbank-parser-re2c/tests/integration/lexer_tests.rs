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

//! Lexer tests, verify token sequences for CHAT inputs.
//!
//! The lexer is a standalone public API. Consumers may lex without parsing.
//! These tests verify the re2c lexer produces the correct token sequence
//! for each grammar.js construct.

use talkbank_parser_re2c::lexer::Lexer;
use talkbank_parser_re2c::token::{Token, WordLanguagePayload};

use talkbank_parser_re2c::lexer::{
    COND_COM_CONTENT, COND_GRA_CONTENT, COND_ID_CONTENT, COND_INITIAL, COND_LANGUAGES_CONTENT,
    COND_MAIN_CONTENT, COND_MOR_CONTENT, COND_PARTICIPANTS_CONTENT, COND_PHO_CONTENT,
    COND_SIN_CONTENT, COND_TIER_CONTENT, COND_TYPES_CONTENT,
};

/// Lex input starting from INITIAL condition.
fn lex(input: &str) -> Vec<Token<'_>> {
    lex_with(input, COND_INITIAL)
}

/// Lex input starting from a specific condition (for isolated tier parsing).
fn lex_with(input: &str, condition: talkbank_parser_re2c::lexer::StartCondition) -> Vec<Token<'_>> {
    Lexer::new(input, condition).map(|(t, _)| t).collect()
}

/// A rich-word projection minted only by matching the lexer's Word variant.
struct ObservedWord<'token, 'source> {
    token: &'token Token<'source>,
    raw: &'source str,
    body: &'source str,
    language: Option<WordLanguagePayload<'source>>,
    pos: Option<&'source str>,
}

impl<'token, 'source> ObservedWord<'token, 'source> {
    const fn of(token: &'token Token<'source>) -> Option<Self> {
        let Token::Word {
            raw_text,
            body,
            lang_suffix,
            pos_tag,
            ..
        } = token
        else {
            return None;
        };
        Some(Self {
            token,
            raw: raw_text,
            body,
            language: *lang_suffix,
            pos: *pos_tag,
        })
    }
}

// ── Main tier structure ─────────────────────────────────────────

// Test state lexer-local-input: each test lexes or parses a string literal or compiled-in
// (include_str!) source with its own lexer and parser values; nothing reads the filesystem,
// the environment or a process, and no value outlives its test.

/// Guards: A complete main line selects star, speaker, separator, rich word, period and newline.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The exact CHI/hello spelling must occupy
///   the expected token order.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_simple_main_tier() {
    // grammar.js: main_tier = seq(star, speaker, colon, tab, tier_body)
    let tokens = lex("*CHI:\thello .\n");
    assert!(matches!(tokens[0], Token::Star(_)));
    assert!(matches!(tokens[1], Token::Speaker("CHI")));
    assert!(matches!(tokens[2], Token::TierSep(_))); // :\t
    assert!(
        matches!(
            tokens[3],
            Token::Word {
                body: "hello",
                prefix: None,
                form_marker: None,
                lang_suffix: None,
                ..
            }
        ),
        "got {:?}",
        tokens[3]
    );
    assert!(matches!(tokens[4], Token::Whitespace(_)));
    assert!(matches!(tokens[5], Token::Period(".")));
    assert!(matches!(tokens[6], Token::Newline(_)));
}

/// Guards: A multiword question retains its lexical words and question marker.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The MOT source independently requires do,
///   you and milk with the final question token.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_multi_word() {
    let tokens = lex("*MOT:\tdo you want some milk ?\n");
    assert!(matches!(tokens[0], Token::Star(_)));
    assert!(matches!(tokens[1], Token::Speaker("MOT")));
    assert!(matches!(tokens[2], Token::TierSep(_)));
    // do, ws, you, ws, want, ws, some, ws, milk, ws, ?
    assert!(
        tokens
            .iter()
            .any(|t| matches!(t, Token::Word { body: "do", .. }))
    );
    assert!(
        tokens
            .iter()
            .any(|t| matches!(t, Token::Word { body: "you", .. }))
    );
    assert!(
        tokens
            .iter()
            .any(|t| matches!(t, Token::Word { body: "milk", .. }))
    );
    assert!(tokens.iter().any(|t| matches!(t, Token::Question("?"))));
}

// ── Terminators (all from grammar.js) ───────────────────────────

// Test-side: the (input, predicate) shape is more readable inline than
// behind a one-off type alias.
#[allow(clippy::type_complexity)]
/// Guards: Terminator spelling and newline modes preserve located native/shared outcomes.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. Fifteen spellings, three newline
///   encodings and origins zero/200 specify the actual grammar choice including absent CA tails.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_all_terminators() {
    // Each terminator as the last token before newline
    let cases: Vec<(&str, fn(&Token) -> bool)> = vec![
        ("*X:\tw .\n", |t| matches!(t, Token::Period(_))),
        ("*X:\tw ?\n", |t| matches!(t, Token::Question(_))),
        ("*X:\tw !\n", |t| matches!(t, Token::Exclamation(_))),
        ("*X:\tw +...\n", |t| matches!(t, Token::TrailingOff(_))),
        ("*X:\tw +/.\n", |t| matches!(t, Token::Interruption(_))),
        ("*X:\tw +//.\n", |t| matches!(t, Token::SelfInterruption(_))),
        ("*X:\tw +/?\n", |t| {
            matches!(t, Token::InterruptedQuestion(_))
        }),
        ("*X:\tw +!?\n", |t| matches!(t, Token::BrokenQuestion(_))),
        ("*X:\tw +\"/.\n", |t| matches!(t, Token::QuotedNewLine(_))),
        ("*X:\tw +\".\n", |t| {
            matches!(t, Token::QuotedPeriodSimple(_))
        }),
        ("*X:\tw +//?\n", |t| {
            matches!(t, Token::SelfInterruptedQuestion(_))
        }),
        ("*X:\tw +..?\n", |t| {
            matches!(t, Token::TrailingOffQuestion(_))
        }),
        ("*X:\tw +.\n", |t| matches!(t, Token::BreakForCoding(_))),
        ("*X:\tw \u{2248}\n", |t| matches!(t, Token::CaNoBreak(_))),
        ("*X:\tw \u{224B}\n", |t| {
            matches!(t, Token::CaTechnicalBreak(_))
        }),
    ];

    for (input, check) in &cases {
        for newline in ["\n", "\r\n", "\r"] {
            let input = input.replace('\n', newline);
            let tokens = lex(&input);
            let terminator = tokens
                .iter()
                .rev()
                .find(|t| !matches!(t, Token::Newline(_) | Token::Whitespace(_)));
            assert!(
                terminator.is_some_and(check),
                "input {input:?}: expected terminator, got {terminator:?}"
            );
            // The public fragment API locates the terminator token, including
            // its origin shift. CA tails stay absent.
            use talkbank_model::{ChatParser, ErrorCollector, ParseOutcome, Span, Terminator};
            let token = terminator.unwrap();
            let begin = input.rfind(token.text()).unwrap();
            for origin in [0, 200] {
                let errors = ErrorCollector::new();
                let ParseOutcome::Parsed(shared) = talkbank_parser_re2c::Re2cParser::new()
                    .parse_main_tier(&input, origin, &errors)
                else {
                    panic!("reference terminator must parse: {input:?}");
                };
                assert_eq!(
                    shared.content.ending.terminator().cloned(),
                    Terminator::try_from_chat_str(
                        Span::new(origin + begin, origin + begin + token.text().len()),
                        token.text()
                    )
                );
            }
        }
    }
}

// ── Linkers ─────────────────────────────────────────────────────

// Test-side: the (input, predicate) shape is more readable inline than
// behind a one-off type alias.
#[allow(clippy::type_complexity)]
/// Guards: Linkers occupy the first content position after the tier separator.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The five written linker controls must
///   select their corresponding token variants.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_linkers() {
    let cases: Vec<(&str, fn(&Token) -> bool)> = vec![
        ("*X:\t+< w .\n", |t| {
            matches!(t, Token::LinkerLazyOverlap(_))
        }),
        ("*X:\t++ w .\n", |t| {
            matches!(t, Token::LinkerQuickUptake(_))
        }),
        ("*X:\t+^ w .\n", |t| {
            matches!(t, Token::LinkerQuickUptakeOverlap(_))
        }),
        ("*X:\t+\" w .\n", |t| {
            matches!(t, Token::LinkerQuotationFollows(_))
        }),
        ("*X:\t+, w .\n", |t| {
            matches!(t, Token::LinkerSelfCompletion(_))
        }),
    ];

    for (input, check) in &cases {
        let tokens = lex(input);
        // Linker should be right after TierSep
        let after_sep = tokens
            .iter()
            .skip_while(|t| !matches!(t, Token::TierSep(_)))
            .nth(1);
        assert!(
            after_sep.is_some_and(check),
            "input {input:?}: expected linker after TierSep, got {after_sep:?}"
        );
    }
}

// ── Atomic annotations (from grammar.js) ────────────────────────

// Test-side: the (input, predicate) shape is more readable inline than
// behind a one-off type alias.
#[allow(clippy::type_complexity)]
/// Guards: Atomic bracket markers select their individual token variants.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The eight slash, emphasis, uncertainty
///   and exclusion spellings adjudicate lexer rule precedence.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_atomic_annotations() {
    let cases: Vec<(&str, fn(&Token) -> bool)> = vec![
        ("*X:\tw [/] w .\n", |t| {
            matches!(t, Token::RetracePartial(_))
        }),
        ("*X:\tw [//] w .\n", |t| {
            matches!(t, Token::RetraceComplete(_))
        }),
        ("*X:\tw [///] w .\n", |t| {
            matches!(t, Token::RetraceMultiple(_))
        }),
        ("*X:\tw [/-] w .\n", |t| {
            matches!(t, Token::RetraceReformulation(_))
        }),
        ("*X:\tw [!] .\n", |t| matches!(t, Token::ScopedStressing(_))),
        ("*X:\tw [!!] .\n", |t| {
            matches!(t, Token::ScopedContrastiveStressing(_))
        }),
        ("*X:\tw [?] .\n", |t| matches!(t, Token::ScopedUncertain(_))),
        ("*X:\tw [e] .\n", |t| matches!(t, Token::ExcludeMarker(_))),
    ];

    for (input, check) in &cases {
        let tokens = lex(input);
        let has = tokens.iter().any(check);
        assert!(has, "input {input:?}: expected annotation, got {tokens:?}");
    }
}

// ── Content annotations ─────────────────────────────────────────

/// Guards: Explanation bytes select an explanation annotation.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The [= the cookie] spelling must remain
///   one recognized annotation.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_explanation_annotation() {
    let tokens = lex("*X:\tw [= the cookie] .\n");
    let has = tokens
        .iter()
        .any(|t| matches!(t, Token::ExplanationAnnotation(_)));
    assert!(has, "got {tokens:?}");
}

/// Guards: Paralinguistic bytes select a para annotation.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The [=! laughing] spelling distinguishes
///   para from explanation grammar.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_para_annotation() {
    let tokens = lex("*X:\tw [=! laughing] .\n");
    let has = tokens.iter().any(|t| matches!(t, Token::ParaAnnotation(_)));
    assert!(has, "got {tokens:?}");
}

/// Guards: A bare error marker is preserved as an annotation.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The [*] token must survive inside the
///   main tier.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_error_marker() {
    let tokens = lex("*X:\tw [*] .\n");
    let has = tokens
        .iter()
        .any(|t| matches!(t, Token::ErrorMarkerAnnotation(_)));
    assert!(has, "got {tokens:?}");
}

/// Guards: An error marker retains its coded content.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The [* s:v] spelling must select the
///   error annotation rule.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_error_marker_with_code() {
    let tokens = lex("*X:\tw [* s:v] .\n");
    let has = tokens
        .iter()
        .any(|t| matches!(t, Token::ErrorMarkerAnnotation(_)));
    assert!(has, "got {tokens:?}");
}

/// Guards: Lexed token content and complete source spelling remain distinct across
///   plain punctuation, a language precode, a postcode, and structured MOR fields.
/// Kind: boundary
/// Not a type: The projection classes make each token's available views consistent.
///   The lexer must still classify these written forms and preserve the actual payload
///   and spelling it selected. Structured MOR rows expose their leading POS field.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn source_text_projections_follow_lexed_forms() {
    let tokens = lex("*X:\t[- eng] w . [+ bch]\n");
    let projections = tokens
        .iter()
        .filter(|token| {
            matches!(
                token,
                Token::Langcode(_) | Token::Period(_) | Token::Postcode(_)
            )
        })
        .map(|token| (token.text(), token.lexeme()))
        .collect::<Vec<_>>();
    assert_eq!(
        projections,
        [
            ("eng", Some("[- eng]")),
            (".", Some(".")),
            ("bch", Some("[+ bch]"))
        ]
    );

    let tokens = lex("%mor:\tpro|I v|want .\n");
    let projections = tokens
        .iter()
        .filter(|token| matches!(token, Token::MorWord { .. }))
        .map(|token| (token.text(), token.lexeme()))
        .collect::<Vec<_>>();
    assert_eq!(projections, [("pro", None), ("v", None)]);
}

// ── Word structure ──────────────────────────────────────────────

/// Guards: A lexical compound occupies one rich-word body.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The ice+cream bytes must remain intact as
///   both raw and body text.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_compound_word() {
    // ice+cream is now a single Word token; the compound `+` is inside the body
    let tokens = lex("*X:\tice+cream .\n");
    assert!(
        tokens.iter().any(|t| matches!(
            t,
            Token::Word {
                raw_text: "ice+cream",
                body: "ice+cream",
                ..
            }
        )),
        "expected Word with body 'ice+cream', got {tokens:?}"
    );
}

/// Guards: Repeated colons inside a word remain in its body.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The `no::` spelling independently specifies
///   word-rule ownership.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_lengthening() {
    // no:: is now a single Word token; lengthening `::` is inside the body
    let tokens = lex("*X:\tno:: .\n");
    assert!(
        tokens
            .iter()
            .any(|t| matches!(t, Token::Word { body: "no::", .. })),
        "expected Word with body 'no::', got {tokens:?}"
    );
}

/// Guards: An initial parenthesized shortening remains in a word body.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The (be)cause spelling must stay intact
///   across the parenthesis boundary.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_shortening() {
    // (be)cause is now a single Word token; shortening is inside the body
    let tokens = lex("*X:\t(be)cause .\n");
    assert!(
        tokens.iter().any(|t| matches!(
            t,
            Token::Word {
                body: "(be)cause",
                ..
            }
        )),
        "got {tokens:?}"
    );
}

/// Guards: A form marker is separated from the lexical body.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The mama@f bytes specify body mama and
///   marker f.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_form_marker() {
    let tokens = lex("*X:\tmama@f .\n");
    assert!(
        tokens.iter().any(|t| matches!(
            t,
            Token::Word {
                body: "mama",
                form_marker: Some("f"),
                ..
            }
        )),
        "got {tokens:?}"
    );
}

/// Guards: An explicit language suffix becomes Codes.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The hao3@s:zho spelling fixes body hao3
///   and code zho.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_lang_suffix() {
    let tokens = lex("*X:\thao3@s:zho .\n");
    assert!(
        tokens.iter().any(|t| matches!(
            t,
            Token::Word {
                body: "hao3",
                lang_suffix: Some(WordLanguagePayload::Codes("zho")),
                ..
            }
        )),
        "got {tokens:?}"
    );
}

/// Guards: A bare language suffix becomes Shortcut.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The dog@s spelling must remain distinct
///   from an absent suffix.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_lang_suffix_bare() {
    // Bare @s has an explicit state distinct from absent or empty code text.
    let tokens = lex("*X:\tdog@s .\n");
    assert!(
        tokens.iter().any(|t| matches!(
            t,
            Token::Word {
                body: "dog",
                lang_suffix: Some(WordLanguagePayload::Shortcut),
                ..
            }
        )),
        "got {tokens:?}"
    );
}

/// Guards: All prefix/language/POS combinations retain rich-word boundaries and JSON.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. Forty source combinations distinguish
///   absent, shortcut and compound-code wire states while preserving raw and dog body text.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn rich_word_language_states_preserve_all_prefix_and_suffix_boundaries() {
    let cases = [
        ("", None, serde_json::Value::Null),
        (
            "@s",
            Some(WordLanguagePayload::Shortcut),
            serde_json::json!({"kind": "shortcut"}),
        ),
        (
            "@s:eng+fra",
            Some(WordLanguagePayload::Codes("eng+fra")),
            serde_json::json!({"kind": "codes", "codes": "eng+fra"}),
        ),
        (
            "@s:eng&fra",
            Some(WordLanguagePayload::Codes("eng&fra")),
            serde_json::json!({"kind": "codes", "codes": "eng&fra"}),
        ),
    ];
    for prefix in ["", "0", "&-", "&~", "&+"] {
        for (suffix, expected, wire) in &cases {
            for pos in ["", "$n"] {
                let word = format!("{prefix}dog{suffix}{pos}");
                let input = format!("*X:\t{word} .\n");
                let tokens = lex(&input);
                let mut words = tokens.iter().filter_map(ObservedWord::of);
                let observed = words.next().expect("one authored rich word");
                assert!(words.next().is_none(), "one word for {input}");
                assert_eq!(observed.raw, word, "{input}");
                assert_eq!(observed.body, "dog", "{input}");
                assert_eq!(&observed.language, expected, "{input}");
                assert_eq!(observed.pos, if pos.is_empty() { None } else { Some("n") });
                let serialized = serde_json::to_value(observed.token).unwrap();
                assert_eq!(&serialized["Word"]["lang_suffix"], wire, "{input}");
            }
        }
    }
}

/// Guards: A filler category is separated from its body.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The &-um spelling specifies Filler and
///   body um.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_filler_prefix() {
    let tokens = lex("*X:\t&-um .\n");
    assert!(
        tokens.iter().any(|t| matches!(
            t,
            Token::Word {
                prefix: Some(talkbank_parser_re2c::token::WordPrefix::AmpersandDash),
                body: "um",
                ..
            }
        )),
        "got {tokens:?}"
    );
}

/// Guards: An event token extracts its descriptor.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The &=laughs spelling must extract
///   laughs.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_event() {
    let tokens = lex("*X:\t&=laughs .\n");
    assert!(
        tokens
            .iter()
            .any(|t| matches!(t, Token::Event(x) if x.text() == "laughs")),
        "expected Event(\"laughs\"), got {tokens:?}"
    );
}

/// Guards: An event compound retains its descriptor colon.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The &=clears:throat spelling must
///   preserve clears:throat.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_event_compound() {
    let tokens = lex("*X:\t&=clears:throat .\n");
    assert!(
        tokens
            .iter()
            .any(|t| matches!(t, Token::Event(x) if x.text() == "clears:throat")),
        "expected Event(\"clears:throat\"), got {tokens:?}"
    );
}

/// Guards: Event extraction excludes the enclosing angle bracket.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The grouped &=laughs source fixes a
///   descriptor without trailing greater-than.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_event_in_group() {
    // The `>` must NOT be part of the event text
    let tokens = lex("*X:\t<&=laughs> [<] .\n");
    assert!(
        tokens
            .iter()
            .any(|t| matches!(t, Token::Event(x) if x.text() == "laughs")),
        "expected Event(\"laughs\") without trailing >, got {tokens:?}"
    );
}

/// Guards: A leading zero selects omission word prefix.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The 0she bytes fix Omission and body she.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_zero() {
    let tokens = lex("*X:\t0she .\n");
    assert!(
        matches!(
            tokens[3],
            Token::Word {
                prefix: Some(talkbank_parser_re2c::token::WordPrefix::Zero),
                body: "she",
                ..
            }
        ),
        "got {:?}",
        tokens[3]
    );
}

/// Guards: Overlap boundaries remain separate ordered markers.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The authored top-begin/top-end Unicode
///   pair must produce exactly two markers.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_overlap_point() {
    let tokens = lex("*X:\t\u{2308} hello \u{2309} .\n");
    let overlaps: Vec<_> = tokens
        .iter()
        .filter(|t| {
            matches!(
                t,
                Token::OverlapTopBegin(_)
                    | Token::OverlapTopEnd(_)
                    | Token::OverlapBottomBegin(_)
                    | Token::OverlapBottomEnd(_)
            )
        })
        .collect();
    assert_eq!(overlaps.len(), 2, "got {tokens:?}");
    assert!(matches!(overlaps[0], Token::OverlapTopBegin(_)));
    assert!(matches!(overlaps[1], Token::OverlapTopEnd(_)));
}

/// Guards: Primary stress remains inside the lexical word.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The stress-prefixed hello spelling
///   specifies the full word body.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_stress_marker() {
    // stress marker is now inside the Word body
    let tokens = lex("*X:\t\u{02C8}hello .\n");
    assert!(
        tokens.iter().any(|t| matches!(
            t,
            Token::Word {
                body: "\u{02C8}hello",
                ..
            }
        )),
        "got {tokens:?}"
    );
}

// ── Pauses ──────────────────────────────────────────────────────

/// Guards: Short, medium, long and timed pauses retain their distinct tokens.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The four parenthesized source spellings
///   independently choose the pause variants.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_pauses() {
    assert!(
        lex("*X:\t(.) .\n")
            .iter()
            .any(|t| matches!(t, Token::PauseShort(_)))
    );
    assert!(
        lex("*X:\t(..) .\n")
            .iter()
            .any(|t| matches!(t, Token::PauseMedium(_)))
    );
    assert!(
        lex("*X:\t(...) .\n")
            .iter()
            .any(|t| matches!(t, Token::PauseLong(_)))
    );
    assert!(
        lex("*X:\t(1:02.5) .\n")
            .iter()
            .any(|t| matches!(t, Token::PauseTimed(_)))
    );
}

// ── Header lexing ───────────────────────────────────────────────

/// Guards: A Languages header dispatches to structured language content.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The exact @Languages tab eng line must
///   emit `HeaderPrefix` then `LanguageCode` eng.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_header_with_content() {
    // @Languages now enters LANGUAGES_CONTENT with structured tokens
    let tokens = lex("@Languages:\teng\n");
    assert!(
        matches!(tokens[0], Token::HeaderPrefix(ref s) if s.text().contains("Languages")),
        "got {:?}",
        tokens[0]
    );
    // Content is now a LanguageCode, not raw HeaderContent
    assert!(
        matches!(tokens[1], Token::LanguageCode("eng")),
        "got {:?}",
        tokens[1]
    );
}

// ── Dependent tier prefix ───────────────────────────────────────

/// Guards: A MOR prefix carries its separator and selects MOR content.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The complete %mor line must emit `MorWord`
///   immediately after `TierPrefix`.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_dependent_tier_prefix() {
    // %mor:\t is now a single rich TierPrefix token (includes :\t)
    // and the lexer enters MOR_CONTENT directly
    let tokens = lex("%mor:\tpro|I .\n");
    assert!(matches!(tokens[0], Token::TierPrefix(ref s) if s.text().contains("mor")));
    // Next token is MorWord (no separate TierSep; it's baked into TierPrefix)
    assert!(
        matches!(tokens[1], Token::MorWord { .. }),
        "expected MorWord after TierPrefix, got {:?}",
        tokens[1]
    );
}

// ═══════════════════════════════════════════════════════════════
// %mor tier lexing (start in MOR_CONTENT condition)
// grammar.js: mor_word = seq(mor_pos, '|', mor_lemma, repeat(seq('-', mor_feature_value)))
// ═══════════════════════════════════════════════════════════════

/// Guards: A simple MOR item preserves POS, lemma and period.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The pro-pipe-I bytes must split pro/I and
///   retain the terminator from one observation.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_mor_simple_word() {
    // "pro|I" → single MorWord token
    let tokens = lex_with("pro|I .\n", COND_MOR_CONTENT);
    assert!(
        matches!(
            tokens[0],
            Token::MorWord {
                pos: "pro",
                lemma_features: "I"
            }
        ),
        "expected MorWord(\"pro|I\"), got {:?}",
        tokens[0]
    );
    assert!(tokens.iter().any(|t| matches!(t, Token::Period(_))));
}

/// Guards: MOR feature spelling remains attached to its lemma field.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The want-Fin-Ind-Pres source must retain
///   its complete feature sequence.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_mor_word_with_features() {
    // "verb|want-Fin-Ind-Pres" → single MorWord token
    let tokens = lex_with("verb|want-Fin-Ind-Pres .\n", COND_MOR_CONTENT);
    assert!(
        matches!(
            tokens[0],
            Token::MorWord {
                pos: "verb",
                lemma_features: "want-Fin-Ind-Pres"
            }
        ),
        "got {:?}",
        tokens[0]
    );
}

/// Guards: Multiple MOR items retain order and exact lexical fields.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The three pronoun/verb/noun items
///   independently specify pro/I, v/want and n/cookie-PL.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_mor_multiple_items() {
    // "pro|I v|want n|cookie-PL ." → MorWord, ws, MorWord, ws, MorWord, ws, Period
    let tokens = lex_with("pro|I v|want n|cookie-PL .\n", COND_MOR_CONTENT);
    let mor_words: Vec<_> = tokens
        .iter()
        .filter(|t| matches!(t, Token::MorWord { .. }))
        .collect();
    assert_eq!(mor_words.len(), 3, "expected 3 mor words, got {tokens:?}");
    assert!(matches!(
        mor_words[0],
        Token::MorWord {
            pos: "pro",
            lemma_features: "I"
        }
    ));
    assert!(matches!(
        mor_words[1],
        Token::MorWord {
            pos: "v",
            lemma_features: "want"
        }
    ));
    assert!(matches!(
        mor_words[2],
        Token::MorWord {
            pos: "n",
            lemma_features: "cookie-PL"
        }
    ));
}

/// Guards: A tilde separates host and clitic MOR words.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The pron-it and aux-be source must retain
///   both words around `MorTilde`.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_mor_with_clitic() {
    // "pron|it~aux|be-Fin-Ind-Pres-S3" → MorWord, Tilde, MorWord
    let tokens = lex_with("pron|it~aux|be-Fin-Ind-Pres-S3 .\n", COND_MOR_CONTENT);
    assert!(
        matches!(
            tokens[0],
            Token::MorWord {
                pos: "pron",
                lemma_features: "it"
            }
        ),
        "got {:?}",
        tokens[0]
    );
    assert!(
        matches!(tokens[1], Token::MorTilde("~")),
        "got {:?}",
        tokens[1]
    );
    assert!(
        matches!(tokens[2], Token::MorWord { pos: "aux", lemma_features } if lemma_features.starts_with("be")),
        "got {:?}",
        tokens[2]
    );
}

/// Guards: A POS subcategory colon remains within POS.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The pro:sub-pipe-I spelling specifies POS
///   pro:sub and lemma I.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_mor_pos_with_subcategory() {
    // "pro:sub|I" → single MorWord (colon in POS is allowed)
    let tokens = lex_with("pro:sub|I .\n", COND_MOR_CONTENT);
    assert!(
        matches!(
            tokens[0],
            Token::MorWord {
                pos: "pro:sub",
                lemma_features: "I"
            }
        ),
        "got {:?}",
        tokens[0]
    );
}

/// Guards: A reference-style MOR line retains five words and its newline.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The it/be clitic plus I/want/cookie
///   control specifies a total of five `MorWord` tokens.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_mor_real_corpus_line() {
    // From corpus/reference/tiers/mor-gra.cha
    let tokens = lex_with(
        "pron|it~aux|be-Fin-Ind-Pres-S3 pron|I-Prs-Nom-S1 verb|want-Fin-Ind-Pres noun|cookie-Plur .\n",
        COND_MOR_CONTENT,
    );
    let mor_words: Vec<_> = tokens
        .iter()
        .filter(|t| matches!(t, Token::MorWord { .. }))
        .collect();
    // 5 mor words: pron|it, aux|be-..., pron|I-..., verb|want-..., noun|cookie-...
    assert_eq!(mor_words.len(), 5, "got {mor_words:?}");
    assert!(matches!(tokens.last().unwrap(), Token::Newline(_)));
}

// ═══════════════════════════════════════════════════════════════
// %gra tier lexing (start in GRA_CONTENT condition)
// grammar.js: gra_relation = seq(gra_index, '|', gra_head, '|', gra_relation_name)
// ═══════════════════════════════════════════════════════════════

/// Guards: GRA extraction preserves index, head and label text.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The 1-pipe-2-pipe-SUBJ bytes
///   independently fix all three fields.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_gra_single_relation() {
    // "1|2|SUBJ" → single GraRelation token
    let tokens = lex_with("1|2|SUBJ\n", COND_GRA_CONTENT);
    assert!(
        matches!(
            tokens[0],
            Token::GraRelation {
                index: "1",
                head: "2",
                relation: "SUBJ"
            }
        ),
        "got {:?}",
        tokens[0]
    );
}

/// Guards: A multi-relation GRA line retains ROOT and PUNCT positions.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The six written relations specify
///   first/ROOT/final field triples and total cardinality.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_gra_multiple_relations() {
    // "1|4|NSUBJ 2|1|AUX 3|4|NSUBJ 4|0|ROOT 5|4|OBJ 6|4|PUNCT"
    let tokens = lex_with(
        "1|4|NSUBJ 2|1|AUX 3|4|NSUBJ 4|0|ROOT 5|4|OBJ 6|4|PUNCT\n",
        COND_GRA_CONTENT,
    );
    let relations: Vec<_> = tokens
        .iter()
        .filter(|t| matches!(t, Token::GraRelation { .. }))
        .collect();
    assert_eq!(relations.len(), 6, "got {tokens:?}");
    assert!(matches!(
        relations[0],
        Token::GraRelation {
            index: "1",
            head: "4",
            relation: "NSUBJ"
        }
    ));
    assert!(matches!(
        relations[3],
        Token::GraRelation {
            index: "4",
            head: "0",
            relation: "ROOT"
        }
    ));
    assert!(matches!(
        relations[5],
        Token::GraRelation {
            index: "6",
            head: "4",
            relation: "PUNCT"
        }
    ));
}

/// Guards: A dependency label can retain a subtype hyphen.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The AUX-PASS spelling must remain one
///   complete relation field.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_gra_relation_with_hyphen() {
    // Relation names can have hyphens: "AUX-PASS"
    let tokens = lex_with("1|2|AUX-PASS\n", COND_GRA_CONTENT);
    assert!(
        matches!(
            tokens[0],
            Token::GraRelation {
                index: "1",
                head: "2",
                relation: "AUX-PASS"
            }
        ),
        "got {:?}",
        tokens[0]
    );
}

// ═══════════════════════════════════════════════════════════════
// Generic tier content lexing (start in TIER_CONTENT condition)
// grammar.js: text_with_bullets = repeat1(choice(text_segment, inline_bullet, continuation))
// ═══════════════════════════════════════════════════════════════

/// Guards: Generic tier text remains a single segment.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The standing-on-couch source specifies
///   exact `TextSegment` content.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_tier_content_text() {
    let tokens = lex_with("CHI is standing on the couch\n", COND_TIER_CONTENT);
    assert!(matches!(
        tokens[0],
        Token::TextSegment("CHI is standing on the couch")
    ));
}

/// Guards: Generic tier text retains embedded media timing.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The hello/bullet/world bytes must expose
///   text plus a `MediaBullet` token.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_tier_content_with_bullet() {
    // Text with inline bullet
    let tokens = lex_with("hello \u{0015}100_200\u{0015} world\n", COND_TIER_CONTENT);
    assert!(tokens.iter().any(|t| matches!(t, Token::TextSegment(_))));
    assert!(
        tokens
            .iter()
            .any(|t| matches!(t, Token::MediaBullet { .. }))
    );
}

// ═══════════════════════════════════════════════════════════════
// %pho tier lexing (start in PHO_CONTENT)
// grammar.js: pho_word = /[IPA chars]+/, plus joins compounds
// ═══════════════════════════════════════════════════════════════

/// Guards: A simple phonological word selects `PhoWord`.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The hello bytes cross the PHO condition
///   boundary.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_pho_simple_word() {
    let tokens = lex_with("hello\n", COND_PHO_CONTENT);
    assert!(
        matches!(tokens[0], Token::PhoWord(_)),
        "got {:?}",
        tokens[0]
    );
}

/// Guards: Unicode IPA with stress selects `PhoWord`.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The stressed IPA word crosses the PHO
///   condition boundary without ASCII normalization.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_pho_ipa() {
    // From corpus: %pho: ˈɑmɪ
    let tokens = lex_with("\u{02C8}\u{0251}m\u{026A}\n", COND_PHO_CONTENT);
    assert!(
        matches!(tokens[0], Token::PhoWord(_)),
        "got {:?}",
        tokens[0]
    );
}

/// Guards: A phonological compound remains one complete word.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The IPA segments joined by one plus
///   specify exact text and word cardinality one.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_pho_compound() {
    // From corpus: %pho: wɑ+kɪŋ
    let tokens = lex_with("w\u{0251}+k\u{026A}\u{014B}\n", COND_PHO_CONTENT);
    // The compound is ONE source word: the plus stands between two segments.
    assert!(
        matches!(tokens[0], Token::PhoWord("w\u{0251}+k\u{026A}\u{014B}")),
        "got {tokens:?}"
    );
    assert_eq!(
        tokens
            .iter()
            .filter(|t| matches!(t, Token::PhoWord(_)))
            .count(),
        1,
        "got {tokens:?}"
    );
}

/// Guards: Separated phonological words retain cardinality.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The a b c bytes must produce exactly
///   three `PhoWord` tokens.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_pho_multiple_words() {
    let tokens = lex_with("a b c\n", COND_PHO_CONTENT);
    let pho_words: Vec<_> = tokens
        .iter()
        .filter(|t| matches!(t, Token::PhoWord(_)))
        .collect();
    assert_eq!(pho_words.len(), 3, "got {tokens:?}");
}

/// Guards: Phonological group punctuation retains both boundaries.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The authored Unicode group around a b
///   specifies begin and end tokens.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_pho_with_group() {
    // ‹word1 word2›
    let tokens = lex_with("\u{2039}a b\u{203A}\n", COND_PHO_CONTENT);
    assert!(tokens.iter().any(|t| matches!(t, Token::PhoGroupBegin(_))));
    assert!(tokens.iter().any(|t| matches!(t, Token::PhoGroupEnd(_))));
}

// ═══════════════════════════════════════════════════════════════
// %sin tier lexing (start in SIN_CONTENT)
// grammar.js: sin_word = choice(zero, /[a-zA-Z0-9:_-]+/)
// ═══════════════════════════════════════════════════════════════

/// Guards: A sign description retains its colon-separated spelling.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The g:toy:dpoint bytes must remain one
///   `SinWord`.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_sin_simple_word() {
    let tokens = lex_with("g:toy:dpoint\n", COND_SIN_CONTENT);
    assert!(
        matches!(tokens[0], Token::SinWord("g:toy:dpoint")),
        "got {:?}",
        tokens[0]
    );
}

/// Guards: Sign words separated by spaces retain cardinality.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The point/give/hold control specifies
///   three `SinWord` tokens.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_sin_multiple_words() {
    let tokens = lex_with("point give hold\n", COND_SIN_CONTENT);
    let words: Vec<_> = tokens
        .iter()
        .filter(|t| matches!(t, Token::SinWord(_)))
        .collect();
    assert_eq!(words.len(), 3, "got {tokens:?}");
}

/// Guards: Sign-group punctuation retains both boundaries.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The authored Unicode sign group around a
///   b specifies begin and end tokens.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_sin_with_group() {
    // 〔word1 word2〕
    let tokens = lex_with("\u{3014}a b\u{3015}\n", COND_SIN_CONTENT);
    assert!(tokens.iter().any(|t| matches!(t, Token::SinGroupBegin(_))));
    assert!(tokens.iter().any(|t| matches!(t, Token::SinGroupEnd(_))));
}

// ═══════════════════════════════════════════════════════════════
// %wor tier lexing (start in WOR_CONTENT)
// grammar.js: wor_tier_body, words + inline_bullets + separators
// ═══════════════════════════════════════════════════════════════

/// Guards: WOR content shares rich lexical word rules.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The isolated hello world source must
///   retain two word tokens in `MainContent` mode.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_wor_words() {
    let tokens = lex_with("hello world\n", COND_MAIN_CONTENT);
    let words: Vec<_> = tokens
        .iter()
        .filter(|t| matches!(t, Token::Word { .. }))
        .collect();
    assert_eq!(words.len(), 2, "got {tokens:?}");
}

/// Guards: WOR words survive on both sides of a timing bullet.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The hello/bullet/world source
///   independently requires both lexical bodies and a `MediaBullet`.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_wor_with_bullet() {
    let tokens = lex_with("hello \u{0015}100_200\u{0015} world\n", COND_MAIN_CONTENT);
    assert!(
        tokens
            .iter()
            .any(|t| matches!(t, Token::Word { body: "hello", .. })),
        "expected Word 'hello', got {tokens:?}"
    );
    assert!(
        tokens
            .iter()
            .any(|t| matches!(t, Token::MediaBullet { .. }))
    );
    assert!(
        tokens
            .iter()
            .any(|t| matches!(t, Token::Word { body: "world", .. })),
        "expected Word 'world', got {tokens:?}"
    );
}

// ═══════════════════════════════════════════════════════════════
// Full dependent tier lines (start in INITIAL, tier dispatch)
// ═══════════════════════════════════════════════════════════════

/// Guards: A full GRA line selects structured relations.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The %gra prefix must route its SUBJ/ROOT
///   relation bodies.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_full_gra_line() {
    // From INITIAL: %gra:\t dispatches directly to GRA_CONTENT
    let tokens = lex("%gra:\t1|2|SUBJ 2|0|ROOT\n");
    assert!(matches!(tokens[0], Token::TierPrefix(ref s) if s.text().contains("gra")));
    assert!(
        tokens
            .iter()
            .any(|t| matches!(t, Token::GraRelation { .. })),
        "expected GraRelation tokens after %gra prefix, got {tokens:?}"
    );
}

/// Guards: A full PHO line selects phonological words.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The %pho prefix must route a b c through
///   PHO rules.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_full_pho_line() {
    let tokens = lex("%pho:\ta b c\n");
    assert!(matches!(tokens[0], Token::TierPrefix(ref s) if s.text().contains("pho")));
    assert!(
        tokens.iter().any(|t| matches!(t, Token::PhoWord(_))),
        "expected PhoWord tokens after %pho prefix, got {tokens:?}"
    );
}

/// Guards: A full SIN line selects sign words.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The %sin prefix must route point/give
///   through SIN rules.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_full_sin_line() {
    let tokens = lex("%sin:\tpoint give\n");
    assert!(matches!(tokens[0], Token::TierPrefix(ref s) if s.text().contains("sin")));
    assert!(
        tokens.iter().any(|t| matches!(t, Token::SinWord(_))),
        "expected SinWord tokens after %sin prefix, got {tokens:?}"
    );
}

/// Guards: A full comment tier selects text segments.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The %com prefix must route its standing
///   text through comment content rules.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_full_com_line() {
    // %com is a generic text tier
    let tokens = lex("%com:\tCHI is standing\n");
    assert!(matches!(tokens[0], Token::TierPrefix(ref s) if s.text().contains("com")));
    assert!(
        tokens.iter().any(|t| matches!(t, Token::TextSegment(_))),
        "expected TextSegment after %com prefix, got {tokens:?}"
    );
}

/// Guards: A full WOR line selects rich words.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The %wor prefix must route hello/world
///   through main-word rules.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_full_wor_line() {
    // %wor dispatches to MAIN_CONTENT (same word rules)
    let tokens = lex("%wor:\thello world\n");
    assert!(matches!(tokens[0], Token::TierPrefix(ref s) if s.text().contains("wor")));
    assert!(
        tokens.iter().any(|t| matches!(t, Token::Word { .. })),
        "expected Word token after %wor prefix, got {tokens:?}"
    );
}

// ═══════════════════════════════════════════════════════════════
// No-content headers (distinct tokens)
// ═══════════════════════════════════════════════════════════════

/// Guards: The UTF8 header retains exact token text and newline.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The @UTF8 line independently specifies
///   the no-content token shape.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_header_utf8() {
    let tokens = lex("@UTF8\n");
    assert!(
        matches!(tokens[0], Token::HeaderUtf8("@UTF8")),
        "got {:?}",
        tokens[0]
    );
    assert!(matches!(tokens[1], Token::Newline(_)));
}

/// Guards: The Begin header retains exact token text.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The @Begin bytes select the dedicated
///   begin token.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_header_begin() {
    let tokens = lex("@Begin\n");
    assert!(
        matches!(tokens[0], Token::HeaderBegin("@Begin")),
        "got {:?}",
        tokens[0]
    );
}

/// Guards: The End header retains exact token text.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The @End bytes select the dedicated end
///   token.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_header_end() {
    let tokens = lex("@End\n");
    assert!(
        matches!(tokens[0], Token::HeaderEnd("@End")),
        "got {:?}",
        tokens[0]
    );
}

/// Guards: The New Episode header selects its dedicated token.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The embedded space in @New Episode must
///   remain part of header recognition.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_header_new_episode() {
    let tokens = lex("@New Episode\n");
    assert!(
        matches!(tokens[0], Token::HeaderNewEpisode(_)),
        "got {:?}",
        tokens[0]
    );
}

// ═══════════════════════════════════════════════════════════════
// @ID, ultra-rich token with tagged field boundaries
// ═══════════════════════════════════════════════════════════════

/// Guards: A full ID header dispatches to rich fields and newline.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The written ID fields must retain
///   language eng in `IdFields` after the header prefix.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_id_header_full() {
    let tokens = lex("@ID:\teng|corpus|CHI|3;00.|female|typical||Child|||\n");
    assert!(
        matches!(tokens[0], Token::HeaderPrefix(ref s) if s.text().contains("ID")),
        "got {:?}",
        tokens[0]
    );
    assert!(
        matches!(
            tokens[1],
            Token::IdFields {
                language: "eng",
                ..
            }
        ),
        "expected IdFields with language=eng, got {:?}",
        tokens[1]
    );
    assert!(matches!(tokens[2], Token::Newline(_)));
}

/// Guards: A minimal ID header retains the speaker among empty fields.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The MOT ID control specifies language eng
///   and speaker MOT despite empty attributes.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_id_header_minimal() {
    let tokens = lex("@ID:\teng|corpus|MOT|||||Mother|||\n");
    assert!(
        matches!(
            tokens[1],
            Token::IdFields {
                language: "eng",
                speaker: "MOT",
                ..
            }
        ),
        "got {:?}",
        tokens[1]
    );
}

/// Guards: Isolated ID content retains every positional field.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The ten authored fields independently fix
///   language, corpus, CHI, age, sex, group, SES, role, education and custom text.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_id_content_isolated() {
    let tokens = lex_with(
        "eng|corpus|CHI|3;00.|female|typical||Child|||\n",
        COND_ID_CONTENT,
    );
    let Token::IdFields {
        language,
        corpus,
        speaker,
        age,
        sex,
        group,
        ses,
        role,
        education,
        custom,
    } = &tokens[0]
    else {
        panic!("expected IdFields, got {:?}", tokens[0]);
    };
    assert_eq!(*language, "eng");
    assert_eq!(*corpus, "corpus");
    assert_eq!(*speaker, "CHI");
    assert_eq!(*age, "3;00.");
    assert_eq!(*sex, "female");
    assert_eq!(*group, "typical");
    assert_eq!(*ses, "");
    assert_eq!(*role, "Child");
    assert_eq!(*education, "");
    assert_eq!(*custom, "");
}

// ═══════════════════════════════════════════════════════════════
// @Types, rich token with 3 tagged fields
// ═══════════════════════════════════════════════════════════════

/// Guards: A Types header routes structured design content.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The longitudinal/naturalistic/TD spelling
///   specifies design extraction after its prefix.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_types_header() {
    let tokens = lex("@Types:\tlongitudinal, naturalistic, TD\n");
    assert!(matches!(tokens[0], Token::HeaderPrefix(ref s) if s.text().contains("Types")));
    assert!(
        matches!(
            tokens[1],
            Token::TypesFields {
                design: "longitudinal",
                ..
            }
        ),
        "got {:?}",
        tokens[1]
    );
}

/// Guards: Isolated Types content retains three fields.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The cross/toyplay/TD source fixes all
///   three extracted values.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_types_content_isolated() {
    let tokens = lex_with("cross, toyplay, TD\n", COND_TYPES_CONTENT);
    let Token::TypesFields {
        design,
        activity,
        group,
    } = &tokens[0]
    else {
        panic!("expected TypesFields, got {:?}", tokens[0]);
    };
    assert_eq!(*design, "cross");
    assert_eq!(*activity, "toyplay");
    assert_eq!(*group, "TD");
}

// ═══════════════════════════════════════════════════════════════
// Specific header prefixes (verify dispatch)
// ═══════════════════════════════════════════════════════════════

/// Guards: Opaque and structured headers select their actual content families.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The date/location/options/PID/quality and
///   language/participant/comment/media controls adjudicate dispatch from Initial.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_specific_header_prefixes() {
    // Headers that still use opaque HeaderContent
    let raw_text_cases = [
        "@Date:\t28-JUL-2001\n",
        "@Location:\tPittsburgh, PA\n",
        "@Options:\tCA\n",
        "@PID:\t11312/c-00016447-1\n",
        "@Recording Quality:\t4\n",
    ];
    for input in &raw_text_cases {
        let tokens = lex(input);
        assert!(
            matches!(tokens[0], Token::HeaderPrefix(_)),
            "input {input:?}: expected HeaderPrefix, got {:?}",
            tokens[0]
        );
        assert!(
            matches!(tokens[1], Token::HeaderContent(_)),
            "input {input:?}: expected HeaderContent, got {:?}",
            tokens[1]
        );
    }

    // Headers with structured content (not HeaderContent)
    // @Languages → LanguageCode tokens
    let tokens = lex("@Languages:\teng\n");
    assert!(matches!(tokens[0], Token::HeaderPrefix(_)));
    assert!(matches!(tokens[1], Token::LanguageCode(_)));

    // @Participants → ParticipantWord tokens
    let tokens = lex("@Participants:\tCHI Child\n");
    assert!(matches!(tokens[0], Token::HeaderPrefix(_)));
    assert!(matches!(tokens[1], Token::ParticipantWord(_)));

    // @Comment → TextSegment (bullet-aware, via TIER_CONTENT)
    let tokens = lex("@Comment:\tSome text\n");
    assert!(matches!(tokens[0], Token::HeaderPrefix(_)));
    assert!(matches!(tokens[1], Token::TextSegment(_)));

    // @Media → MediaWord tokens
    let tokens = lex("@Media:\tfile, audio\n");
    assert!(matches!(tokens[0], Token::HeaderPrefix(_)));
    assert!(matches!(tokens[1], Token::MediaWord(_)));
}

/// Guards: Optional gem-header content preserves present and absent forms.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The two @Bg controls distinguish
///   `HeaderContent` from an immediate newline.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_optional_content_headers() {
    // @Bg with content
    let tokens = lex("@Bg:\tsome gem label\n");
    assert!(matches!(tokens[0], Token::HeaderPrefix(ref s) if s.text().contains("Bg")));
    assert!(matches!(tokens[1], Token::HeaderContent(_)));

    // @Bg without content (just newline)
    let tokens = lex("@Bg\n");
    assert!(matches!(tokens[0], Token::HeaderPrefix(ref s) if s.text().contains("Bg")));
    assert!(matches!(tokens[1], Token::Newline(_)));
}

// ═══════════════════════════════════════════════════════════════
// @Languages, structured comma-separated language codes
// ═══════════════════════════════════════════════════════════════

/// Guards: A multi-language header retains every code.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The eng/fra/zho source specifies three
///   `LanguageCode` tokens.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_languages_multiple() {
    let tokens = lex("@Languages:\teng, fra, zho\n");
    let codes: Vec<_> = tokens
        .iter()
        .filter(|t| matches!(t, Token::LanguageCode(_)))
        .collect();
    assert_eq!(codes.len(), 3, "got {tokens:?}");
}

/// Guards: Isolated language content retains separators.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The eng comma fra source specifies two
///   codes and a comma.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_languages_isolated() {
    let tokens = lex_with("eng, fra\n", COND_LANGUAGES_CONTENT);
    let codes: Vec<_> = tokens
        .iter()
        .filter(|t| matches!(t, Token::LanguageCode(_)))
        .collect();
    assert_eq!(codes.len(), 2);
    assert!(tokens.iter().any(|t| matches!(t, Token::Comma(_))));
}

// ═══════════════════════════════════════════════════════════════
// @Participants, structured comma-separated entries
// ═══════════════════════════════════════════════════════════════

/// Guards: Participant-header dispatch retains words and separators.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The CHI Child and MOT Mother source
///   specifies four words and a comma.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_participants() {
    let tokens = lex("@Participants:\tCHI Child, MOT Mother\n");
    assert!(matches!(tokens[0], Token::HeaderPrefix(_)));
    let words: Vec<_> = tokens
        .iter()
        .filter(|t| matches!(t, Token::ParticipantWord(_)))
        .collect();
    // CHI, Child, MOT, Mother = 4 words
    assert_eq!(words.len(), 4, "got {tokens:?}");
    assert!(tokens.iter().any(|t| matches!(t, Token::Comma(_))));
}

/// Guards: Isolated participant content retains every word and comma.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The three written participant-role pairs
///   specify six words and two separators.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_participants_isolated() {
    let tokens = lex_with(
        "CHI Child, MOT Mother, FAT Father\n",
        COND_PARTICIPANTS_CONTENT,
    );
    let words: Vec<_> = tokens
        .iter()
        .filter(|t| matches!(t, Token::ParticipantWord(_)))
        .collect();
    assert_eq!(words.len(), 6); // CHI Child MOT Mother FAT Father
    let commas: Vec<_> = tokens
        .iter()
        .filter(|t| matches!(t, Token::Comma(_)))
        .collect();
    assert_eq!(commas.len(), 2);
}

// ═══════════════════════════════════════════════════════════════
// @Media, structured filename, type[, status]
// ═══════════════════════════════════════════════════════════════

/// Guards: A simple media header retains filename and type words.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The file comma audio source specifies two
///   media words after its prefix.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_media_simple() {
    let tokens = lex("@Media:\tfile, audio\n");
    assert!(matches!(tokens[0], Token::HeaderPrefix(_)));
    let media_words: Vec<_> = tokens
        .iter()
        .filter(|t| matches!(t, Token::MediaWord(_)))
        .collect();
    assert_eq!(media_words.len(), 2, "file + audio, got {tokens:?}");
}

/// Guards: A media status remains a third word.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The recording/video/missing source
///   specifies all three lexical entries.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_media_with_status() {
    let tokens = lex("@Media:\trecording, video, missing\n");
    let media_words: Vec<_> = tokens
        .iter()
        .filter(|t| matches!(t, Token::MediaWord(_)))
        .collect();
    assert_eq!(media_words.len(), 3, "recording + video + missing");
}

/// Guards: A quoted media URL selects the filename rule.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The quoted URL bytes must survive as
///   `MediaFilename`.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_media_quoted_filename() {
    let tokens = lex("@Media:\t\"http://example.com/file.mp4\", audio\n");
    assert!(
        tokens.iter().any(|t| matches!(t, Token::MediaFilename(_))),
        "expected quoted filename, got {tokens:?}"
    );
}

// ═══════════════════════════════════════════════════════════════
// @Comment, text_with_bullets_and_pics (NOT raw text!)
// ═══════════════════════════════════════════════════════════════

/// Guards: Comment-header content retains a timing bullet.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The surrounding text and
///   control-delimited `100_200` bytes must remain separately tokenized.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_comment_with_bullet() {
    let tokens = lex("@Comment:\tsome text \u{0015}100_200\u{0015} more text\n");
    assert!(tokens.iter().any(|t| matches!(t, Token::TextSegment(_))));
    assert!(
        tokens
            .iter()
            .any(|t| matches!(t, Token::MediaBullet { .. })),
        "expected bullet in @Comment, got {tokens:?}"
    );
}

/// Guards: Comment-header content recognizes an inline picture.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The image.jpg picture control
///   distinguishes comment picture admission from ordinary text.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_comment_with_inline_pic() {
    let tokens = lex("@Comment:\ttext \u{0015}%pic:\"image.jpg\"\u{0015} more\n");
    assert!(
        tokens.iter().any(|t| matches!(t, Token::InlinePic(_))),
        "expected inline pic in @Comment, got {tokens:?}"
    );
}

// ═══════════════════════════════════════════════════════════════
// Tier content with bullets
// ═══════════════════════════════════════════════════════════════

/// Guards: COM mode recognizes embedded and path-bearing picture controls.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The img.jpg and a18/image002.jpg controls
///   retain `InlinePic` recognition in the permitted condition.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_com_content_with_inline_pic() {
    for input in [
        "text \u{0015}%pic:\"img.jpg\"\u{0015} more\n",
        "pic002 \u{0015}%pic:\"a18/image002.jpg\"\u{0015}\n",
    ] {
        let tokens = lex_with(input, COND_COM_CONTENT);
        assert!(
            tokens.iter().any(|t| matches!(t, Token::InlinePic(_))),
            "{tokens:?}"
        );
    }
}

/// Guards: Generic text-tier mode refuses inline-picture recognition.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The same img.jpg control remains outside
///   the picture-enabled COM rule family.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_tier_content_no_inline_pic() {
    // Standard tiers (TIER_CONTENT) do NOT support inline pics
    let tokens = lex_with(
        "text \u{0015}%pic:\"img.jpg\"\u{0015} more\n",
        COND_TIER_CONTENT,
    );
    assert!(
        !tokens.iter().any(|t| matches!(t, Token::InlinePic(_))),
        "TIER_CONTENT should NOT parse inline pics"
    );
}

// ═══════════════════════════════════════════════════════════════
// @Birth of SPK, speaker embedded in prefix
// ═══════════════════════════════════════════════════════════════

/// Guards: A qualified birth header extracts its speaker separately.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The @Birth of CHI source specifies CHI
///   and unchanged date text.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_birth_of_header() {
    let tokens = lex("@Birth of CHI:\t28-JUL-2001\n");
    assert!(
        matches!(tokens[0], Token::HeaderBirthOf(ref prefix) if prefix.text() == "CHI"),
        "expected HeaderBirthOf(\"CHI\"), got {:?}",
        tokens[0]
    );
    assert!(matches!(tokens[1], Token::HeaderContent("28-JUL-2001")));
}

// ═══════════════════════════════════════════════════════════════
// Error recovery, lexer never fails, always returns error tokens
// ═══════════════════════════════════════════════════════════════

/// Guards: A bad main-tier control retains its error and subsequent words.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The BEL between hello/world must emit
///   `ErrorInMainContent` then preserve world and period.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_error_recovery_main_content() {
    // \x07 (BEL) is not a valid main content char → ErrorInMainContent, then continue
    let tokens = lex("*X:\thello \x07 world .\n");
    assert!(
        tokens
            .iter()
            .any(|t| matches!(t, Token::ErrorInMainContent(_))),
        "expected error token, got {tokens:?}"
    );
    assert!(
        tokens
            .iter()
            .any(|t| matches!(t, Token::Word { body: "world", .. })),
        "expected Word 'world' after error recovery, got {tokens:?}"
    );
    assert!(tokens.iter().any(|t| matches!(t, Token::Period(_))));
}

/// Guards: MOR error recovery resumes with a later lexical item.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The BEL before v/want must produce
///   `ErrorInMorContent` and retain the following v item.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_error_recovery_mor_content() {
    let tokens = lex_with("pro|I \x07 v|want .\n", COND_MOR_CONTENT);
    assert!(
        tokens
            .iter()
            .any(|t| matches!(t, Token::ErrorInMorContent(_)))
    );
    assert!(
        tokens
            .iter()
            .any(|t| matches!(t, Token::MorWord { pos: "v", .. }))
    );
}

/// Guards: GRA error recovery resumes with a later ROOT relation.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The BEL before 3/0/ROOT must retain
///   `ErrorInGraContent` and ROOT.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_error_recovery_gra_content() {
    let tokens = lex_with("1|2|SUBJ \x07 3|0|ROOT\n", COND_GRA_CONTENT);
    assert!(
        tokens
            .iter()
            .any(|t| matches!(t, Token::ErrorInGraContent(_)))
    );
    assert!(tokens.iter().any(|t| matches!(
        t,
        Token::GraRelation {
            relation: "ROOT",
            ..
        }
    )));
}

/// Guards: An invalid line retains its text and the next main-tier start.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The GARBAGE newline control must produce
///   `ErrorLine` before the later Star token.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_error_recovery_invalid_line() {
    let tokens = lex("GARBAGE\n*X:\thello .\n");
    assert!(
        matches!(tokens[0], Token::ErrorLine("GARBAGE")),
        "got {:?}",
        tokens[0]
    );
    assert!(tokens.iter().any(|t| matches!(t, Token::Star(_))));
}

/// Guards: An unclosed parenthesis is reported without swallowing the terminator.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The malformed shortening control
///   independently requires `ErrorUnclosedParen` and Period.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_error_unclosed_paren() {
    let tokens = lex("*X:\thello (unclosed .\n");
    assert!(
        tokens
            .iter()
            .any(|t| matches!(t, Token::ErrorUnclosedParen(_)))
    );
    assert!(tokens.iter().any(|t| matches!(t, Token::Period(_))));
}

/// Guards: Adversarial control and punctuation bytes form a complete UTF-8 token partition.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. Fifteen raw input controls require no
///   gaps, overlaps, empty tokens, invalid UTF-8 extents or omitted tail.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_never_panics_on_arbitrary_input() {
    let inputs = [
        "\x00",
        "\x01\x02\x03\x04",
        "@@@@",
        "****",
        "%%%%",
        "[[[[]]]",
        "(((())))",
        "++++++",
        "\t\t\t\t",
        "\r\n\r\n\r\n",
        "*:\t.\n",
        "%:\t.\n",
        "@:\t.\n",
        "*CHI:\t\x07\x08\x01\x02 .\n",
        "%mor:\t\x07|\x08 .\n",
    ];
    for input in &inputs {
        crate::fixture_utils::LexicalPartition::observe(input);
    }
}

// ── Corpus smoke test ───────────────────────────────────────────

/// Guards: The complete reference population retains every source byte in lexical partitions.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. Actual committed reference files must all
///   be readable and produce nonoverlapping complete UTF-8 token extents without missing-directory
///   success.
/// State: reads the committed reference corpus through `ChatCorpus::reference`, read-only;
///   its completeness over that whole population is the claim, so a literal cannot stand in.
/// Concurrency: none
#[test]
fn lex_corpus_main_tiers_no_panic() {
    let corpus = talkbank_parser_tests::chat_corpus::ChatCorpus::reference()
        .expect("complete readable reference population");
    for fixture in corpus.fixtures() {
        crate::fixture_utils::LexicalPartition::observe(fixture.source());
    }
}

// ═══════════════════════════════════════════════════════════════
// InlinePic in TIER_CONTENT
// ═══════════════════════════════════════════════════════════════

/// Guards: A standalone comment picture selects `InlinePic`.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The photo.jpg control has no surrounding
///   text to trigger the picture rule indirectly.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn com_content_inline_pic_standalone() {
    // Just the pic marker in COM_CONTENT
    let input = "\u{0015}%pic:\"photo.jpg\"\u{0015}\n";
    let tokens = lex_with(input, COND_COM_CONTENT);
    assert!(
        tokens.iter().any(|t| matches!(t, Token::InlinePic(_))),
        "expected InlinePic token in COM_CONTENT, got: {tokens:?}"
    );
}

// ═══════════════════════════════════════════════════════════════
// NonvocalSimple vs NonvocalBegin
// ═══════════════════════════════════════════════════════════════

/// Guards: Closed and spanning nonvocal forms preserve their descriptor payloads.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The BANG and THUMP spellings specify
///   simple versus begin/end token selection.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn nonvocal_simple_vs_begin() {
    // &{n=BANG} is nonvocal_simple, token carries just the label "BANG"
    let tokens = lex_with("&{n=BANG} what\n", COND_MAIN_CONTENT);
    assert!(
        matches!(tokens[0], Token::NonvocalSimple(x) if x.text() == "BANG"),
        "expected NonvocalSimple(\"BANG\"), got: {:?}",
        tokens[0]
    );

    // &{n=THUMP without } is nonvocal_begin, carries just "THUMP"
    let tokens2 = lex_with("&{n=THUMP word &}n=THUMP\n", COND_MAIN_CONTENT);
    assert!(
        matches!(tokens2[0], Token::NonvocalBegin(x) if x.text() == "THUMP"),
        "expected NonvocalBegin(\"THUMP\"), got: {:?}",
        tokens2[0]
    );
    assert!(
        tokens2
            .iter()
            .any(|t| matches!(t, Token::NonvocalEnd(x) if x.text() == "THUMP")),
        "expected NonvocalEnd(\"THUMP\"), got: {tokens2:?}"
    );
}

/// Guards: Long-feature begin/end tags extract their label.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The paired l=X source specifies identical
///   X payloads on both boundary tokens.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn long_feature_tags() {
    // &{l=X carries just "X", &}l=PAR carries just "PAR"
    let tokens = lex_with("&{l=X deal &}l=X\n", COND_MAIN_CONTENT);
    assert!(
        matches!(tokens[0], Token::LongFeatureBegin(x) if x.text() == "X"),
        "expected LongFeatureBegin(\"X\"), got: {:?}",
        tokens[0]
    );
    assert!(
        tokens
            .iter()
            .any(|t| matches!(t, Token::LongFeatureEnd(x) if x.text() == "X")),
        "expected LongFeatureEnd(\"X\"), got: {tokens:?}"
    );
}

// ═══════════════════════════════════════════════════════════════
// Bug fix regression tests; these test specific bugs found
// via corpus divergence analysis.
// ═══════════════════════════════════════════════════════════════

/// Pauses `(.)`, `(..)`, `(...)` must NOT be captured as Word/Shortening.
/// They're structural pause tokens that come before the Word rule.
/// Guards: Untimed pause punctuation cannot become rich words.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The three dot-count controls enter
///   isolated `MainContent` mode and must produce no Word.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_pause_not_shortening() {
    for (input, expected) in [
        ("(.) ", "PauseShort"),
        ("(..) ", "PauseMedium"),
        ("(...) ", "PauseLong"),
    ] {
        let tokens = lex_with(input, COND_MAIN_CONTENT);
        assert!(
            !tokens.iter().any(|t| matches!(t, Token::Word { .. })),
            "{expected}: '{input}' should NOT produce a word, got {tokens:?}"
        );
    }
}

/// Timed pauses `(1.2)` must be `PauseTimed`, not Shortening.
/// Guards: A decimal timed pause selects `PauseTimed`.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The isolated (1.2) source fixes pause
///   rule priority.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_timed_pause_not_shortening() {
    let tokens = lex_with("(1.2) ", COND_MAIN_CONTENT);
    assert!(
        tokens.iter().any(|t| matches!(t, Token::PauseTimed(_))),
        "(1.2) should produce PauseTimed, got {tokens:?}"
    );
}

/// `&` is forbidden in event labels (`&=LABEL`). `&=&=squeals` is a data
/// quality issue in 2 corpus files. Both parsers reject `&`:
/// - `TreeSitter`: `&` in `EVENT_SEGMENT_FORBIDDEN_BASE`
/// - Re2c: `&` excluded from `ev_char`
///
/// The re2c lexer splits `&=&=squeals`: first `&=` fails (next char `&`
/// not in `ev_char`), falls to Ampersand; then `&=squeals` → Event("squeals").
/// Guards: A forbidden ampersand cannot enter the event descriptor.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The repeated &= source must retain
///   exactly the descriptor squeals after the invalid prefix.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_event_ampersand_forbidden() {
    let tokens = lex("*X:\t&=&=squeals .\n");
    let event = tokens
        .iter()
        .find_map(|token| {
            let Token::Event(event) = token else {
                return None;
            };
            Some(event)
        })
        .expect("event remains after the forbidden ampersand");
    assert_eq!(event.text(), "squeals");
}

/// Continuation lines in %mor and %gra tiers: a tab-indented continuation is
/// lexed as whitespace (a Continuation token) and does not end the tier.
/// Found in: many files with long dependent tiers that span multiple lines.
/// Guards: A tab-indented continuation keeps the lexer in the tier's own mode: each
///   row's items on both physical lines are lexed as tier items, three in all.
/// Kind: boundary
/// Not a type: The start condition after the continuation is chosen by the lexer from
///   the bytes; no Rust type can say that a tab after a newline continues the tier.
///   One row per tier mode whose items are counted on both sides of the break.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn continuation_stays_in_tier_mode() {
    let is_mor = |token: &Token<'_>| matches!(token, Token::MorWord { .. });
    let is_gra = |token: &Token<'_>| matches!(token, Token::GraRelation { .. });
    // A capture-free predicate, so each closure coerces to a plain fn pointer.
    type IsItem = fn(&Token<'_>) -> bool;
    let rows: [(&str, IsItem); 2] = [
        ("%mor:\tpro|I v|want\n\tn|cookie .\n", is_mor),
        ("%gra:\t1|2|SUBJ 2|0|ROOT\n\t3|2|OBJ\n", is_gra),
    ];
    for (input, is_item) in rows {
        let tokens = lex(input);
        let items = tokens.iter().filter(|token| is_item(token)).count();
        assert_eq!(
            items, 3,
            "{input:?}: expected 3 tier items, tokens: {tokens:?}"
        );
    }
}

/// Standalone shortening `(parens)` should produce a rich Word token,
/// not a bare Shortening sub-token. The Word rule's `w_body` includes
/// `w_short`, so `(parens)` is a valid word body.
/// Guards: A complete parenthesized lexical item selects a rich word.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The isolated (parens) control
///   distinguishes shortening syntax from pauses.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_standalone_shortening_is_word() {
    let tokens = lex_with("(parens) ", COND_MAIN_CONTENT);
    assert!(
        tokens.iter().any(|t| matches!(t, Token::Word { .. })),
        "standalone (parens) should produce Word, got {tokens:?}"
    );
}

/// Standalone `:` in content is a colon SEPARATOR, not a lengthening.
/// grammar.js: separator = `choice(non_colon_separator`, colon)
/// Colon is only lengthening INSIDE a word body (handled by `w_body`).
/// Guards: A standalone colon cannot select lengthening grammar.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The hello colon world control requires no
///   Lengthening token between words.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_standalone_colon_is_separator() {
    // In MAIN_CONTENT, standalone : should be a separator, not Lengthening
    let tokens = lex("*X:\thello : world .\n");
    // The colon between words should be a separator (like comma/semicolon)
    // It should NOT be Lengthening (that's only inside word bodies)
    let has_lengthening = tokens.iter().any(|t| matches!(t, Token::Lengthening(_)));
    assert!(
        !has_lengthening,
        "standalone : between words should NOT be Lengthening, got {tokens:?}"
    );
}

/// Colon INSIDE a word IS lengthening: `da:h` → Word with body containing `:`.
/// Guards: An internal colon remains in the exact lexical body.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The da:h source independently requires
///   the complete da:h rich-word body.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_colon_inside_word_is_lengthening() {
    let tokens = lex("*X:\tda:h .\n");
    // The Word token should contain the colon in its body
    let body = tokens
        .iter()
        .find_map(|token| {
            let Token::Word { body, .. } = token else {
                return None;
            };
            Some(*body)
        })
        .expect("authored lengthened word");
    assert_eq!(body, "da:h");
}

/// CA intonation arrow after word should lex as a separator token,
/// not be consumed into the word body.
/// Guards: An adjacent CA arrow remains separate from the lexical word.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The no plus level-pitch Unicode control
///   requires both a Word and `LevelPitch` token.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_ca_intonation_arrow_after_word() {
    // → (U+2192) is an intonation contour that appears after words in CA
    let tokens = lex_with("no\u{2192} ", COND_MAIN_CONTENT);
    let has_word = tokens.iter().any(|t| matches!(t, Token::Word { .. }));
    let has_arrow = tokens.iter().any(|t| matches!(t, Token::LevelPitch(_)));
    assert!(
        has_word,
        "expected a Word token before arrow, got {tokens:?}"
    );
    assert!(
        has_arrow,
        "expected LevelPitch arrow token after word, got {tokens:?}"
    );
}

/// A filler in a multiword utterance preserves every lexical token.
/// The re2c parser was producing only 1 content item.
/// Guards: A filler does not truncate a seven-word lexical sequence.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The okay/so/um/how/is/your/talking input
///   specifies exact lexical cardinality seven.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_filler_in_utterance() {
    let tokens = lex("*INV:\tokay , so , &-um how is your talking .\n");
    let word_count = tokens
        .iter()
        .filter(|t| matches!(t, Token::Word { .. }))
        .count();
    assert_eq!(word_count, 7);
}

/// Debug: what tokens does the lexer produce for error marker [* s: ur]?
/// Guards: A colon-space error marker remains one error annotation.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The [* s: ur] bytes independently select
///   `ErrorMarkerAnnotation`.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lex_error_marker_with_colon() {
    let tokens = lex("*X:\tthat's [* s: ur] .\n");
    // Check for ErrorMarkerAnnotation token
    let has_error_marker = tokens
        .iter()
        .any(|t| matches!(t, Token::ErrorMarkerAnnotation(_)));
    assert!(
        has_error_marker,
        "should have ErrorMarkerAnnotation, got {tokens:?}"
    );
}

/// NUL is a forbidden source character (E315), not permission to ignore a tail.
/// Substitute it for the authored forbidden control to exercise the public
/// lexical boundary independently of the parser's whole-input control check.
/// Guards: NUL emits a located error in every start condition without truncation.
/// Kind: boundary
/// Not a type: `StartCondition` is a closed input-mode enum, and `ObservedWord` only projects actual
///   rich-word variants. Source partition admission retains borrowed input extents. Lexer rule
///   selection still has to interpret the supplied bytes. The E315-derived mutation and all fifteen
///   conditions require exact error context, complete extents, stable EOF and clean empty-input
///   controls.
/// State: [lexer-local-input]
/// Concurrency: none
#[test]
fn lexical_nul_is_reported_without_truncating_the_source() {
    use talkbank_parser_re2c::{lex as inspect, lex_line, lexer::StartCondition};
    let authored = include_str!("../../../../spec/rules/E315/control-character-in-a-main-tier.cha");
    assert_eq!(authored.matches('\u{1}').count(), 1);
    let source = authored.replace('\u{1}', "\0");
    let nul = source.find('\0').unwrap();
    let result = inspect(&source);
    assert!(!result.is_clean(), "NUL must not become clean EOF");
    let errors = result.errors();
    assert!(errors.iter().any(|error| error.span() == (nul..nul + 1)));
    assert_eq!(result.tokens().last().unwrap().1.end, source.len());
    assert!(result.error_report().contains("\\0"));

    for condition in [
        StartCondition::Initial,
        StartCondition::MainContent,
        StartCondition::MorContent,
        StartCondition::GraContent,
        StartCondition::PhoContent,
        StartCondition::SinContent,
        StartCondition::TierContent,
        StartCondition::ComContent,
        StartCondition::UserTierContent,
        StartCondition::HeaderContent,
        StartCondition::IdContent,
        StartCondition::TypesContent,
        StartCondition::LanguagesContent,
        StartCondition::ParticipantsContent,
        StartCondition::MediaContent,
    ] {
        for input in [&source[nul..], &source[nul..=nul]] {
            let result = lex_line(input, condition);
            assert!(!result.is_clean(), "{condition:?} {input:?}");
            let errors = result.errors();
            let first = errors.first().expect("the NUL is an error");
            assert_eq!(first.span(), 0..1, "{condition:?}");
            assert!(matches!(first.token(), Token::ErrorUnrecognized("\0")));
            assert_eq!(first.context(), "unrecognized character");
            assert!(result.error_report().contains("[0-1]"));
            assert!(result.error_report().contains("\\0"));
            let mut end = 0;
            for (_, span) in result.tokens() {
                assert_eq!(span.start, end, "no skipped source in {condition:?}");
                assert!(span.end > span.start);
                assert!(input.get(span.clone()).is_some());
                end = span.end;
            }
            assert_eq!(end, input.len(), "no omitted tail in {condition:?}");
            let mut lexer = Lexer::new(input, condition);
            while lexer.next().is_some() {}
            assert!(lexer.next().is_none());
            assert!(lexer.next().is_none());
        }
        let empty = lex_line("", condition);
        assert!(empty.is_clean());
        assert!(empty.tokens().is_empty());
        assert!(empty.error_report().is_empty());
    }
}
