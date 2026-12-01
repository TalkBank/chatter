//! Tests for this subsystem.
//!

use crate::error::ErrorCollector;
use crate::model::{UtteranceContent, WordCategory, WordContent};
use crate::parser::TreeSitterParser;
use crate::validation::{Validate, ValidationContext};

/// Parses chat file or err.
///
/// Fixtures here are hand-crafted and expected to be clean, so a
/// [`crate::ParseProduct::Built`] carrying an error-severity diagnostic
/// is treated as a failure, matching the pre-`ParseProduct` strict
/// contract, rather than silently accepting a recovered model.
fn parse_chat_file_or_err(input: &str) -> Result<crate::model::LenientChatFile, String> {
    let parser =
        TreeSitterParser::new().map_err(|err| format!("Failed to create parser: {err}"))?;
    match parser.parse_chat_file(input) {
        crate::ParseProduct::Built { file, diagnostics } => {
            if diagnostics.iter().any(|d| d.is_error()) {
                Err(format!("Failed to parse chat file: {diagnostics:?}"))
            } else {
                Ok(file)
            }
        }
        crate::ParseProduct::Unbuildable { diagnostics } => {
            Err(format!("Failed to parse chat file: {diagnostics:?}"))
        }
    }
}

/// `@Languages: cat, spa` produces `an admitted [cat, spa] declaration`
/// in declaration order.
/// Guards: A bilingual header preserves admitted declaration order.
/// Kind: contract
/// Not a type: Document lowering retains source-bound recovery and joined header observations
///   before exposing model values. Actual cat-comma-spa document bytes must produce exactly cat
///   then spa language codes.
/// State: [tree-sitter-owned-memory]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn cat_spa_header_parses_to_two_declared_languages() -> Result<(), String> {
    let input = "@UTF8\n\
                 @Begin\n\
                 @Languages:\tcat, spa\n\
                 @Participants:\tPAR Participant\n\
                 @ID:\tcat|test|PAR||male|||Participant|||\n\
                 *PAR:\thello .\n\
                 @End";
    let chat_file = parse_chat_file_or_err(input)?;

    let langs: Vec<&str> = chat_file
        .language_declaration()
        .expect("admitted declaration")
        .iter()
        .map(|c| c.as_str())
        .collect();

    assert_eq!(langs, vec!["cat", "spa"]);
    Ok(())
}

/// Tests shortening at word start.
/// Guards: Initial shortening lowers into one word with distinct shortening and text leaves.
/// Kind: contract
/// Not a type: Document lowering retains source-bound recovery and joined header observations
///   before exposing model values. The parenthesized-th-at source must retain raw syntax clean that
///   and the exact two content leaves.
/// State: [tree-sitter-owned-memory]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn test_shortening_at_word_start() -> Result<(), String> {
    let input = "@UTF8\n@Begin\n*CHI:\t(th)at .\n@End";
    let result = parse_chat_file_or_err(input)?;

    let utterance = result
        .utterances()
        .next()
        .ok_or_else(|| "Expected an utterance".to_string())?;
    let main_tier = &utterance.main;

    // Should be parsed as ONE word "(th)at", not two words "(th)" and "at"
    assert_eq!(main_tier.content.content.len(), 1);

    let UtteranceContent::Word(word) = &main_tier.content.content[0] else {
        return Err(format!(
            "Expected Word, got {:?}",
            main_tier.content.content[0]
        ));
    };

    // Verify the word structure
    assert_eq!(word.raw_text(), "(th)at", "Raw text should be '(th)at'");
    assert_eq!(word.cleaned_text(), "that", "Cleaned text should be 'that'");

    // Verify content structure: the shortening holding "th", then "at".
    let [
        WordContent::Shortening(shortening),
        WordContent::Text(spoken),
    ] = word.content()
    else {
        return Err(format!("Expected (th) then at, got {:?}", word.content()));
    };
    let [talkbank_model::ShorteningItem::Text(omitted)] = shortening.body() else {
        return Err(format!("Expected the body th, got {:?}", shortening.body()));
    };
    assert_eq!(omitted.as_ref(), "th", "the shortening holds 'th'");
    assert_eq!(spoken.as_ref(), "at", "the text after it is 'at'");

    Ok(())
}

