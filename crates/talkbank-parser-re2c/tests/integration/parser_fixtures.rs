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

//! Parser tests using checked-in authored fixtures.
//!
//! Each test loads synthetic CHAT lines from `tests/fixtures/` and checks
//! the model `Re2cParser` produces from them. The native AST of the same
//! fixtures is pinned by the crate's own tests (`src/ast/native_tests`),
//! since the AST is crate-private.

use crate::fixture_utils::load_fixture;
use insta::assert_yaml_snapshot;
use talkbank_model::{ChatParser, Separator, UtteranceContent};
use talkbank_parser_re2c::Re2cParser;

// ═══════════════════════════════════════════════════════════════
// Main tier parsing from fixtures
// ═══════════════════════════════════════════════════════════════

// Test state re2c-fixture-files: reads the checked-in synthetic fixture text under
// crates/talkbank-parser-re2c/tests/fixtures, read-only, and where a test snapshots, its
// reviewed insta snapshot files; lexer and parser values are local to the test, and no
// corpus outside the repository is read.

// ═══════════════════════════════════════════════════════════════
// Main tier parser, snapshot specific fixture entries
// ═══════════════════════════════════════════════════════════════

// ═══════════════════════════════════════════════════════════════
// Lexer-only verification of every fixture lives in
// fixture_utils::every_fixture_lexes_clean, driven by the directory.
// ═══════════════════════════════════════════════════════════════

// Test state talkbank-parser-re2c-parser-fixtures-state: none, literal source and locally owned
// parser/model observations only.

/// Guards: A trailing CA no-break marker remains a separator with absent terminator.
/// Kind: policy
/// Not a type: `FixtureEntries` privately admits a nonempty population and terminates every logical
///   entry once. Parsing and snapshots consume the same borrowed entry and retain the admitted
///   model. The written no-break Unicode marker must select `CaNoBreak` through native-to-shared
///   conversion.
/// State: [talkbank-parser-re2c-parser-fixtures-state]
/// Concurrency: none
#[test]
fn trailing_ca_no_break_stays_separator_in_model_conversion() {
    let input = "*CHI:\tno break ≈\n";
    let conversion_errors = talkbank_model::ErrorCollector::new();
    let main_tier = crate::re2c_main_tier(input, &conversion_errors);
    assert!(conversion_errors.into_vec().is_empty());

    assert!(
        main_tier.content.ending.is_unterminated(),
        "trailing CA no-break must not become a terminator"
    );
    assert!(matches!(
        main_tier.content.content.last(),
        Some(UtteranceContent::Separator(Separator::CaNoBreak { .. }))
    ));
}

/// Guards: A trailing CA technical-break marker remains a separator with absent terminator.
/// Kind: policy
/// Not a type: `FixtureEntries` privately admits a nonempty population and terminates every logical
///   entry once. Parsing and snapshots consume the same borrowed entry and retain the admitted
///   model. The written technical-break Unicode marker must select `CaTechnicalBreak` through
///   conversion.
/// State: [talkbank-parser-re2c-parser-fixtures-state]
/// Concurrency: none
#[test]
fn trailing_ca_technical_break_stays_separator_in_model_conversion() {
    let input = "*CHI:\ttechnical break ≋\n";
    let conversion_errors = talkbank_model::ErrorCollector::new();
    let main_tier = crate::re2c_main_tier(input, &conversion_errors);
    assert!(conversion_errors.into_vec().is_empty());

    assert!(
        main_tier.content.ending.is_unterminated(),
        "trailing CA technical-break must not become a terminator"
    );
    assert!(matches!(
        main_tier.content.content.last(),
        Some(UtteranceContent::Separator(
            Separator::CaTechnicalBreak { .. }
        ))
    ));
}

// ═══════════════════════════════════════════════════════════════
// %mor tier parsing from fixtures
// ═══════════════════════════════════════════════════════════════

/// Guards: Every MOR fixture retains items and the first five preserve snapshots.
/// Kind: transcript
/// Not a type: `FixtureEntries` privately admits a nonempty population and terminates every logical
///   entry once. Parsing and snapshots consume the same borrowed entry and retain the admitted
///   model. The authored POS/lemma/feature and clitic populations require actual morphological
///   parsing.
/// State: [re2c-fixture-files]
/// Concurrency: none
#[test]
fn parse_all_mor_fixtures() {
    let entries = load_fixture("tier_mor");
    for (i, entry) in entries.iter().enumerate() {
        let input = entry.strip_prefix("%mor:\t").expect("MOR fixture prefix");
        let tier = Re2cParser
            .parse_mor_tier(input, 0, &talkbank_model::NullErrorSink)
            .into_option()
            .expect("MOR fixture parses");
        assert!(!tier.items().is_empty());
        if i < 5 {
            assert_yaml_snapshot!(format!("mor_{i}"), tier);
        }
    }
}

