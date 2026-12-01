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

//! Tests for %wor tier parsing, alignment, and separator handling.
//!
//! Covers:
//! - Terminators are NOT counted as alignable content
//! - Tag-marker separators (comma `,`, tag `„`, vocative `‡`) parse as
//!   `WorItem::Separator`, not as words
//! - `words()` iterator and `word_count()` exclude separators
//! - Alignment counting excludes separators
//! - Roundtrip serialization preserves separators

use talkbank_model::alignment::{WorTimingSidecar, resolve_wor_timing_sidecar};
use talkbank_model::model::dependent_tier::WorTier;
use talkbank_model::model::dependent_tier::wor::{WorItem, WorSeparator};
use talkbank_model::model::{Line, Terminator, WriteChat};
use talkbank_model::{ChatParser, ErrorCollector};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::test_error::TestError;

/// Tests wor tier terminator not counted in real parse.
/// Guards: Main/WOR terminators do not create positional word slots.
/// Kind: policy
/// Not a type: Parsed WOR items keep words separators terminators and optional inline bullets in
///   distinct variants. The fixture consumes its parsed document to move the WOR tier without deep
///   cloning. Positional correspondence is admitted from actual main/WOR word counts and does not
///   certify acoustic timing. The supplied three timed words plus period must produce Positional
///   count three through actual source parsing.
/// State: none
/// Concurrency: none
#[test]
fn test_wor_tier_terminator_not_counted_in_real_parse() -> Result<(), TestError> {
    // Main tier: 3 words + 1 terminator
    // %wor tier: 3 words with timing bullets + terminator
    // Terminators are NOT counted as alignable content
    let source = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n@ID:\teng|corpus|CHI|||||Target_Child|||\n*CHI:\thello world today .\n%wor:\thello \u{0015}100_200\u{0015} world \u{0015}300_400\u{0015} today \u{0015}500_600\u{0015} .\n@End\n";

    let parser = TreeSitterParser::new().map_err(|err| TestError::ParserInit(err.to_string()))?;
    let chat_file =
        talkbank_parser_tests::test_error::strict_parse(parser.parse_chat_file(source))?;

    let utterance = chat_file
        .utterances()
        .next()
        .ok_or_else(|| TestError::Failure("No utterance found".into()))?;
    let main = &utterance.main;
    let wor = utterance
        .wor_tier()
        .ok_or_else(|| TestError::Failure("No wor tier found".to_string()))?;

    // Resolve the timing sidecar: 3 main-tier Wor words ↔ 3 %wor words.
    let sidecar = resolve_wor_timing_sidecar(main, wor);

    assert_eq!(
        sidecar,
        WorTimingSidecar::Positional { count: 3 },
        "terminator must not participate in the Wor filtered count"
    );

    Ok(())
}

/// Helper to extract the WorTier from a parsed CHAT string
fn parse_wor_tier(source: &str) -> Result<WorTier, TestError> {
    let parser = TreeSitterParser::new().map_err(|err| TestError::ParserInit(err.to_string()))?;
    let chat_file =
        talkbank_parser_tests::test_error::strict_parse(parser.parse_chat_file(source))?;

    chat_file
        .into_document()
        .lines()
        .iter()
        .filter_map(|line| {
            let Line::Utterance(utterance) = line else {
                return None;
            };
            Some(utterance)
        })
        .flat_map(|utterance| utterance.tiers().dependent_tiers.iter())
        .find_map(|entry| {
            let talkbank_model::DependentTier::Wor(wor) = &entry.tier else {
                return None;
            };
            Some(wor.clone())
        })
        .ok_or_else(|| TestError::Failure("No wor tier found".into()))
}

/// Tests wor terminator only.
/// Guards: A terminator-only WOR tier has no word slots.
/// Kind: policy
/// Not a type: Parsed WOR items keep words separators terminators and optional inline bullets in
///   distinct variants. The fixture consumes its parsed document to move the WOR tier without deep
///   cloning. Positional correspondence is admitted from actual main/WOR word counts and does not
///   certify acoustic timing. The supplied paralinguistic main tier with WOR period must retain
///   word count zero and an explicit Period terminator.
/// State: none
/// Concurrency: none
#[test]
fn test_wor_terminator_only() -> Result<(), TestError> {
    // %wor:\t., valid when main tier has only paralinguistic markers like &=nods
    let source = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n@ID:\teng|corpus|CHI|||||Target_Child|||\n*CHI:\t&=nods .\n%wor:\t.\n@End\n";

    let wor = parse_wor_tier(source)?;

    // Should have 0 words and a period terminator
    assert_eq!(wor.word_count(), 0, "Expected 0 words");
    assert!(
        matches!(wor.terminator, Some(Terminator::Period { .. })),
        "Expected Period terminator, got {:?}",
        wor.terminator
    );

    Ok(())
}

