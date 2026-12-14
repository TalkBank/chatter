//! Test module for utterance in `talkbank-chat`.
//!
//! These tests document expected behavior and regressions.

use super::{parse_main_tier, parse_utterance, with_snapshot_settings};
use crate::model::{DependentTier, LinkerKind, Separator, Terminator, UtteranceContent};

/// Characterization (Task 3b): a rich VALID main tier exercising every structural
/// slot the main_tier/tier_body migration touches in one line: the speaker prefix
/// (`*CHI:`), a linker (`++`), multi-word content (`hello world`), a terminator
/// (`.`), and a postcode (`[+ trn]`). This pins the resulting `MainTier` model so
/// that driving the dispatch through `extract_main_tier` / `extract_tier_body`
/// stays byte-identical on the valid path. Passes pre- and post-migration.
/// Guards: A rich main tier preserves linker words terminator and postcode in their slots.
/// Kind: contract
/// Not a type: Source-bound generated traversal retains main-tier structure and explicit recovery
///   before model validation. Actual plus-plus hello world period and trn bytes must lower to their
///   precise structured roles.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn characterization_rich_valid_main_tier() {
    let result = parse_main_tier("*CHI:\t++ hello world . [+ trn]");
    let main_tier = result.expect("rich valid main tier should parse");

    // Speaker prefix (`* CHI :`) decodes to the speaker code.
    assert_eq!(main_tier.speaker.as_str(), "CHI");

    // The `++` linker decodes to OtherCompletion.
    assert_eq!(main_tier.content.linkers.len(), 1);
    assert_eq!(
        main_tier.content.linkers[0].kind,
        LinkerKind::OtherCompletion
    );

    // No utterance-scoped language code on this line.
    assert!(main_tier.content.language_code.is_none());

    // Two words in content order: "hello" then "world".
    assert_eq!(main_tier.content.content.len(), 2);
    assert!(matches!(
        &main_tier.content.content[0],
        UtteranceContent::Word(word) if word.raw_text() == "hello"
    ));
    assert!(matches!(
        &main_tier.content.content[1],
        UtteranceContent::Word(word) if word.raw_text() == "world"
    ));

    // Period terminator.
    assert!(matches!(
        main_tier.content.ending.terminator(),
        Some(Terminator::Period { .. })
    ));

    // One postcode `[+ trn]` -> text "trn".
    assert_eq!(main_tier.content.ending.postcodes().len(), 1);
    assert_eq!(
        main_tier.content.ending.postcodes()[0]
            .text()
            .expect("admitted postcode"),
        "trn"
    );
}

/// Per-subtype coverage (Task 3d): one fixture per terminator subtype the grammar
/// accepts, exercising the exhaustive 13-arm `TerminatorChoice` -> `Terminator`
/// typed match in the visitor-driven utterance-end decode. Each CHAT token must map
/// to its expected typed variant. If a new terminator subtype is added to the
/// grammar/model without a case here, the decode's exhaustive match makes it a
/// compile error, and this test documents the surface token for each variant.
/// Guards: Every supported terminator token selects its expected closed model variant.
/// Kind: contract
/// Not a type: Source-bound generated traversal retains main-tier structure and explicit recovery
///   before model validation. Thirteen distinct CHAT surface spellings must pass the same
///   source-bound parser and exhaustive terminator lowering.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn all_terminator_subtypes_map_to_expected_variant() {
    // (surface token, predicate selecting the expected `Terminator` variant).
    /// One case: the CHAT terminator text and the predicate the parsed
    /// terminator must satisfy.
    type TerminatorCase<'a> = (&'a str, fn(&Terminator) -> bool);
    let cases: &[TerminatorCase] = &[
        (".", |t| matches!(t, Terminator::Period { .. })),
        ("?", |t| matches!(t, Terminator::Question { .. })),
        ("!", |t| matches!(t, Terminator::Exclamation { .. })),
        ("+...", |t| matches!(t, Terminator::TrailingOff { .. })),
        ("+/.", |t| matches!(t, Terminator::Interruption { .. })),
        ("+//.", |t| matches!(t, Terminator::SelfInterruption { .. })),
        ("+/?", |t| {
            matches!(t, Terminator::InterruptedQuestion { .. })
        }),
        ("+!?", |t| matches!(t, Terminator::BrokenQuestion { .. })),
        ("+\"/.", |t| matches!(t, Terminator::QuotedNewLine { .. })),
        ("+\".", |t| {
            matches!(t, Terminator::QuotedPeriodSimple { .. })
        }),
        ("+//?", |t| {
            matches!(t, Terminator::SelfInterruptedQuestion { .. })
        }),
        ("+..?", |t| {
            matches!(t, Terminator::TrailingOffQuestion { .. })
        }),
        ("+.", |t| matches!(t, Terminator::BreakForCoding { .. })),
    ];
    let parser = crate::TreeSitterParser::new().expect("Tree-sitter language initializes");
    for (token, is_expected) in cases {
        let input = format!("*CHI:\thello {token}");
        let main_tier = crate::api::fragment_result(|errors| {
            talkbank_model::ChatParser::parse_main_tier(&parser, &input, 0, errors)
        })
        .unwrap_or_else(|e| panic!("terminator {token:?} should parse, got: {e:?}"));
        let terminator = main_tier
            .content
            .ending
            .terminator()
            .unwrap_or_else(|| panic!("terminator {token:?} should yield a terminator"));
        assert!(
            is_expected(terminator),
            "terminator {token:?} mapped to an unexpected variant: {terminator:?}"
        );
    }
}

