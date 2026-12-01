//! Regression tests for `%pho`/`%mod` model primitives.
//!
//! These tests focus on serialization contracts and basic alignment assumptions
//! used by higher-level tier validators.
//! They intentionally avoid parser internals and operate on direct model
//! construction so failures isolate model-level regressions quickly.

use super::*;
use crate::model::NonEmptyVec;

/// `PhoWord` preserves IPA text through construction and accessors.
///
/// This is a baseline guard for lossless phonology token handling.
/// Guards: A phonological word retains the supplied multibyte IPA spelling.
/// Kind: boundary
/// Not a type: `PhoWord` admits one lexical token and `PhoGroupWords` owns a `NonEmptyVec` before its
///   item can be built. Raw Unicode text must pass the actual token constructor.
/// State: none
/// Concurrency: none
#[test]
fn test_pho_word_from_str() -> Result<(), Box<dyn std::error::Error>> {
    let word = PhoWord::new(crate::Location::Unlocated, "həˈloʊ")
        .map_err(|error| format!("a phonological word: {error:?}"))?;
    assert_eq!(word.as_str(), "həˈloʊ");
    Ok(())
}

/// Tier-type enum values serialize to canonical `%pho`/`%mod` prefixes.
///
/// Prefix correctness is required for full-tier `WriteChat` roundtrips.
/// Guards: The two phonology tier kinds emit their exact prefixes.
/// Kind: wire
/// Not a type: `PhoWord` admits one lexical token and `PhoGroupWords` owns a `NonEmptyVec` before its
///   item can be built. Source typing cannot establish the external prefix bytes.
/// State: none
/// Concurrency: none
#[test]
fn test_pho_tier_type_write_chat() {
    let pho = PhoTierType::Pho;
    let mod_type = PhoTierType::Mod;

    assert_eq!(pho.to_chat_string(), "%pho");
    assert_eq!(mod_type.to_chat_string(), "%mod");
}

/// Plain phonology words serialize without wrapper punctuation.
///
/// This protects the `PhoItem::Word` formatting branch.
/// Guards: A plain phonology item writes its word without group markers.
/// Kind: wire
/// Not a type: `PhoWord` admits one lexical token and `PhoGroupWords` owns a `NonEmptyVec` before its
///   item can be built. The item's serialization branch must preserve its actual token bytes.
/// State: none
/// Concurrency: none
#[test]
fn test_pho_item_word_write_chat() -> Result<(), Box<dyn std::error::Error>> {
    let item = PhoItem::Word(
        PhoWord::new(crate::Location::Unlocated, "həˈloʊ")
            .map_err(|error| format!("a phonological word: {error:?}"))?,
    );
    assert_eq!(item.to_chat_string(), "həˈloʊ");
    Ok(())
}

/// Grouped phonology words serialize with `‹...›` delimiters.
///
/// This ensures grouped token boundaries are preserved in output.
/// Guards: A nonempty phonology group writes its ordered words inside group delimiters.
/// Kind: wire
/// Not a type: `PhoWord` admits one lexical token and `PhoGroupWords` owns a `NonEmptyVec` before its
///   item can be built. Nonemptiness cannot establish delimiter placement and spacing.
/// State: none
/// Concurrency: none
#[test]
fn test_pho_item_group_write_chat() -> Result<(), Box<dyn std::error::Error>> {
    let item = PhoItem::Group(PhoGroupWords::new(NonEmptyVec::new(
        PhoWord::new(crate::Location::Unlocated, "wɑ")
            .map_err(|error| format!("a phonological word: {error:?}"))?,
        [PhoWord::new(crate::Location::Unlocated, "nə")
            .map_err(|error| format!("a phonological word: {error:?}"))?],
    )));
    assert_eq!(item.to_chat_string(), "‹wɑ nə›");
    Ok(())
}