/// Tests wor words with timing.
/// Guards: WOR words retain their exact individual inline timing payloads.
/// Kind: wire
/// Not a type: Parsed WOR items keep words separators terminators and optional inline bullets in
///   distinct variants. The fixture consumes its parsed document to move the WOR tier without deep
///   cloning. Positional correspondence is admitted from actual main/WOR word counts and does not
///   certify acoustic timing. The supplied hello/world tier must retain two lexical words timings
///   100-200/300-400 and its Period terminator.
/// State: none
/// Concurrency: none
#[test]
fn test_wor_words_with_timing() -> Result<(), TestError> {
    // Normal %wor with words and timing bullets
    let source = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n@ID:\teng|corpus|CHI|||||Target_Child|||\n*CHI:\thello world .\n%wor:\thello \u{0015}100_200\u{0015} world \u{0015}300_400\u{0015} .\n@End\n";

    let wor = parse_wor_tier(source)?;
    let words: Vec<_> = wor.words().collect();

    assert_eq!(words.len(), 2, "Expected 2 words");
    assert_eq!(words[0].cleaned_text(), "hello");
    let b0 = words[0]
        .inline_bullet
        .as_ref()
        .expect("expected bullet on word 0");
    assert_eq!(b0.timing.start_ms, 100);
    assert_eq!(b0.timing.end_ms, 200);

    assert_eq!(words[1].cleaned_text(), "world");
    let b1 = words[1]
        .inline_bullet
        .as_ref()
        .expect("expected bullet on word 1");
    assert_eq!(b1.timing.start_ms, 300);
    assert_eq!(b1.timing.end_ms, 400);
    assert!(matches!(wor.terminator, Some(Terminator::Period { .. })));

    Ok(())
}

/// Tests wor words without timing.
/// Guards: Untimed WOR words retain genuine absent bullets.
/// Kind: wire
/// Not a type: Parsed WOR items keep words separators terminators and optional inline bullets in
///   distinct variants. The fixture consumes its parsed document to move the WOR tier without deep
///   cloning. Positional correspondence is admitted from actual main/WOR word counts and does not
///   certify acoustic timing. The supplied hello/world tier must retain both words with None inline
///   bullets and an explicit Period terminator.
/// State: none
/// Concurrency: none
#[test]
fn test_wor_words_without_timing() -> Result<(), TestError> {
    // %wor with words but no timing bullets
    let source = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n@ID:\teng|corpus|CHI|||||Target_Child|||\n*CHI:\thello world .\n%wor:\thello world .\n@End\n";

    let wor = parse_wor_tier(source)?;
    let words: Vec<_> = wor.words().collect();

    assert_eq!(words.len(), 2, "Expected 2 words");
    assert_eq!(words[0].cleaned_text(), "hello");
    assert!(words[0].inline_bullet.is_none());
    assert_eq!(words[1].cleaned_text(), "world");
    assert!(words[1].inline_bullet.is_none());
    assert!(matches!(wor.terminator, Some(Terminator::Period { .. })));

    Ok(())
}

/// Tests wor question terminator.
/// Guards: Question punctuation remains a separate WOR terminator.
/// Kind: wire
/// Not a type: Parsed WOR items keep words separators terminators and optional inline bullets in
///   distinct variants. The fixture consumes its parsed document to move the WOR tier without deep
///   cloning. Positional correspondence is admitted from actual main/WOR word counts and does not
///   certify acoustic timing. The supplied what-question source must retain one what word and the
///   Question terminator.
/// State: none
/// Concurrency: none
#[test]
fn test_wor_question_terminator() -> Result<(), TestError> {
    // %wor with question terminator
    let source = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n@ID:\teng|corpus|CHI|||||Target_Child|||\n*CHI:\twhat ?\n%wor:\twhat ?\n@End\n";

    let wor = parse_wor_tier(source)?;
    let words: Vec<_> = wor.words().collect();

    assert_eq!(words.len(), 1);
    assert_eq!(words[0].cleaned_text(), "what");
    assert!(matches!(wor.terminator, Some(Terminator::Question { .. })));

    Ok(())
}

