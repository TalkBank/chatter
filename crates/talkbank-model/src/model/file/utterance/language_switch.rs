//! Exclusive rewrite admission retains the exact tier and declaration loan.

use super::Utterance;
use crate::alignment::helpers::{WordItemMut, walk_words_mut};
use crate::model::{DeclaredLanguagesRef, LanguageCode, LanguagePrecode, UnspannedSwitchTarget};
use std::marker::PhantomData;

/// An admitted edit borrowing its actual utterance and declaration input.
///
/// Only application withdraws runtime evidence. Refusal or dropping this owner
/// leaves authored tiers and completed metadata available on the utterance.
pub struct LanguageSwitchRewrite<'source> {
    utterance: &'source mut Utterance,
    target: UnspannedSwitchTarget,
    declaration: PhantomData<DeclaredLanguagesRef<'source>>,
}

impl Utterance {
    /// Admit a whole-tier rewrite before granting mutable tier access.
    /// The source and declaration remain borrowed until application or drop.
    pub fn language_switch_rewrite<'source>(
        &'source mut self,
        declared: DeclaredLanguagesRef<'source>,
    ) -> Option<LanguageSwitchRewrite<'source>> {
        let target = self
            .main
            .whole_utterance_language_switch_target(Ok(declared))?;
        Some(LanguageSwitchRewrite {
            utterance: self,
            target,
            declaration: PhantomData,
        })
    }
}

impl LanguageSwitchRewrite<'_> {
    /// The admitted target language, for reporting before application.
    #[must_use]
    pub const fn language(&self) -> &LanguageCode {
        self.target.language()
    }

    /// Consume admission and replace every admitted suffix with the tier precode.
    /// At least one word is marked, so each admitted application changes the tier.
    pub fn apply(self) {
        let main = &mut self.utterance.edit_tiers().main;
        walk_words_mut(
            main.content.content.as_mut_slice(),
            None,
            &mut |item| match item {
                WordItemMut::Word(word) => word.clear_language_marker(),
                WordItemMut::ReplacedWord(replaced) => {
                    replaced.word.clear_language_marker();
                    for word in &mut replaced.replacement.words {
                        word.clear_language_marker();
                    }
                }
                WordItemMut::Separator(_) => {}
            },
        );
        let location = main
            .content
            .language_code
            .as_ref()
            .map_or(crate::Location::Unlocated, |precode| precode.location);
        main.content.language_code = Some(LanguagePrecode::new(
            location,
            self.target.language().clone(),
        ));
    }
}