/// Regression: isolated `parse_utterance()` must preserve attached dependent tiers.
/// Guards: Utterance fragments retain their attached morphology tier.
/// Kind: contract
/// Not a type: Source-bound generated traversal retains main-tier structure and explicit recovery
///   before model validation. The two-line I-want source must preserve the MOR payload through
///   isolated utterance extraction.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn preserves_dependent_tiers() {
    let result = parse_utterance("*CHI:\tI want .\n%mor:\tpro|I v|want .\n");
    let utterance = result.expect("expected utterance parse to succeed");

    assert_eq!(utterance.dependent_tiers.len(), 1);
    assert!(matches!(
        utterance.dependent_tiers[0].tier,
        DependentTier::Mor(_)
    ));
}

/// Regression: isolated `parse_utterance()` must preserve both main-tier and dependent-tier bullets.
/// Guards: Utterance fragments retain media on both main and coding tiers.
/// Kind: contract
/// Not a type: Source-bound generated traversal retains main-tier structure and explicit recovery
///   before model validation. Actual repeated 2041689_2042652 NAK sequences must survive two
///   distinct tier-body lowering paths.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn preserves_main_and_dependent_bullets() {
    let result = parse_utterance(
        "*CHI:\thello there . \u{15}2041689_2042652\u{15}\n%cod:\tthis is junk \u{15}2041689_2042652\u{15}\n",
    );
    let utterance = result.expect("expected utterance parse to succeed");

    assert!(utterance.main.content.bullet.is_some());
    assert_eq!(utterance.dependent_tiers.len(), 1);
    let DependentTier::Cod(tier) = &utterance.dependent_tiers[0].tier else {
        panic!(
            "expected %cod tier, got {:?}",
            utterance.dependent_tiers[0].tier
        );
    };
    assert!(
        tier.content()
            .segments
            .iter()
            .any(|segment| matches!(segment, crate::model::BulletContentSegment::Bullet(_))),
        "expected %cod bullet segment to be preserved"
    );
}

/// Guards: A missing terminator remains absent even when the input has a semicolon.
/// Kind: contract
/// Not a type: The fragment parser still has to preserve the actual word and
///   distinguish the present semicolon from the absent terminator in the source.
/// State: The native parser reads two embedded main-tier fragments.
/// Concurrency: The models are local to their cases.
#[test]
fn recovered_terminator_absence_preserves_separator() {
    use crate::model::WriteChat;
    for (source, separator) in [("*CHI:\thello", None), ("*CHI:\thello ;", Some(";"))] {
        let tier = parse_main_tier(source).expect("main tier retains recoverable content");
        assert!(tier.content.ending.is_unterminated());
        let [UtteranceContent::Word(word), tail @ ..] = tier.content.content.as_slice() else {
            panic!("expected the original word first");
        };
        assert_eq!(word.cleaned_text(), "hello");
        let actual = match tail {
            [] => None,
            [UtteranceContent::Separator(sep @ Separator::Semicolon { .. })] => {
                Some(sep.to_chat_string())
            }
            _ => panic!("expected at most a retained semicolon"),
        };
        assert_eq!(actual.as_deref(), separator);
    }
}

// ❌ ERROR CASE - Space instead of tab
/// Verifies the parser rejects a speaker line that uses a space instead of the required tab after `:`.
/// Guards: A space-separated speaker prefix preserves its native fragment outcome.
/// Kind: contract
/// Not a type: Source-bound generated traversal retains main-tier structure and explicit recovery
///   before model validation. The CHI colon space hello period bytes must retain the exact
///   checked-in recovery or diagnostic result.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn error_space_instead_of_tab() {
    let result = parse_main_tier("*CHI: hello .");

    with_snapshot_settings(|| {
        insta::assert_debug_snapshot!(
            "utterance_parsing_tests__error_space_instead_of_tab",
            result
        );
    });
}