// ═══════════════════════════════════════════════════════════════
// %gra tier parsing from fixtures
// ═══════════════════════════════════════════════════════════════

/// Guards: Every GRA fixture retains relations and the first five preserve snapshots.
/// Kind: transcript
/// Not a type: `FixtureEntries` privately admits a nonempty population and terminates every logical
///   entry once. Parsing and snapshots consume the same borrowed entry and retain the admitted
///   model. The authored dependency triples must produce the same relation payloads, including the
///   existing Option wire shape.
/// State: [re2c-fixture-files]
/// Concurrency: none
#[test]
fn parse_all_gra_fixtures() {
    let entries = load_fixture("tier_gra");
    for (i, entry) in entries.iter().enumerate() {
        let input = entry
            .strip_prefix("%gra:\t")
            .expect("fixture retains its declared prefix");
        let tier = Re2cParser
            .parse_gra_tier(input, 0, &talkbank_model::NullErrorSink)
            .into_option()
            .expect("fixture body parses");
        assert!(!tier.relations().is_empty());
        if i < 5 {
            assert_yaml_snapshot!(format!("gra_{i}"), Some(&tier));
        }
    }
}

// ═══════════════════════════════════════════════════════════════
// @ID header parsing from fixtures
// ═══════════════════════════════════════════════════════════════

/// Guards: Every ID fixture parses and the first five preserve field snapshots.
/// Kind: transcript
/// Not a type: `FixtureEntries` privately admits a nonempty population and terminates every logical
///   entry once. Parsing and snapshots consume the same borrowed entry and retain the admitted
///   model. The authored pipe positions must retain their existing identity field values.
/// State: [re2c-fixture-files]
/// Concurrency: none
#[test]
fn parse_all_id_fixtures() {
    let entries = load_fixture("header_id");
    for (i, entry) in entries.iter().enumerate() {
        assert!(
            entry.starts_with("@ID:\t"),
            "fixture retains its declared prefix"
        );
        let tier = Re2cParser
            .parse_id_header(entry, 0, &talkbank_model::NullErrorSink)
            .into_option()
            .expect("fixture header parses");

        if i < 5 {
            assert_yaml_snapshot!(format!("id_{i}"), tier);
        }
    }
}

// ═══════════════════════════════════════════════════════════════
// @Languages header parsing from fixtures
// ═══════════════════════════════════════════════════════════════

/// Guards: Every language fixture parses nonempty codes and sampled snapshots.
/// Kind: transcript
/// Not a type: `FixtureEntries` privately admits a nonempty population and terminates every logical
///   entry once. Parsing and snapshots consume the same borrowed entry and retain the admitted
///   model. The source's comma-separated codes must match the existing ordered language payloads.
/// State: [re2c-fixture-files]
/// Concurrency: none
#[test]
fn parse_all_languages_fixtures() {
    let entries = load_fixture("header_languages");
    for (i, entry) in entries.iter().enumerate() {
        assert!(
            entry.starts_with("@Languages:\t"),
            "fixture retains its declared prefix"
        );
        let Some(talkbank_model::Header::Languages { codes: tier }) = Re2cParser
            .parse_header(entry, 0, &talkbank_model::NullErrorSink)
            .into_option()
        else {
            panic!("fixture header parses as @Languages: {entry}");
        };
        assert!(!tier.as_slice().is_empty());
        if i < 5 {
            assert_yaml_snapshot!(format!("languages_{i}"), tier);
        }
    }
}

