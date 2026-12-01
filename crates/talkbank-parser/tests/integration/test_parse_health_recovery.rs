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

//! Test module for test parse health recovery in `talkbank-chat`.
//!
//! These tests document expected behavior and regressions.

use talkbank_model::model::{Line, ParseHealthState, ParseHealthTier};
use talkbank_model::{ErrorCode, ErrorCollector};
use talkbank_parser::TreeSitterParser;

/// Parses first utterance.
fn parse_first_utterance(
    parser: &TreeSitterParser,
    input: &str,
) -> (
    talkbank_model::model::Utterance,
    Vec<talkbank_model::ParseError>,
) {
    let errors = ErrorCollector::new();
    let file = parser.parse_chat_file_streaming(input, &errors);
    let diagnostics = errors.into_vec();
    let utterance = file
        .lines()
        .iter()
        .find_map(|line| match line {
            Line::Record(record) => {
                panic!(
                    "a test fixture's parse holds a file-level record: {:?}",
                    record.recovery()
                )
            }
            Line::Unreadable(line) => {
                panic!(
                    "a test fixture holds an unreadable line: {:?}",
                    line.bytes()
                )
            }
            Line::Utterance(utt) => Some(utt.as_ref().clone()),
            Line::Header(_) => None,
        })
        .expect("expected utterance");
    (utterance, diagnostics)
}

/// Unstructured recovery cannot identify a tier by scanning its text prefix.
/// Guards: Unstructured dependent source withdraws every uncertain dependent domain.
/// Kind: boundary
/// Not a type: Source-bound native recovery retains actual CST ranges and explicit model recovery
///   variants. ParseHealth withdraws the affected alignment domains before validation can consume
///   uncertain content. Five raw missing-separator MOR GRA PHO WOR and xfoo lines must retain
///   findings and taint all ten dependent domains while preserving main-tier trust.
/// State: [malformed-chat-observations]
/// Concurrency: [malformed-chat-isolation]
#[test]
fn unstructured_dependent_tiers_taint_all_alignment_domains() {
    let parser = TreeSitterParser::new().expect("native parser");
    let cases = [
        "%mor no_tab_separator",
        "%gra no_tab_separator",
        "%pho no_tab_separator",
        "%wor no_tab_separator",
        "%xfoo no_tab_separator",
    ];
    let dependent_tiers = [
        ParseHealthTier::Mor,
        ParseHealthTier::Gra,
        ParseHealthTier::Pho,
        ParseHealthTier::Wor,
        ParseHealthTier::Mod,
        ParseHealthTier::Sin,
        ParseHealthTier::Modsyl,
        ParseHealthTier::Phosyl,
        ParseHealthTier::Phoaln,
        ParseHealthTier::Phoint,
    ];

    for malformed_tier in cases {
        let input = format!("@UTF8\n@Begin\n*CHI:\thello .\n{malformed_tier}\n@End\n");
        let (utterance, diagnostics) = parse_first_utterance(&parser, &input);
        assert!(
            !diagnostics.is_empty(),
            "Expected parse diagnostics for malformed tier {malformed_tier}"
        );

        let ParseHealthState::Tainted(health) = utterance.parse_health() else {
            panic!("Expected parse health taint from malformed dependent tier");
        };
        assert!(
            health.is_tier_clean(ParseHealthTier::Main),
            "Main tier should remain clean for malformed dependent tier {malformed_tier}"
        );

        for tier in dependent_tiers {
            assert!(
                !health.is_tier_clean(tier),
                "Unexpected parse-health state for {tier:?} from malformed tier {malformed_tier}"
            );
        }
    }
}

/// Verifies a missing speaker marker does not fabricate an empty speaker utterance.
/// Guards: Missing speaker source refuses construction of an utterance.
/// Kind: boundary
/// Not a type: Source-bound native recovery retains actual CST ranges and explicit model recovery
///   variants. ParseHealth withdraws the affected alignment domains before validation can consume
///   uncertain content. The raw asterisk-colon hello line must produce structural recovery and no
///   fabricated speaker-bearing utterance.
/// State: [malformed-chat-observations]
/// Concurrency: [malformed-chat-isolation]
#[test]
fn missing_speaker_does_not_create_empty_speaker_utterance() {
    let parser = TreeSitterParser::new().expect("grammar loads");
    let input = "@UTF8\n@Begin\n*:\thello .\n@End\n";
    let errors = ErrorCollector::new();
    let file = parser.parse_chat_file_streaming(input, &errors);
    let diagnostics = errors.to_vec();
    assert!(
        diagnostics
            .iter()
            .any(|err| matches!(err.code, ErrorCode::UnparsableContent)),
        "Expected structural recovery without reconstructing a speaker, got: {:?}",
        diagnostics
            .iter()
            .map(|err| (&err.code, &err.message))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        file.utterance_count(),
        0,
        "no speaker-bearing utterance can be fabricated"
    );
}

