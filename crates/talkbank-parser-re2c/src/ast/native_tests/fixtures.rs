//! Native AST of the checked-in fixtures, pinned by snapshots.

use super::fixture_entries::load_fixture;
use crate::ast::*;
use insta::assert_yaml_snapshot;

/// Guards: Every main-tier fixture parses and the first ten retain their reviewed native models.
/// Kind: transcript
/// Not a type: the fixture loader admits a nonempty population and terminates every logical
///   entry once; a clean parse is required of each. Ten existing snapshots constrain grammar
///   output beyond population admission.
/// State: [re2c-fixture-files]
/// Concurrency: none
#[test]
fn parse_main_tier_fixtures() {
    let entries = load_fixture("main_tier");
    for (i, input) in entries.iter().enumerate() {
        let model = super::ast_main_tier(input).expect("fixture main tier parses");
        if i < 10 {
            assert_yaml_snapshot!(format!("main_tier_{i}"), model);
        }
    }
}

/// Guards: Every rich main-tier fixture parses and the first fifteen retain their reviewed models.
/// Kind: transcript
/// Not a type: the fixture loader admits a nonempty population and terminates every logical
///   entry once; a clean parse is required of each. The original groups and annotations must
///   survive the same parse used for complete-population admission.
/// State: [re2c-fixture-files]
/// Concurrency: none
#[test]
fn parse_all_main_tier_rich() {
    let entries = load_fixture("main_tier_rich");
    for (i, input) in entries.iter().enumerate() {
        let model = super::ast_main_tier(input).expect("fixture main tier parses");
        if i < 15 {
            assert_yaml_snapshot!(format!("main_tier_rich_{i}"), model);
        }
    }
}

/// Guards: the native file parser preserves the authored full-document AST snapshot.
/// Kind: transcript
/// Not a type: admitted lexer coordinates cannot establish the grammar and serialization choices pinned by the exact snapshot.
/// State: one in-memory CHAT observation plus the committed snapshot file, which is the expected transcript artifact.
/// Concurrency: [immutable-input-owned-models]
#[test]
fn snapshot_parsed_file() {
    let input = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Child, MOT Mother\n@ID:\teng|corpus|CHI|3;00.||||Child|||\n*CHI:\thello .\n%mor:\tn|hello .\n@End\n";
    let file = super::parse_clean(input);
    assert_yaml_snapshot!(file);
}

/// Guards: Single-word admission retains a text body item.
/// Kind: boundary
/// Not a type: `FixtureEntries` privately admits a nonempty population and terminates every logical
///   entry once. Parsing and snapshots consume the same borrowed entry and retain the admitted
///   model. The hello bytes must become one exact Text payload.
/// State: [talkbank-parser-re2c-parser-fixtures-state]
/// Concurrency: none
#[test]
fn parse_single_word() {
    super::with_ast_word("hello", |w| {
        assert_eq!(w.body().len(), 1);
        assert!(matches!(&w.body()[0], WordBodyItem::Text(text) if text.as_ref() == "hello"));
    })
    .expect("one word");
}

/// Guards: Single-word admission preserves a compound marker.
/// Kind: boundary
/// Not a type: `FixtureEntries` privately admits a nonempty population and terminates every logical
///   entry once. Parsing and snapshots consume the same borrowed entry and retain the admitted
///   model. The ice+cream bytes must produce a compound body with the joining marker.
/// State: [talkbank-parser-re2c-parser-fixtures-state]
/// Concurrency: none
#[test]
fn parse_single_compound_word() {
    super::with_ast_word("ice+cream", |w| {
        assert!(w.body().len() >= 3);
        assert!(
            w.body()
                .iter()
                .any(|t| matches!(t, WordBodyItem::CompoundMarker(_)))
        );
    })
    .expect("one word");
}