/// A group has at least one word: the constructor from a plain list refuses
/// the empty one, and so does JSON, as a group and inside a tier item.
/// Guards: Empty raw lists and arrays are refused while strings and nonempty arrays retain distinct
///   item shapes.
/// Kind: wire
/// Not a type: `PhoWord` admits one lexical token and `PhoGroupWords` owns a `NonEmptyVec` before its
///   item can be built. Raw collections need admission before their nonempty proof exists.
/// State: none
/// Concurrency: none
#[test]
fn an_empty_group_is_refused_by_construction_and_on_the_wire()
-> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(
        PhoGroupWords::try_from(Vec::new()),
        Err(crate::model::EmptyCollection)
    );
    assert!(serde_json::from_str::<PhoGroupWords>("[]").is_err());
    assert!(serde_json::from_str::<PhoItem>("[]").is_err());
    // A nonempty array is a group; a string is a word.
    let group: PhoItem =
        serde_json::from_str(r#"["a", "b"]"#).map_err(|error| format!("a group: {error:?}"))?;
    assert!(matches!(&group, PhoItem::Group(group) if group.words().len() == 2));
    assert_eq!(
        serde_json::to_string(&group).map_err(|error| format!("json: {error:?}"))?,
        r#"["a","b"]"#
    );
    assert!(matches!(
        serde_json::from_str::<PhoItem>(r#""a""#).map_err(|error| format!("a word: {error:?}"))?,
        PhoItem::Word(_)
    ));
    Ok(())
}

/// Full `%pho` tier serialization includes prefix and token spacing.
///
/// This guards the common writer path used in roundtrip tests.
/// Guards: A complete phonology tier writes its prefix, tab and ordered words.
/// Kind: wire
/// Not a type: `PhoWord` admits one lexical token and `PhoGroupWords` owns a `NonEmptyVec` before its
///   item can be built. The actual tier writer must emit the specified external envelope.
/// State: none
/// Concurrency: none
#[test]
fn test_pho_tier_write_chat() -> Result<(), Box<dyn std::error::Error>> {
    let tier = PhoTier::new(
        crate::Location::Unlocated,
        vec![
            PhoItem::Word(
                PhoWord::new(crate::Location::Unlocated, "həˈloʊ")
                    .map_err(|error| format!("a phonological word: {error:?}"))?,
            ),
            PhoItem::Word(
                PhoWord::new(crate::Location::Unlocated, "wɜrld")
                    .map_err(|error| format!("a phonological word: {error:?}"))?,
            ),
        ],
    );

    assert_eq!(
        crate::DependentTier::Pho(tier).to_chat_string(),
        "%pho:\thəˈloʊ wɜrld"
    );
    Ok(())
}

/// JSON names the reason an item is refused: a derived untagged enum would
/// answer every failure with "data did not match any variant".
/// Guards: Malformed phonology JSON reports its precise lexical or empty-group reason.
/// Kind: wire
/// Not a type: `PhoWord` admits one lexical token and `PhoGroupWords` owns a `NonEmptyVec` before its
///   item can be built. Raw wire decoding and refusal wording remain dynamic boundaries.
/// State: none
/// Concurrency: none
#[test]
fn json_says_why_a_pho_item_is_refused() -> Result<(), Box<dyn std::error::Error>> {
    let empty_group = serde_json::from_str::<PhoTier>(r#"{"items": [[]]}"#)
        .err()
        .ok_or("expected an error, found a success")?;
    assert!(
        empty_group
            .to_string()
            .contains("a phonological group needs at least one word"),
        "{empty_group}"
    );
    for (json, reason) in [
        (r#"{"items": [[""]]}"#, "cannot be empty"),
        (r#"{"items": [["a b"]]}"#, "cannot contain a space"),
        (r#"{"items": [""]}"#, "cannot be empty"),
        (r#"{"items": ["a\u2039"]}"#, "group delimiter"),
    ] {
        let error = serde_json::from_str::<PhoTier>(json)
            .err()
            .ok_or("expected an error, found a success")?;
        assert!(error.to_string().contains(reason), "{json}: {error}");
    }
    // What a parser produces still reads back as itself.
    let json = r#"{"items":["a",["b","c"]]}"#;
    let tier: PhoTier = serde_json::from_str(json)?;
    assert_eq!(serde_json::to_string(&tier)?, json);
    Ok(())
}