const SEPARATOR_BODY: &str = "well , you know „ friend ‡ listen .";

fn check_wor_separators(
    parser: &impl ChatParser,
    source: &str,
) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let origin = 37;
    let errors = ErrorCollector::new();
    let model = parser
        .parse_chat_file(source, origin, &errors)
        .into_option()
        .ok_or("reference parse refused")?;
    assert!(errors.is_empty(), "{:?}", errors.into_vec());
    let utterance = model
        .utterances()
        .next()
        .ok_or("separator utterance missing")?;
    let wor = utterance.wor_tier().ok_or("parsed WOR tier missing")?;
    let projected = utterance.main.wor_projection();
    let generated = projected.generate_tier();

    let expected = [
        (WorSeparator::Comma, ","),
        (WorSeparator::Tag, "„"),
        (WorSeparator::Vocative, "‡"),
    ];
    for (tier, label) in [(wor, "%wor"), (&generated, "*CHI")] {
        let line = format!("{label}:\t{SEPARATOR_BODY}");
        let offset = origin + source.find(&line).ok_or("expected source line")?;
        // Whole lists, so a missing, extra or unlocated separator fails here.
        let observed: Vec<_> = tier
            .items
            .iter()
            .filter_map(|item| match item {
                WorItem::Word(_) | WorItem::Untranscribed(_) => None,
                WorItem::Separator { marker, location } => {
                    Some((*marker, location.span().map(|span| span.to_range())))
                }
            })
            .collect();
        let placed = expected
            .iter()
            .map(|(marker, glyph)| {
                let start = offset + line.find(glyph).ok_or("expected marker in source")?;
                Ok((*marker, Some(start..start + glyph.len())))
            })
            .collect::<Result<Vec<_>, &str>>()?;
        assert_eq!(observed, placed, "{label}");
        assert_eq!(tier.to_chat_string(), format!("%wor:\t{SEPARATOR_BODY}"));
    }
    let talkbank_model::alignment::WorTimingBinding::CountMatched(binding) =
        projected.bind_timing(Some(wor))
    else {
        return Err("separator parity must preserve the matched count".into());
    };
    assert_eq!(binding.slot_count().get(), 5);
    Ok(serde_json::to_value(wor)?)
}

/// Guards: Each authored WOR separator retains its glyph, position and location through
///   both parsers and generation, and raw JSON refuses a main-tier-only separator.
/// Kind: wire
/// Not a type: The closed marker type cannot encode another glyph. These source bytes decide
///   which marker and span each backend supplies. External JSON decides whether a glyph can
///   enter the type without passing through either parser. The published schema and Rust decoder
///   independently admit those bytes.
/// State: Embedded authored CHAT reference and in-memory JSON payloads.
/// Concurrency: Each backend owns its model and findings for the immutable source.
#[test]
fn authored_wor_separators_preserve_source_alignment_and_wire()
-> Result<(), Box<dyn std::error::Error>> {
    let source = include_str!("../../../../corpus/reference/tiers/wor-separators.cha");
    let tree = TreeSitterParser::new()?;
    let native = talkbank_parser_re2c::Re2cParser::new();
    let mut wire = check_wor_separators(&tree, source)?;
    assert_eq!(check_wor_separators(&native, source)?, wire);
    let schema = serde_json::to_value(schemars::schema_for!(WorTier))?;
    let validator = jsonschema::validator_for(&schema)?;
    assert!(validator.is_valid(&wire));
    let imported: WorTier = serde_json::from_value(wire.clone())?;
    assert_eq!(
        imported.to_chat_string(),
        format!("%wor:\t{SEPARATOR_BODY}")
    );
    assert_eq!(wire.pointer("/items/1/text"), Some(&serde_json::json!(",")));
    *wire
        .pointer_mut("/items/1/text")
        .ok_or("separator text missing")? = serde_json::json!(";");
    assert!(!validator.is_valid(&wire));
    assert!(serde_json::from_value::<WorTier>(wire).is_err());
    Ok(())
}