/// Guards: Language fragments reject empty and malformed separators with located errors.
/// Kind: boundary
/// Not a type: `FixtureEntries` privately admits a nonempty population and terminates every logical
///   entry once. Parsing and snapshots consume the same borrowed entry and retain the admitted
///   model. Seven E507/E316 examples and three newline encodings independently specify acceptance
///   and exact retained codes.
/// State: reads the `spec/rules/E507/` and `spec/rules/E316/` examples through
///   `repo_paths::spec_example`, read-only; parsers and collectors are local.
/// Concurrency: none
#[test]
fn language_fragment_rejects_authored_failures_without_empty_success() {
    use talkbank_model::{ErrorCollector, ParseOutcome};
    enum Expected {
        Parsed(&'static [&'static str]),
        Rejected,
    }
    let example = talkbank_parser_tests::repo_paths::spec_example;
    for (title, chat, expected) in [
        (
            "one language",
            example("rules/E507/one-language.cha"),
            Expected::Parsed(&["eng"]),
        ),
        (
            "two languages",
            example("rules/E507/two-languages.cha"),
            Expected::Parsed(&["eng", "spa"]),
        ),
        (
            "tab and nothing",
            example("rules/E507/tab-and-nothing.cha"),
            Expected::Rejected,
        ),
        (
            "spaces only",
            example("rules/E507/spaces-only.cha"),
            Expected::Rejected,
        ),
        (
            "tab only",
            example("rules/E507/tab-only.cha"),
            Expected::Rejected,
        ),
        (
            "semicolon for a comma",
            example("rules/E316/replace-a-language-list-comma-with-a-semicolon.cha"),
            Expected::Rejected,
        ),
        (
            "doubled comma",
            example("rules/E316/duplicate-a-language-list-comma.cha"),
            Expected::Rejected,
        ),
    ] {
        let body = chat
            .lines()
            .find_map(|line| line.strip_prefix("@Languages:\t"))
            .expect("header body");
        for ending in ["\n", "\r\n", "\r"] {
            let source = format!("@Languages:\t{body}{ending}");
            let errors = ErrorCollector::new();
            let outcome = Re2cParser
                .parse_header(&source, 0, &errors)
                .and_then(|header| {
                    let talkbank_model::Header::Languages { codes } = header else {
                        return ParseOutcome::Rejected;
                    };
                    ParseOutcome::Parsed(codes)
                });
            match &expected {
                Expected::Parsed(expected) => {
                    let ParseOutcome::Parsed(codes) = outcome else {
                        panic!("{title}: rejected");
                    };
                    let actual: Vec<_> =
                        codes.as_slice().iter().map(|code| code.as_str()).collect();
                    assert_eq!(&actual, expected, "{title}");
                    assert!(!errors.has_errors(), "{title}");
                }
                Expected::Rejected => {
                    assert!(
                        matches!(outcome, ParseOutcome::Rejected),
                        "{title}: fabricated success"
                    );
                    let errors = errors.into_vec();
                    assert!(errors.iter().any(|e| e.is_error()), "{title}");
                    assert!(
                        errors.iter().all(|e| e.location.span().is_some()),
                        "{title}: unlocated diagnostic"
                    );
                }
            }
        }
    }
}

// ═══════════════════════════════════════════════════════════════
// @Participants header parsing from fixtures
// ═══════════════════════════════════════════════════════════════

/// Guards: every admitted fixture produces participant entries and the first five retain their committed snapshots.
/// Kind: transcript
/// Not a type: fixture admission proves nonempty input while the native grammar must still preserve the actual authored entries and roles.
/// State: one runtime fixture-file read and five committed snapshot expectations, with local parsed outcomes.
/// Concurrency: none, the fixture population is read only and each parser result is locally owned.
/// Guards: Every participant fixture retains entries and sampled snapshots.
/// Kind: transcript
/// Not a type: `FixtureEntries` privately admits a nonempty population and terminates every logical
///   entry once. Parsing and snapshots consume the same borrowed entry and retain the admitted
///   model. The role-bearing source words must survive participant admission and the first five
///   reviewed models.
/// State: [re2c-fixture-files]
/// Concurrency: none
#[test]
fn parse_all_participants_fixtures() {
    let entries = load_fixture("header_participants");
    for (i, entry) in entries.iter().enumerate() {
        let body = entry
            .strip_prefix("@Participants:\t")
            .expect("fixture retains its declared prefix");
        let Some(talkbank_model::Header::Participants { entries: result }) = Re2cParser
            .parse_header(entry, 0, &talkbank_model::NullErrorSink)
            .into_option()
        else {
            panic!("fixture header parses as @Participants: {body}");
        };
        assert!(
            !result.is_empty(),
            "empty participants for: {}",
            body.chars().take(40).collect::<String>()
        );
        if i < 5 {
            assert_yaml_snapshot!(format!("participants_{i}"), result);
        }
    }
    eprintln!(
        "  @Participants: {}/{} parsed",
        entries.entry_count(),
        entries.entry_count()
    );
}

