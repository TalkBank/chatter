//! Dependent-tier sanitization.

use talkbank_model::dependent_tier::mor::analysis::MorStem;
use talkbank_model::{BulletContent, DependentTier, RecoveryText, TextTier};

use super::REDACTED_TEXT;
use super::placeholder::{PlaceholderState, PlaceholderToken};

/// Returns `false` when the tier should be dropped entirely.
///
/// Phonological tiers leak narrow IPA which is itself a clinical
/// fingerprint in dementia / aphasia corpora. Dropping them is more
/// conservative than placeholdering.
pub(crate) fn keep_dependent_tier(tier: &DependentTier) -> bool {
    !matches!(
        tier,
        DependentTier::Pho(_)
            | DependentTier::Mod(_)
            | DependentTier::Sin(_)
            | DependentTier::Modsyl(_)
            | DependentTier::Phosyl(_)
            | DependentTier::Phoaln(_)
            | DependentTier::UnparsedPho(_)
            | DependentTier::UnparsedMod(_)
            | DependentTier::UnparsedSin(_)
            | DependentTier::UnparsedWor(_)
            | DependentTier::UnparsedModsyl(_)
            | DependentTier::UnparsedPhosyl(_)
            | DependentTier::UnparsedPhoaln(_)
            | DependentTier::Phoint(_)
            | DependentTier::UnreadableText(_)
            | DependentTier::UnparsedPhoint(_)
    )
}

/// Sanitizes a dependent tier in place. Caller filters out tiers that
/// [`keep_dependent_tier`] returns `false` for.
///
/// `%act` and `%cod` carry the same bullet payload as `%com`, and until
/// 2026-09-08 passed through untouched under a comment deferring their
/// redaction; an action line is free text about the participant, so they
/// take the placeholder like every other free-text tier. `%wor` lists the
/// utterance's own words beside their timings and passed through untouched
/// too, which re-exposed every word the main tier had just hidden; it is
/// rewritten by [`super::wor::WorRedaction`], whose verdict is taken before the
/// main tier changes, so this function leaves it alone.
pub(crate) fn sanitize_dependent_tier(
    tier: &mut DependentTier,
    state: &mut PlaceholderState,
) -> Result<(), super::RedactError> {
    match tier {
        DependentTier::Mor(mor) => redact_mor_tier(mor, state),
        DependentTier::UnparsedMor(_) => return Err(super::RedactError::UnparsedMorphology),
        DependentTier::UnparsedGra(_) => return Err(super::RedactError::UnparsedGrammar),
        // Rewritten by the utterance's timing-target plan, after the main tier.
        DependentTier::Wor(_) => {}
        DependentTier::Act(t) => t.content = redacted_bullet(),
        DependentTier::Cod(t) => {
            *t = talkbank_model::model::CodTier::new(t.location, redacted_bullet());
        }
        DependentTier::Add(t) => t.content = redacted_bullet(),
        DependentTier::Com(t) => t.content = redacted_bullet(),
        DependentTier::Exp(t) => t.content = redacted_bullet(),
        DependentTier::Gpx(t) => t.content = redacted_bullet(),
        DependentTier::Int(t) => t.content = redacted_bullet(),
        DependentTier::Sit(t) => t.content = redacted_bullet(),
        DependentTier::Spa(t) => t.content = redacted_bullet(),
        DependentTier::Alt(t)
        | DependentTier::Coh(t)
        | DependentTier::Def(t)
        | DependentTier::Eng(t)
        | DependentTier::Err(t)
        | DependentTier::Fac(t)
        | DependentTier::Gls(t)
        | DependentTier::Ort(t)
        | DependentTier::Par(t) => redact_text_tier(t),
        DependentTier::Flo(t) => redact_flow_tier(t),
        DependentTier::UserDefined(talkbank_model::UserDefinedDependentTier {
            content, ..
        })
        | DependentTier::Unsupported(talkbank_model::UnsupportedDependentTier {
            content, ..
        }) => {
            // Only redact a tier that HAS content. An empty tier has nothing
            // to hide, and replacing its `None` with placeholder text would
            // invent content the source never had.
            if content.is_some()
                && let Ok(redacted) = RecoveryText::new(REDACTED_TEXT)
            {
                *content = Some(redacted);
            }
        }
        // Numeric / structural tiers, no lexical content.
        DependentTier::Gra(_) | DependentTier::Tim(_) => {}
        // Phonological tiers, should already be filtered by `keep_dependent_tier`.
        DependentTier::Pho(_)
        | DependentTier::Mod(_)
        | DependentTier::Sin(_)
        | DependentTier::Modsyl(_)
        | DependentTier::Phosyl(_)
        | DependentTier::Phoaln(_)
        | DependentTier::UnparsedPho(_)
        | DependentTier::UnparsedMod(_)
        | DependentTier::UnparsedSin(_)
        | DependentTier::UnparsedWor(_)
        | DependentTier::UnparsedModsyl(_)
        | DependentTier::UnparsedPhosyl(_)
        | DependentTier::UnparsedPhoaln(_)
        | DependentTier::Phoint(_)
        | DependentTier::UnreadableText(_)
        | DependentTier::UnparsedPhoint(_) => {}
    }
    Ok(())
}

fn redacted_bullet() -> BulletContent {
    BulletContent::from_text_content(super::REDACTED_BULLET_TEXT)
}

fn redact_text_tier(tier: &mut TextTier) {
    // Only redact content that EXISTS. A tier declaring nothing has nothing to
    // hide, and writing the placeholder into it would invent text the file
    // never contained, which is the opposite of what redaction is for. The
    // compiler raised this the moment an empty tier became representable; no
    // test covered it, because until then the state could not be built.
    if tier.content.is_some()
        && let Ok(redacted) = RecoveryText::new(REDACTED_TEXT)
    {
        tier.content = Some(redacted);
    }
}

/// `%flo` is the utterance in flowing form and keeps its terminator (E305)
/// and its media bullet, so the placeholder keeps the tier's own final
/// terminator and bullet, as [`talkbank_model::FlowReading`] reads them. A
/// tier ending in no terminator stays without one, as it was.
fn redact_flow_tier(tier: &mut TextTier) {
    let Some(reading) = talkbank_model::FlowReading::of(tier.as_str()) else {
        return;
    };
    let mut text = REDACTED_TEXT.to_owned();
    if let Some(terminator) = reading.terminator() {
        text.push(' ');
        text.push_str(&terminator.to_string());
    }
    if let Some(timing) = reading.timing() {
        text.push(' ');
        text.push_str(timing);
    }
    if let Ok(redacted) = RecoveryText::new(text) {
        tier.content = Some(redacted);
    }
}

fn redact_mor_tier(mor: &mut talkbank_model::MorTier, state: &mut PlaceholderState) {
    for item in mor.items_mut().iter_mut() {
        replace_lemma(&mut item.main, state);
        for clitic in item.post_clitics.iter_mut() {
            replace_lemma(clitic, state);
        }
    }
}

/// Replace a lemma with the next placeholder. The placeholder is spelled in
/// ASCII lowercase letters, which every stem admits, so nothing can refuse it.
fn replace_lemma(
    word: &mut talkbank_model::dependent_tier::mor::word::MorWord,
    state: &mut PlaceholderState,
) {
    word.lemma = MorStem::from(PlaceholderToken::lemma(state.next()).into_letters());
}