// ❌ ERROR CASE - Empty speaker
/// Verifies an empty speaker code is reported as an error.
/// Guards: An empty speaker spelling preserves its native fragment rejection.
/// Kind: contract
/// Not a type: Source-bound generated traversal retains main-tier structure and explicit recovery
///   before model validation. The star colon tab hello bytes must retain precise missing-speaker
///   diagnostics and coordinates.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn error_empty_speaker() {
    let result = parse_main_tier("*:\thello .");

    with_snapshot_settings(|| {
        insta::assert_debug_snapshot!("utterance_parsing_tests__error_empty_speaker", result);
    });
}

// ❌ ERROR CASE - Multiple errors (CRITICAL: no fail-fast)
/// Confirms we still collect diagnostics when a line has multiple structural problems.
/// Guards: Combined separator and terminator damage preserves the complete fragment outcome.
/// Kind: contract
/// Not a type: Source-bound generated traversal retains main-tier structure and explicit recovery
///   before model validation. The CHI colon space hello source must retain native recovery without
///   losing all observed content or findings.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn error_multiple_problems() {
    // Space instead of tab + missing terminator
    let result = parse_main_tier("*CHI: hello");

    with_snapshot_settings(|| {
        insta::assert_debug_snapshot!("utterance_parsing_tests__error_multiple_problems", result);
    });
}

// ❌ ERROR CASE - Missing tab detected by tree-sitter
/// Verifies tree-sitter error recovery still yields diagnostics for missing speaker/tab separator.
/// Guards: A missing speaker delimiter preserves the exact native recovery result.
/// Kind: contract
/// Not a type: Source-bound generated traversal retains main-tier structure and explicit recovery
///   before model validation. The star CHI space hello period source must produce its recorded
///   model or diagnostic shape.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn error_missing_tab_treesitter() {
    let result = parse_main_tier("*CHI hello .");

    with_snapshot_settings(|| {
        insta::assert_debug_snapshot!(
            "utterance_parsing_tests__error_missing_tab_treesitter",
            result
        );
    });
}

// ❌ ERROR CASE - Test E305: Invalid terminator in tree-sitter parser
// ❌ ERROR CASE - Test E305: Missing terminator in tree-sitter parser
/// Regression: trailing CA arrows stay in main-tier content as separators.
/// Guards: A trailing CA level arrow remains content with absent terminator.
/// Kind: contract
/// Not a type: Source-bound generated traversal retains main-tier structure and explicit recovery
///   before model validation. Actual level-pitch arrow bytes must lower as Separator Level and
///   preserve current CA rules.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn trailing_ca_arrow_stays_separator() {
    let result = parse_main_tier("*CHI:\tlevel pitch →");
    let main_tier = result.expect("expected CA arrow main tier to parse");

    assert!(
        main_tier.content.ending.is_unterminated(),
        "trailing CA arrow must not be promoted to terminator"
    );
    assert!(matches!(
        main_tier.content.content.last(),
        Some(UtteranceContent::Separator(Separator::Level { .. }))
    ));
}

/// Regression: trailing CA no-break markers stay in main-tier content as separators.
/// Guards: A trailing CA no-break glyph remains content with absent terminator.
/// Kind: contract
/// Not a type: Source-bound generated traversal retains main-tier structure and explicit recovery
///   before model validation. Actual no-break approximation bytes must lower as Separator CaNoBreak
///   instead of gaining a terminator.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn trailing_ca_no_break_stays_separator() {
    let result = parse_main_tier("*CHI:\tno break ≈");
    let main_tier = result.expect("expected CA no-break main tier to parse");

    assert!(
        main_tier.content.ending.is_unterminated(),
        "trailing CA no-break must not be promoted to terminator"
    );
    assert!(matches!(
        main_tier.content.content.last(),
        Some(UtteranceContent::Separator(Separator::CaNoBreak { .. }))
    ));
}

/// Regression: trailing CA technical-break markers stay in main-tier content as separators.
/// Guards: A trailing CA technical-break glyph remains content with absent terminator.
/// Kind: contract
/// Not a type: Source-bound generated traversal retains main-tier structure and explicit recovery
///   before model validation. Actual technical-break triple-wave bytes must lower as Separator
///   CaTechnicalBreak with its own identity.
/// State: [tree-sitter-lowering-snapshots]
/// Concurrency: [scoped-insta-settings]
#[test]
fn trailing_ca_technical_break_stays_separator() {
    let result = parse_main_tier("*CHI:\ttechnical break ≋");
    let main_tier = result.expect("expected CA technical-break main tier to parse");

    assert!(
        main_tier.content.ending.is_unterminated(),
        "trailing CA technical-break must not be promoted to terminator"
    );
    assert!(matches!(
        main_tier.content.content.last(),
        Some(UtteranceContent::Separator(
            Separator::CaTechnicalBreak { .. }
        ))
    ));
}
