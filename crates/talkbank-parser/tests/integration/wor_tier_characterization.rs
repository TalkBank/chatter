//! Source contracts for word-tier language, timing and lexical item lowering.
//!
//! Native parsing preserves the association between each word and its following
//! timing bullet, its optional language code and its terminator. The grammar
//! permits an empty `%wor` body. It attaches an empty tier without findings.

use crate::common::SourceObservation;
use talkbank_model::LenientChatFile;
use talkbank_model::model::dependent_tier::{WorItem, WorTier};
use talkbank_model::model::{DependentTier, Terminator};

/// A VALID `%wor` line exercising every field arm at once:
/// - an optional `langcode` (`[- eng]`),
/// - MULTIPLE word items (`one`, `two`, `three`),
/// - a timing `bullet` after `one` and after `three` (exercises the word/bullet
///   PAIRING, and `two` having NO following bullet),
/// - a `comma` marker separator,
/// - a `period` terminator (the previously-unconsumed `child_2` terminator slot).
const VALID_WOR: &str = "@UTF8\n@Begin\n@Languages:\teng\n*CHI:\tone two three .\n%wor:\t[- eng] one \u{0015}0_120\u{0015} two , three \u{0015}120_260\u{0015} .\n@End\n";

/// A `%wor:` line with an EMPTY body (tab then newline, no items). The
/// `wor_tier_body` grammar rule is `optional(langcode) repeat(item) optional(term)
/// newline`, so a body of just a newline is a VALID (empty) `wor_tier_body`: the
/// tier node is error-free, `parse_wor_tier` IS called, and it attaches an empty
/// `WorTier` (no langcode, no items, no terminator). This is the reachable
/// empty-tier partial the migration must preserve byte-identically.
const EMPTY_BODY_WOR: &str = "@UTF8\n@Begin\n*CHI:\thi .\n%wor:\t\n@End\n";

fn word_tier_with_body<'observed, 'source>(
    observed: &'observed SourceObservation<'source, LenientChatFile>,
) -> Result<(&'observed WorTier, &'source str), &'static str> {
    let [entry] = observed.single_utterance().dependent_tiers.as_slice() else {
        return Err("the native fixture should produce one dependent tier");
    };
    let DependentTier::Wor(tier) = &entry.tier else {
        return Err("the dependent tier should be a parsed word tier");
    };
    let span = entry
        .content_span()
        .ok_or("the tier should retain a body range")?;
    let body = observed
        .source()
        .get(span.to_range())
        .ok_or("unreadable body range")?;
    Ok((tier, body))
}

/// Guards: Word tiers retain their precise body geometry and pair original bullets to words.
/// Kind: boundary
/// Not a type: The located word tier owns both its body range and lowered items. These concrete
///   native bytes must select the entered language, attach each of two bullets to the right word,
///   retain the comma and terminator, and reproduce the full transcript.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn valid_wor_tier_parses_byte_identical_with_zero_diagnostics() -> Result<(), &'static str> {
    let observed = SourceObservation::capture(VALID_WOR);
    let (tier, body) = word_tier_with_body(&observed)?;
    assert_eq!(
        body,
        "[- eng] one \u{15}0_120\u{15} two , three \u{15}120_260\u{15} ."
    );
    assert_eq!(
        tier.language_code
            .as_ref()
            .map(talkbank_model::model::LanguageCode::as_str),
        Some("eng"),
    );
    let [
        WorItem::Word(one),
        WorItem::Word(two),
        WorItem::Separator { marker, .. },
        WorItem::Word(three),
    ] = tier.items.as_slice()
    else {
        return Err("expected three words and a comma in source order");
    };
    assert_eq!(
        [
            one.cleaned_text(),
            two.cleaned_text(),
            marker.as_str(),
            three.cleaned_text()
        ],
        ["one", "two", ",", "three"],
    );
    for (bullet, expected, bytes) in [
        (one.inline_bullet.as_ref(), (0, 120), "\u{15}0_120\u{15}"),
        (
            three.inline_bullet.as_ref(),
            (120, 260),
            "\u{15}120_260\u{15}",
        ),
    ] {
        let bullet = bullet.ok_or("missing paired timing bullet")?;
        assert_eq!((bullet.timing.start_ms, bullet.timing.end_ms), expected);
        let span = bullet.location.span().ok_or("unlocated bullet")?;
        assert_eq!(observed.source().get(span.to_range()), Some(bytes));
    }
    assert!(two.inline_bullet.is_none());
    assert!(matches!(tier.terminator, Some(Terminator::Period { .. })));
    assert!(observed.parse_diagnostics().is_empty());
    assert!(observed.model().reproduces(observed.source()));
    Ok(())
}

/// Guards: A native empty word tier attaches with an empty body range and no diagnostics.
/// Kind: boundary
/// Not a type: Word tier construction accepts empty items, but the native grammar must select
///   a real empty body between the separator and newline. The model must still retain that tier.
/// State: [native-parser-embedded-bytes]
/// Concurrency: [immutable-input-owned-models]
#[test]
fn empty_body_wor_tier_attaches_an_empty_tier_with_zero_diagnostics() -> Result<(), &'static str> {
    let observed = SourceObservation::capture(EMPTY_BODY_WOR);
    let (tier, body) = word_tier_with_body(&observed)?;
    assert_eq!(body, "");
    assert!(tier.items.is_empty());
    assert_eq!(tier.language_code, None);
    assert_eq!(tier.terminator, None);
    assert!(observed.parse_diagnostics().is_empty());
    assert!(observed.model().reproduces(observed.source()));
    Ok(())
}