/// Tests ca mode parenthetical becomes ca omission.
/// Guards: Explicit CA options turn parenthetical text into CA omission content.
/// Kind: contract
/// Not a type: Document lowering retains source-bound recovery and joined header observations
///   before exposing model values. The CA document containing parenthesized-word must retain
///   CAOmission plain inner text and roundtrip syntax.
/// State: [tree-sitter-owned-memory]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn test_ca_mode_parenthetical_becomes_ca_omission() -> Result<(), String> {
    let input = "@UTF8\n@Begin\n@Options:\tCA\n*CHI:\t(word) .\n@End";
    let result = parse_chat_file_or_err(input)?;

    let utterance = result
        .utterances()
        .next()
        .ok_or_else(|| "Expected an utterance".to_string())?;
    let main_tier = &utterance.main;

    let UtteranceContent::Word(word) = &main_tier.content.content[0] else {
        return Err(format!(
            "Expected Word, got {:?}",
            main_tier.content.content[0]
        ));
    };

    assert!(
        matches!(word.category(), Some(&WordCategory::CAOmission)),
        "Expected CAOmission category for parenthetical in CA mode"
    );
    assert_eq!(
        word.content().len(),
        1,
        "CA omission should have text-only content"
    );

    if let WordContent::Text(text) = &word.content()[0] {
        assert_eq!(text.as_ref(), "word", "Inner text should be plain text");
    } else {
        return Err(format!(
            "Expected Text content, got {:?}",
            word.content()[0]
        ));
    }

    assert_eq!(
        word.to_chat(),
        "(word)",
        "CA omission should roundtrip to '(word)'"
    );

    Ok(())
}

// Deleted: test_ca_mode_parenthetical_with_overlap_becomes_ca_omission
// Deleted: test_low_pitch_delimiter_not_swallowed_into_underlined_text
// Both depended on Chumsky direct parser CA delimiter handling (removed fa9623b).
// CA delimiter recognition from word_segment text needs reimplementation in the
// CST-based word parser when CA support is prioritized.

/// Tests shortening in middle.
/// Guards: Internal shortening remains inside one lexical word.
/// Kind: contract
/// Not a type: Document lowering retains source-bound recovery and joined header observations
///   before exposing model values. The an-parenthesized-d source must preserve raw syntax and clean
///   to and without splitting words.
/// State: [tree-sitter-owned-memory]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn test_shortening_in_middle() -> Result<(), String> {
    let input = "@UTF8\n@Begin\n*CHI:\tan(d) .\n@End";
    let result = parse_chat_file_or_err(input)?;

    let utterance = result
        .utterances()
        .next()
        .ok_or_else(|| "Expected an utterance".to_string())?;
    let main_tier = &utterance.main;

    assert_eq!(
        main_tier.content.content.len(),
        1,
        "GRAMMAR BUG: Should have exactly 1 word 'an(d)', not multiple words"
    );

    let UtteranceContent::Word(word) = &main_tier.content.content[0] else {
        return Err(format!(
            "Expected Word, got {:?}",
            main_tier.content.content[0]
        ));
    };

    assert_eq!(word.raw_text(), "an(d)", "Raw text should be 'an(d)'");
    assert_eq!(word.cleaned_text(), "and", "Cleaned text should be 'and'");

    Ok(())
}

/// Tests prosodic marker followed by text.
/// Guards: Lengthening between lexical segments preserves one word and written syntax.
/// Kind: contract
/// Not a type: Document lowering retains source-bound recovery and joined header observations
///   before exposing model values. The m-colon-hm source must retain its one-word structure and
///   exact serialized prosodic marker.
/// State: [tree-sitter-owned-memory]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn test_prosodic_marker_followed_by_text() -> Result<(), String> {
    let input = "@UTF8\n@Begin\n*CHI:\tm:hm .\n@End";
    let result = parse_chat_file_or_err(input)?;

    let utterance = result
        .utterances()
        .next()
        .ok_or_else(|| "Expected an utterance".to_string())?;
    let main_tier = &utterance.main;

    assert_eq!(
        main_tier.content.content.len(),
        1,
        "GRAMMAR BUG: Should have exactly 1 word 'm:hm', not multiple words"
    );

    let UtteranceContent::Word(word) = &main_tier.content.content[0] else {
        return Err(format!(
            "Expected Word, got {:?}",
            main_tier.content.content[0]
        ));
    };

    assert_eq!(word.raw_text(), "m:hm", "Raw text should be 'm:hm'");

    // Verify roundtrip: serialization should preserve the prosodic marker
    let serialized = word.to_chat();
    assert_eq!(serialized, "m:hm", "Serialized form should preserve 'm:hm'");

    Ok(())
}

