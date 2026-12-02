//! `%wor` sanitizing: decided before the main tier is rewritten, applied
//! after.
//!
//! `%wor` lists the utterance's own words beside their timing bullets, so
//! writing it out untouched re-exposes every word the main tier hides.
//! Whether a `%wor` word may take its main-tier word's placeholder is the
//! model's question, answered by its one owner of `%wor` membership and
//! pairing: [`WorMainTierProjection::bind_present_timing`] (the counts) and then
//! [`corroborate_wor_timing`] (the words), which the model says a
//! count-matched pair "must then pass" because equal counts cannot see a
//! same-count edit. Corroboration compares the two tiers' TEXT, so the
//! verdict has to be taken while both still carry it: [`WorRedaction::decide`]
//! runs before the main tier is sanitized and [`WorRedaction::apply`] after.
//! The decision keeps the exclusive borrow of the exact tier it will edit.
//!
//! [`WorMainTierProjection::bind_present_timing`]: talkbank_model::alignment::WorMainTierProjection::bind_present_timing

use talkbank_model::alignment::{WorTimingCorrespondence, corroborate_wor_timing};
use talkbank_model::{MainTier, WorTier};

use super::placeholder::PlaceholderState;
use super::word::sanitize_word;

/// Whether a `%wor` tier agreed with the main tier, decided while both
/// still carried their text.
#[derive(Clone, Copy, Debug)]
enum WorAgreement {
    /// Count-matched and every word matched its main-tier word's display
    /// text: the tier is the main tier's words, and takes their placeholders.
    Corroborated,
    /// Drifted in count, or count-matched with a word that did not match:
    /// nothing pairs, so every word takes a fresh placeholder and the tier
    /// disagrees with the main tier after sanitizing as it did before.
    NotCorroborated,
}

/// One `%wor` tier and the agreement observed against its original main tier.
#[derive(Debug)]
pub(super) struct WorRedaction<'tier> {
    target: &'tier mut WorTier,
    agreement: WorAgreement,
}

impl<'tier> WorRedaction<'tier> {
    /// Decides agreement against the unsanitized main tier.
    pub(super) fn decide(main: &MainTier, target: &'tier mut WorTier) -> Self {
        let agreement = agreement(main, target);
        Self { target, agreement }
    }

    /// Consumes the choice and rewrites its selected tier.
    pub(super) fn apply(self, main: &MainTier, state: &mut PlaceholderState) {
        match self.agreement {
            WorAgreement::Corroborated => take_main_placeholders(self.target, main, state),
            WorAgreement::NotCorroborated => take_fresh_placeholders(self.target, state),
        }
    }
}

fn agreement(main: &MainTier, wor: &WorTier) -> WorAgreement {
    match main.wor_projection().bind_present_timing(wor) {
        Ok(matched) => match corroborate_wor_timing(matched) {
            WorTimingCorrespondence::Corroborated(_) => WorAgreement::Corroborated,
            WorTimingCorrespondence::Uncorroborated(_) => WorAgreement::NotCorroborated,
        },
        Err(_) => WorAgreement::NotCorroborated,
    }
}

/// Each `%wor` word becomes its paired main-tier word's display text, now
/// that word's placeholders (`wordaworda` for a sanitized compound): the form a
/// generated `%wor` carries and the form corroboration compares. Its
/// bullet stays. A marker (`xxx`, `yyy`, `www`) written on `%wor` is an untranscribed stretch,
/// not a word of the pairing, and passes through as written.
fn take_main_placeholders(wor: &mut WorTier, main: &MainTier, state: &mut PlaceholderState) {
    // The binding borrows the tier, so the paired texts are taken before
    // the tier is rewritten; one small word per `%wor` word.
    let paired: Vec<talkbank_model::GlueFreeContents> =
        match main.wor_projection().bind_present_timing(wor) {
            Ok(matched) => matched.main_display_spellings().collect(),
            // Sanitizing changes no word count, so a tier decided Corroborated
            // binds count-matched again; count drift still takes the
            // non-asserting action.
            Err(_) => {
                take_fresh_placeholders(wor, state);
                return;
            }
        };
    // Both sides are word slots only: an `xxx` stretch is in neither.
    let mut paired = paired.into_iter();
    wor.rewrite_words(|mut word| {
        // Only the spelling becomes the main-tier word's display spelling;
        // the `%wor` word keeps its place, bullet, id, part of speech,
        // category and suffix, as `replace_simple_text` kept them.
        if let Some(display) = paired.next() {
            word.replace_glue_free(display);
        }
        word
    });
}

/// Every word takes a fresh placeholder; untranscribed markers pass through
/// (`sanitize_word`'s own rule). A written `xxx` is a stretch item, holds no
/// text to sanitize and stays as written.
fn take_fresh_placeholders(wor: &mut WorTier, state: &mut PlaceholderState) {
    wor.rewrite_words(|mut word| {
        sanitize_word(&mut word, state);
        word
    });
}