/// Verifies malformed `@Participants` entries do not emit empty role placeholders.
/// Guards: Missing-role source retains one explicit incomplete participant entry.
/// Kind: boundary
/// Not a type: Source-bound native recovery retains actual CST ranges and explicit model recovery
///   variants. ParseHealth withdraws the affected alignment domains before validation can consume
///   uncertain content. The authored E513 input must retain its actual CHI declaration with
///   MissingRole and an EmptyParticipantRole finding.
/// State: [malformed-chat-observations]
/// Concurrency: [malformed-chat-isolation]
#[test]
fn participants_missing_role_does_not_emit_empty_role_entry() {
    let parser = TreeSitterParser::new().expect("grammar loads");
    let input = include_str!("../../../../spec/rules/E513/a-code-with-no-role.cha");
    let errors = ErrorCollector::new();
    let file = parser.parse_chat_file_streaming(input, &errors);
    let diagnostics = errors.to_vec();
    assert!(
        diagnostics
            .iter()
            .any(|err| err.code == ErrorCode::EmptyParticipantRole),
        "Expected EmptyParticipantRole diagnostic, got: {:?}",
        diagnostics
            .iter()
            .map(|err| (&err.code, &err.message))
            .collect::<Vec<_>>()
    );

    let entries = file
        .headers()
        .find_map(|header| {
            let talkbank_model::Header::Participants { entries } = header else {
                return None;
            };
            Some(entries)
        })
        .expect("retain the actual participant declaration");
    let [entry] = entries.as_slice() else {
        panic!("one authored participant entry required");
    };
    assert_eq!(entry.speaker_code.as_str(), "CHI");
    assert!(matches!(
        entry.details,
        talkbank_model::model::ParticipantDetails::MissingRole {}
    ));
}

/// Verifies malformed postcodes do not emit empty placeholder values.
/// Guards: Empty postcode source produces actual native recovery findings.
/// Kind: boundary
/// Not a type: Source-bound native recovery retains actual CST ranges and explicit model recovery
///   variants. ParseHealth withdraws the affected alignment domains before validation can consume
///   uncertain content. The raw plus-empty-bracket utterance must retain parser rejection findings
///   while the closed CodePayload representation already prevents a third placeholder state.
/// State: [malformed-chat-observations]
/// Concurrency: [malformed-chat-isolation]
#[test]
fn malformed_postcode_does_not_emit_empty_postcode_placeholder() {
    let parser = TreeSitterParser::new().expect("native parser");
    let input = "@UTF8\n@Begin\n*CHI:\thello . [+ ]\n@End\n";
    let (_utterance, diagnostics) = parse_first_utterance(&parser, input);
    assert!(
        !diagnostics.is_empty(),
        "Expected diagnostics for malformed postcode"
    );
}

/// Verifies empty `@Date` headers are preserved for validation-phase checks.
/// Guards: Empty Date source retains explicit empty content for later validation.
/// Kind: boundary
/// Not a type: Source-bound native recovery retains actual CST ranges and explicit model recovery
///   variants. ParseHealth withdraws the affected alignment domains before validation can consume
///   uncertain content. The actual empty Date header must survive native parsing without findings
///   as the Date-specific EmptyContent variant.
/// State: [malformed-chat-observations]
/// Concurrency: [malformed-chat-isolation]
#[test]
fn empty_date_header_is_preserved_as_empty_content_for_validation_phase() {
    let parser = TreeSitterParser::new().expect("grammar loads");
    let input = "@UTF8\n@Begin\n@Date:\t\n*CHI:\thello .\n@End\n";
    let errors = ErrorCollector::new();
    let file = parser.parse_chat_file_streaming(input, &errors);
    let diagnostics = errors.to_vec();
    assert!(
        diagnostics.is_empty(),
        "Empty @Date should remain parse-successful and be validated later, got parse diagnostics: {:?}",
        diagnostics
    );

    assert!(
        file.headers().any(|header| matches!(header,
            talkbank_model::Header::EmptyContent(empty)
            if empty.kind() == talkbank_model::model::HeaderKind::Plain(
                talkbank_model::model::PlainKind::Text(talkbank_model::model::TextKind::Date)
            )
        )),
        "retain the actual empty Date header"
    );
}