/// A document whose main tier parses cleanly but whose `%mor` tier is
/// malformed (an empty POS field) still builds a [`crate::ParseProduct::Built`]
/// model, carrying the diagnostic rather than losing the model. This is
/// invariant 1 of the span-splicing engine design: a parse that produces
/// diagnostics but is still buildable must return `Built`, never
/// `Unbuildable`, so a healthy region of a document can survive an
/// unhealthy one in the same file.
/// Guards: Malformed MOR preserves a built document carrying real findings.
/// Kind: contract
/// Not a type: Document lowering retains source-bound recovery and joined header observations
///   before exposing model values. An empty POS in the dependent tier must retain healthy main
///   content through the Built outcome.
/// State: [tree-sitter-owned-memory]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn built_with_diagnostics_is_not_unbuildable() -> Result<(), String> {
    let input = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n\
@ID:\teng|test|CHI||female|||Target_Child|||\n*CHI:\thello world .\n\
%mor:\t|hello n|world .\n@End\n";
    let parser =
        TreeSitterParser::new().map_err(|err| format!("Failed to create parser: {err}"))?;

    match parser.parse_chat_file(input) {
        crate::ParseProduct::Built { diagnostics, .. } => {
            assert!(
                !diagnostics.is_empty(),
                "expected the malformed %mor tier to produce a diagnostic"
            );
            Ok(())
        }
        crate::ParseProduct::Unbuildable { diagnostics } => Err(format!(
            "expected Built (model survives a malformed %mor tier), got Unbuildable: {diagnostics:?}"
        )),
    }
}

/// Tests validation error has proper span.
/// Guards: Missing-terminator validation names exactly the actual source-bound main tier.
/// Kind: contract
/// Not a type: Document lowering retains source-bound recovery and joined header observations
///   before exposing model values. The hello-world document must yield one typed MissingTerminator
///   finding covering the same projected tier bytes.
/// State: [tree-sitter-owned-memory]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn test_validation_error_has_proper_span() -> Result<(), String> {
    let content = "@UTF8\n@Begin\n*CHI:\thello world\n@End\n";
    let chat_file = parse_chat_file_or_err(content)?;

    // Get the first main tier (missing terminator)
    let utterance = chat_file
        .utterances()
        .next()
        .ok_or_else(|| "Expected an utterance".to_string())?;
    let main_tier = &utterance.main;

    // Validate it
    let ctx = ValidationContext::default();
    let error_sink = ErrorCollector::new();
    main_tier.validate(&ctx, &error_sink);
    let errors = error_sink.into_vec();

    let main_span = main_tier.location.span().expect("located main tier");
    assert_eq!(
        content[main_span.start()..main_span.end()].trim_end_matches(['\r', '\n']),
        "*CHI:\thello world"
    );
    let missing = errors
        .iter()
        .filter(|error| error.code == crate::error::ErrorCode::MissingTerminator)
        .collect::<Vec<_>>();
    assert_eq!(
        missing.len(),
        1,
        "one missing-terminator diagnostic: {errors:?}"
    );
    assert_eq!(missing[0].location.span(), Some(main_span));

    Ok(())
}

/// Guards: Malformed file-level MOR and GRA remain explicit source-preserving recovery.
/// Kind: contract
/// Not a type: Document lowering retains source-bound recovery and joined header observations
///   before exposing model values. Canonical E601 bytes and continued-body variants must survive
///   decided and after-header plans with tainted alignment evidence.
/// State: [tree-sitter-owned-memory]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn file_level_tier_recovery_survives_both_lowering_phases() {
    use super::plan_decision::PlanEntry;
    use super::tier_plan::RetainAll;
    use crate::model::{DependentTier, WriteChat};
    let source = include_str!("../../../../../../spec/rules/E601/malformed-mor.cha");
    let parser = TreeSitterParser::new().unwrap();
    for prefix in ["%mor:", "%gra:"] {
        for body in ["|||", "|||\n\t|||"] {
            let source = source.replace("%mor:\t|||", &format!("{prefix}\t{body}"));
            for plan in [
                PlanEntry::decided(RetainAll),
                PlanEntry::AfterHeaders(Box::new(|_| RetainAll)),
            ] {
                let errors = ErrorCollector::new();
                let (file, producer) =
                    parser.parse_chat_file_bound_with_removal(&source, &errors, plan);
                assert!(producer.is_some());
                assert!(errors.has_errors());
                let utterance = file
                    .utterances()
                    .next()
                    .unwrap_or_else(|| panic!("source={source:?}, errors={:?}", errors.into_vec()));
                assert!(matches!(
                    utterance.dependent_tiers[0].tier,
                    DependentTier::UnparsedMor(_) | DependentTier::UnparsedGra(_)
                ));
                // The recovered tier keeps its text: its own writer
                // renders the source body.
                assert!(
                    utterance.dependent_tiers[0]
                        .tier
                        .to_chat_string()
                        .contains(&format!("{prefix}\t{body}"))
                );
                assert!(!utterance.parse_health().can_align_main_to_mor());
            }
        }
    }
}

