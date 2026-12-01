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
//! Every Conversation Analysis symbol in the registry reaches the word
//! content the generated table names, through the parser.
//!
//! `spec/symbols/symbol_registry.json` is the one owner of the closed
//! vocabulary; `CAElementType::from_char` and `CADelimiterType::from_char`
//! are generated from it. The word converter carried its own hand-written
//! copies of both tables until 2026-09-09, agreeing with the generated ones
//! by luck: the module holding the generated dispatch was not even
//! declared, so nothing called it and nothing compared the two. The
//! converter dispatches through the generated tables now, and this test is
//! what notices if the registry, the grammar and the converter ever stop
//! agreeing: each symbol's own registry example is parsed, and the word it
//! marks must carry the variant `from_char` names for it.
//!
//! SURVIVES a type, as a MEASUREMENT: of the parser against the registry it
//! is generated from. The tables cannot drift any more; the grammar's
//! token sets still can.

use talkbank_model::ChatParser;
use talkbank_model::alignment::helpers::{WordItem, walk_words};
use talkbank_model::content::word::WordContent;
use talkbank_model::model::{CADelimiterType, CAElementType};
use talkbank_parser::TreeSitterParser;
use talkbank_parser_tests::test_error::TestError;

#[derive(serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum ParseRole {
    WordAttached,
    PairedStretch,
}
#[derive(serde::Deserialize)]
struct RawSymbol {
    id: String,
    codepoint: String,
    parse_role: ParseRole,
    example: String,
}
#[derive(serde::Deserialize)]
struct RawRegistry {
    symbols: Vec<RawSymbol>,
}
enum Expected {
    Element(CAElementType),
    Stretch(CADelimiterType),
}
struct Symbol {
    id: String,
    example: String,
    expected: Expected,
}
struct Registry {
    symbols: Vec<Symbol>,
}

/// Complete role and generated-table admission precedes any parser measurement.
fn registry() -> Result<Registry, TestError> {
    let path = talkbank_repo::root()
        .expect("runtime chatter checkout")
        .join("spec/symbols/symbol_registry.json");
    let text = std::fs::read_to_string(&path)
        .map_err(|err| TestError::Failure(format!("reading {}: {err}", path.display())))?;
    let raw: RawRegistry = serde_json::from_str(&text)
        .map_err(|err| TestError::Failure(format!("decoding {}: {err}", path.display())))?;
    let symbols = raw
        .symbols
        .into_iter()
        .map(|raw| {
            let character = char_of(&raw.codepoint)?;
            let expected = match raw.parse_role {
                ParseRole::WordAttached => {
                    CAElementType::from_char(character).map(Expected::Element)
                }
                ParseRole::PairedStretch => {
                    CADelimiterType::from_char(character).map(Expected::Stretch)
                }
            }
            .ok_or_else(|| {
                TestError::Failure(format!(
                    "{}: {:?} missing from generated CA vocabulary",
                    raw.id, character
                ))
            })?;
            Ok(Symbol {
                id: raw.id,
                example: raw.example,
                expected,
            })
        })
        .collect::<Result<Vec<_>, TestError>>()?;
    let elements: std::collections::HashSet<_> = symbols
        .iter()
        .filter_map(|symbol| match symbol.expected {
            Expected::Element(value) => Some(value),
            Expected::Stretch(_) => None,
        })
        .collect();
    let stretches: std::collections::HashSet<_> = symbols
        .iter()
        .filter_map(|symbol| match symbol.expected {
            Expected::Element(_) => None,
            Expected::Stretch(value) => Some(value),
        })
        .collect();
    if elements != CAElementType::ALL.iter().copied().collect()
        || stretches != CADelimiterType::ALL.iter().copied().collect()
    {
        return Err(TestError::Failure(
            "registry must cover the complete generated CA vocabulary".into(),
        ));
    }
    Ok(Registry { symbols })
}

/// The character a registry codepoint (`U+2051`) names.
fn char_of(codepoint: &str) -> Result<char, TestError> {
    let hex = codepoint
        .strip_prefix("U+")
        .ok_or_else(|| TestError::Failure(format!("codepoint {codepoint:?} is not `U+hex`")))?;
    let value = u32::from_str_radix(hex, 16)
        .map_err(|err| TestError::Failure(format!("codepoint {codepoint:?}: {err}")))?;
    char::from_u32(value)
        .ok_or_else(|| TestError::Failure(format!("codepoint {codepoint:?} is no char")))
}

/// What the parser put in the words of a main tier for one symbol: the CA
/// element types and delimiter types, in order.
fn ca_pieces(
    line: &str,
    parser: &TreeSitterParser,
) -> Result<(Vec<CAElementType>, Vec<CADelimiterType>), TestError> {
    let tier = talkbank_parser_tests::test_error::fragment_result(|errors| {
        parser.parse_main_tier(line, 0, errors)
    })
    .map_err(|err| TestError::Failure(format!("{line:?} did not parse: {err:?}")))?;
    let mut elements = Vec::new();
    let mut delimiters = Vec::new();
    walk_words(&tier.content.content, None, &mut |leaf| {
        if let WordItem::Word(word) = leaf {
            for piece in word.content().iter() {
                if let WordContent::CAElement(element) = piece {
                    elements.push(element.element_type);
                } else if let WordContent::CADelimiter(delimiter) = piece {
                    delimiters.push(delimiter.delimiter_type);
                }
            }
        }
    });
    Ok((elements, delimiters))
}

/// A `word_attached` symbol's example carries exactly its element and no
/// delimiter; a `paired_stretch` symbol's example carries its delimiter
/// twice, opening and closing the stretch, and no element. Any other role
/// is not this test's.
/// Guards: Every admitted CA registry example reaches its exact generated word-content variant
/// Kind: measurement
/// Not a type: Registry admission deserializes a closed ParseRole validates the actual Unicode
///   scalar and resolves an Expected element or stretch payload through the generated vocabulary.
///   The admitted collection covers both complete generated ALL sets. Consumers have no
///   unknown-role branch or independent codepoint/role pairing.  Closed registry admission cannot
///   force actual grammar tokenization and native word lowering to emit the named element or paired
///   delimiter. Each authored example must produce its exact ordered variant with no competing
///   family. Unknown roles now fail metadata admission instead of silently leaving the measurement.
/// State: [spec-registry-inputs]
/// Concurrency: [spec-registry-inputs-isolation]
#[test]
fn every_registry_symbol_reaches_the_generated_variant_through_the_parser() -> Result<(), TestError>
{
    let parser = TreeSitterParser::new()?;
    let mut wrong = Vec::new();
    for symbol in registry()?.symbols {
        match symbol.expected {
            Expected::Element(expected) => match ca_pieces(&symbol.example, &parser) {
                Ok((elements, delimiters)) if elements == [expected] && delimiters.is_empty() => {}
                Ok((elements, delimiters)) => wrong.push(format!(
                    "{}: expected element {expected:?}, got {elements:?} and {delimiters:?}",
                    symbol.id
                )),
                Err(error) => wrong.push(format!("{}: {error:?}", symbol.id)),
            },
            Expected::Stretch(expected) => match ca_pieces(&symbol.example, &parser) {
                Ok((elements, delimiters))
                    if delimiters == [expected, expected] && elements.is_empty() => {}
                Ok((elements, delimiters)) => wrong.push(format!(
                    "{}: expected paired {expected:?}, got {elements:?} and {delimiters:?}",
                    symbol.id
                )),
                Err(error) => wrong.push(format!("{}: {error:?}", symbol.id)),
            },
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    Ok(())
}