// ═══════════════════════════════════════════════════════════════
// Full file parsing from fixtures
// ═══════════════════════════════════════════════════════════════

// ═══════════════════════════════════════════════════════════════
// Conversion to talkbank-model types
// ═══════════════════════════════════════════════════════════════

/// Guards: MOR parsing produces shared POS, lemma and features directly.
/// Kind: contract
/// Not a type: FixtureEntries privately admits a nonempty population and terminates every logical
///   entry once. Parsing and snapshots consume the same borrowed entry and retain the admitted
///   model. The pro/I, v/want and n/cookie-PL source independently specifies three items and the
///   noun feature count.
/// State: [talkbank-parser-re2c-parser-fixtures-state]
/// Concurrency: none
#[test]
#[cfg(feature = "trait_tests")]
fn parse_mor_directly_to_model() {
    let input = "pro|I v|want n|cookie-PL .\n";
    let model_tier = Re2cParser
        .parse_mor_tier(input, 0, &talkbank_model::NullErrorSink)
        .into_option()
        .expect("admitted morphology");
    assert_eq!(model_tier.items().len(), 3);

    // Verify first item: pro|I
    let first = &model_tier.items()[0];
    assert_eq!(first.main.pos.as_str(), "pro");
    assert_eq!(first.main.lemma.as_str(), "I");
    assert!(first.main.features.is_empty());

    // Verify third item: n|cookie-PL
    let third = &model_tier.items()[2];
    assert_eq!(third.main.pos.as_str(), "n");
    assert_eq!(third.main.lemma.as_str(), "cookie");
    assert_eq!(third.main.features.len(), 1);
}

/// Guards: MOR clitic parsing preserves its shared host and attached analysis.
/// Kind: contract
/// Not a type: FixtureEntries privately admits a nonempty population and terminates every logical
///   entry once. Parsing and snapshots consume the same borrowed entry and retain the admitted
///   model. The pron/it and aux/be source specifies one host, one postclitic and four clitic
///   features.
/// State: [talkbank-parser-re2c-parser-fixtures-state]
/// Concurrency: none
#[test]
#[cfg(feature = "trait_tests")]
fn parse_mor_with_clitic_directly_to_model() {
    let input = "pron|it~aux|be-Fin-Ind-Pres-S3 .\n";
    let model_tier = Re2cParser
        .parse_mor_tier(input, 0, &talkbank_model::NullErrorSink)
        .into_option()
        .expect("admitted clitic morphology");

    assert_eq!(model_tier.items().len(), 1);
    let item = &model_tier.items()[0];
    assert_eq!(item.main.pos.as_str(), "pron");
    assert_eq!(item.main.lemma.as_str(), "it");
    assert_eq!(item.post_clitics.len(), 1);
    assert_eq!(item.post_clitics[0].pos.as_str(), "aux");
    assert_eq!(item.post_clitics[0].lemma.as_str(), "be");
    assert_eq!(item.post_clitics[0].features.len(), 4);
}

// ═══════════════════════════════════════════════════════════════
// Single-item parsers
// ═══════════════════════════════════════════════════════════════

/// Guards: Single MOR admission retains POS, lemma and ordered features.
/// Kind: boundary
/// Not a type: `FixtureEntries` privately admits a nonempty population and terminates every logical
///   entry once. Parsing and snapshots consume the same borrowed entry and retain the admitted
///   model. The verb/want-Fin-Ind-Pres source fixes all three independent feature strings.
/// State: [talkbank-parser-re2c-parser-fixtures-state]
/// Concurrency: none
#[test]
fn parse_single_mor_word() {
    let w = Re2cParser
        .parse_mor_word("verb|want-Fin-Ind-Pres", 0, &talkbank_model::NullErrorSink)
        .into_option()
        .unwrap();
    assert_eq!(w.pos.as_str(), "verb");
    assert_eq!(w.lemma.as_str(), "want");
    assert_eq!(
        w.features,
        talkbank_model::MorFeatures::from_written(["Fin", "Ind", "Pres"]).unwrap()
    );
}