/// Guards: Removing a concrete word timing tier preserves adjacent malformed morphology.
/// Kind: transcript
/// Not a type: The producer routes concrete tiers and admits native recovery by source
/// adjacency. E601_5 makes Tree-sitter put the MOR fault outside the utterance
/// node, immediately after the WOR tier, in both lowering routes.
/// State: [tree-sitter-owned-memory]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn word_timing_removal_retains_adjacent_morphology_recovery() {
    use super::plan_decision::PlanEntry;
    use super::replacement::ReplacementTiers;
    use super::tier_plan::TierRemoval;
    use crate::model::{DependentTier, WriteChat};

    let source = include_str!("../../../../../../spec/rules/E601/malformed-mor-after-wor.cha");
    let parser = TreeSitterParser::new().unwrap();
    let remove_wor = || TierRemoval::from_selection(Some(ReplacementTiers::WordTiming));
    for plan in [
        PlanEntry::decided(remove_wor()),
        PlanEntry::AfterHeaders(Box::new(|_| remove_wor())),
    ] {
        let errors = ErrorCollector::new();
        let (file, producer) = parser.parse_chat_file_bound_with_removal(source, &errors, plan);
        let (_, receipt) = producer.expect("completed source traversal");
        let [removed] = receipt.removed() else {
            panic!("expected one removed word timing tier");
        };
        let span = removed.span();
        assert_eq!(
            source[span.start()..span.end()].trim_end(),
            "%wor:\thello ."
        );
        let utterance = file.utterances().next().expect("retained utterance");
        assert!(
            matches!(
                utterance.dependent_tiers.as_slice(),
                [entry] if matches!(&entry.tier, DependentTier::UnparsedMor(_))
                    && entry.tier.to_chat_string().trim_end() == "%mor:\t|||"
            ),
            "{utterance:?}"
        );
        assert!(errors.has_errors());
        assert!(!utterance.parse_health().can_align_main_to_mor());
    }
}

/// Guards: Orphan morphology recovery never attaches across an intervening header.
/// Kind: contract
/// Not a type: Document lowering retains source-bound recovery and joined header observations
///   before exposing model values. Three source transformations must retain diagnostics and exclude
///   unattached MOR under both consuming plan phases.
/// State: [tree-sitter-owned-memory]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn file_level_mor_recovery_does_not_attach_across_a_header_or_without_an_utterance() {
    use super::plan_decision::PlanEntry;
    use super::tier_plan::RetainAll;
    use crate::model::DependentTier;
    let source = include_str!("../../../../../../spec/rules/E601/malformed-mor.cha");
    let parser = TreeSitterParser::new().unwrap();
    for input in [
        source.replace("%mor:", "@Comment:\tintervening\n%mor:"),
        source.replace("*CHI:\thello .\n", ""),
        source.replace("%mor:\t|||", "%mor:\t|||\n%mor:\t|||"),
    ] {
        for plan in [
            PlanEntry::decided(RetainAll),
            PlanEntry::AfterHeaders(Box::new(|_| RetainAll)),
        ] {
            let errors = ErrorCollector::new();
            let (file, _) = parser.parse_chat_file_bound_with_removal(&input, &errors, plan);
            assert!(errors.has_errors());
            assert!(file.utterances().all(|utterance| {
                utterance
                    .dependent_tiers
                    .iter()
                    .all(|entry| !matches!(entry.tier, DependentTier::UnparsedMor(_)))
            }));
        }
    }
}