/// Guards: Single GRA admission retains exact numeric references and label.
/// Kind: boundary
/// Not a type: `FixtureEntries` privately admits a nonempty population and terminates every logical
///   entry once. Parsing and snapshots consume the same borrowed entry and retain the admitted
///   model. The 1/2/SUBJ source fixes index one, head two and SUBJ.
/// State: [talkbank-parser-re2c-parser-fixtures-state]
/// Concurrency: none
#[test]
fn parse_single_gra_relation() {
    let r = Re2cParser
        .parse_gra_relation("1|2|SUBJ", 0, &talkbank_model::NullErrorSink)
        .into_option()
        .unwrap();
    assert_eq!(r.index().get(), 1);
    assert_eq!(r.head().as_raw(), 2);
    assert_eq!(r.relation().as_str(), "SUBJ");
}

// ═══════════════════════════════════════════════════════════════
// %pho tier parsing from fixtures
// ═══════════════════════════════════════════════════════════════

/// Guards: Every PHO fixture retains items and sampled snapshots.
/// Kind: transcript
/// Not a type: `FixtureEntries` privately admits a nonempty population and terminates every logical
///   entry once. Parsing and snapshots consume the same borrowed entry and retain the admitted
///   model. The authored mod/pho source spellings must preserve their existing phonological model
///   payloads.
/// State: [re2c-fixture-files]
/// Concurrency: none
#[test]
fn parse_all_pho_fixtures() {
    let entries = load_fixture("tier_pho");
    for (i, entry) in entries.iter().enumerate() {
        let input = entry
            .strip_prefix("%pho:\t")
            .or_else(|| entry.strip_prefix("%mod:\t"))
            .expect("phonology fixture prefix");
        let tier = Re2cParser
            .parse_pho_tier(input, 0, &talkbank_model::NullErrorSink)
            .into_option()
            .expect("phonology fixture parses");
        assert!(!tier.items.is_empty());
        if i < 5 {
            assert_yaml_snapshot!(format!("pho_parsed_{i}"), tier);
        }
    }
}

// ═══════════════════════════════════════════════════════════════
// Text tier parsing from fixtures (%com, %act, %eng, etc.)
// ═══════════════════════════════════════════════════════════════

/// Guards: Every comment fixture retains segments and sampled snapshots.
/// Kind: transcript
/// Not a type: `FixtureEntries` privately admits a nonempty population and terminates every logical
///   entry once. Parsing and snapshots consume the same borrowed entry and retain the admitted
///   model. The authored comment/media populations must match the five existing reviewed segment
///   snapshots.
/// State: [re2c-fixture-files]
/// Concurrency: none
#[test]
fn parse_all_com_fixtures() {
    let entries = load_fixture("tier_com");
    for (i, entry) in entries.iter().enumerate() {
        let input = entry
            .strip_prefix("%com:\t")
            .expect("fixture retains its declared prefix");
        let tier = Re2cParser
            .parse_act_tier(input, 0, &talkbank_model::NullErrorSink)
            .map(|tier| tier.content)
            .into_option()
            .expect("fixture body parses");
        assert!(!tier.segments.is_empty());
        if i < 5 {
            assert_yaml_snapshot!(format!("com_parsed_{i}"), tier);
        }
    }
}

/// Guards: Every action fixture retains text segments.
/// Kind: boundary
/// Not a type: `FixtureEntries` privately admits a nonempty population and terminates every logical
///   entry once. Parsing and snapshots consume the same borrowed entry and retain the admitted
///   model. The %act body bytes require real text-tier admission with no empty success.
/// State: [re2c-fixture-files]
/// Concurrency: none
#[test]
fn parse_all_act_fixtures() {
    let entries = load_fixture("tier_act");
    for entry in &entries {
        let body = entry
            .strip_prefix("%act:\t")
            .expect("fixture retains its declared prefix");
        let input = body;
        let tier = Re2cParser
            .parse_act_tier(input, 0, &talkbank_model::NullErrorSink)
            .map(|tier| tier.content)
            .into_option()
            .expect("text fixture must parse without a fabricated fallback");
        assert!(
            !tier.segments.is_empty(),
            "empty tier for: {}",
            body.chars().take(40).collect::<String>()
        );
    }
}

/// Guards: Text-tier parsing retains both textual and timing segments.
/// Kind: boundary
/// Not a type: `FixtureEntries` privately admits a nonempty population and terminates every logical
///   entry once. Parsing and snapshots consume the same borrowed entry and retain the admitted
///   model. The control-delimited `100_200` bullet between text pieces must remain a Bullet segment.
/// State: [talkbank-parser-re2c-parser-fixtures-state]
/// Concurrency: none
#[test]
fn parse_text_tier_with_bullet() {
    // Text with inline bullet
    let input = "some text \u{0015}100_200\u{0015} more text\n";
    let tier = Re2cParser
        .parse_act_tier(input, 0, &talkbank_model::NullErrorSink)
        .map(|tier| tier.content)
        .into_option()
        .expect("inline-bullet control must parse");
    assert!(
        tier.segments
            .iter()
            .any(|s| matches!(s, talkbank_model::BulletContentSegment::Text(_)))
    );
    assert!(
        tier.segments
            .iter()
            .any(|s| matches!(s, talkbank_model::BulletContentSegment::Bullet(_)))
    );
}

// ═══════════════════════════════════════════════════════════════
// Conversion to talkbank-model types
// ═══════════════════════════════════════════════════════════════

// ═══════════════════════════════════════════════════════════════
// Remaining tier parsing from fixtures
// ═══════════════════════════════════════════════════════════════

/// Guards: Every English translation fixture retains segments.
/// Kind: boundary
/// Not a type: `FixtureEntries` privately admits a nonempty population and terminates every logical
///   entry once. Parsing and snapshots consume the same borrowed entry and retain the admitted
///   model. The %eng body bytes must survive the generic text-tier boundary.
/// State: [re2c-fixture-files]
/// Concurrency: none
#[test]
fn parse_all_eng_fixtures() {
    let entries = load_fixture("tier_eng");
    for entry in &entries {
        let body = entry
            .strip_prefix("%eng:\t")
            .expect("fixture retains its declared prefix");
        let input = body;
        let tier = Re2cParser
            .parse_act_tier(input, 0, &talkbank_model::NullErrorSink)
            .map(|tier| tier.content)
            .into_option()
            .expect("text fixture must parse without a fabricated fallback");
        assert!(
            !tier.segments.is_empty(),
            "empty for: {}",
            body.chars().take(40).collect::<String>()
        );
    }
}

/// Guards: Every entry of each of the seven listed plain text-tier fixtures parses as nonempty
///   text-tier content without a fabricated fallback.
/// Kind: transcript
/// Not a type: `FixtureEntries` admits each nonempty population, but whether the native text-tier
///   grammar accepts the authored bytes is decided by the parser at run time. One row per text
///   tier label with a fixture; the label also names the fixture and its prefix.
/// State: [re2c-fixture-files]
/// Concurrency: none
#[test]
fn every_text_tier_fixture_parses() {
    for label in ["add", "err", "gpx", "int", "ort", "sit", "spa"] {
        let prefix = format!("%{label}:\t");
        for entry in &load_fixture(&format!("tier_{label}")) {
            let input = entry
                .strip_prefix(prefix.as_str())
                .unwrap_or_else(|| panic!("tier_{label} entry keeps its {prefix:?} prefix"));
            let tier = Re2cParser
                .parse_act_tier(input, 0, &talkbank_model::NullErrorSink)
                .map(|tier| tier.content)
                .into_option()
                .unwrap_or_else(|| panic!("tier_{label} entry must parse: {input:?}"));
            assert!(!tier.segments.is_empty(), "tier_{label}: {input:?}");
        }
    }
}

// ═══════════════════════════════════════════════════════════════
// Conversion to talkbank-model types
// ═══════════════════════════════════════════════════════════════

/// Guards: GRA parsing retains shared dependency fields without conversion errors.
/// Kind: contract
/// Not a type: FixtureEntries privately admits a nonempty population and terminates every logical
///   entry once. Parsing and snapshots consume the same borrowed entry and retain the admitted
///   model. The three authored SUBJ/ROOT/OBJ relations specify cardinality and numeric heads.
/// State: [talkbank-parser-re2c-parser-fixtures-state]
/// Concurrency: none
#[test]
#[cfg(feature = "trait_tests")]
fn convert_gra_to_model() {
    let input = "1|2|SUBJ 2|0|ROOT 3|2|OBJ\n";
    let errors = talkbank_model::ErrorCollector::new();
    let model_tier = Re2cParser
        .parse_gra_tier(input, 0, &errors)
        .into_option()
        .expect("a well formed GRA body parses");
    assert!(errors.into_vec().is_empty());
    assert_eq!(model_tier.relations().len(), 3);
    assert_eq!(model_tier.relations()[0].index().get(), 1);
    assert_eq!(model_tier.relations()[0].head().as_raw(), 2);
    assert_eq!(model_tier.relations()[1].head().as_raw(), 0); // ROOT
}
