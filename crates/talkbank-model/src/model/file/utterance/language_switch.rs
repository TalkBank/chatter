//! Exclusive rewrite admission retains the exact tier and declaration loan.

use super::Utterance;
use crate::alignment::helpers::{WordItemMut, walk_words_mut};
use crate::model::{DeclaredLanguage, DeclaredLanguagesRef, LanguageCode};

/// An admitted edit borrowing its actual utterance and declaration input.
///
/// Only application withdraws runtime evidence. Refusal or dropping this owner
/// leaves authored tiers and completed metadata available on the utterance.
pub struct LanguageSwitchRewrite<'source> {
    utterance: &'source mut Utterance,
    /// The admitted target, proven declared in the declaration it was
    /// admitted under. Application reads its role to decide whether the
    /// target needs a precode at all.
    language: DeclaredLanguage<'source>,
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
        // An undeclared target is no rewrite: its precode would be E755.
        // (fix-s declares every explicit word code before it asks.)
        let language = declared.member(target.language())?;
        Some(LanguageSwitchRewrite {
            utterance: self,
            language,
        })
    }
}

impl LanguageSwitchRewrite<'_> {
    /// The admitted target language, for reporting before application.
    #[must_use]
    pub const fn language(&self) -> &LanguageCode {
        self.language.code()
    }

    /// Consume admission and replace every admitted suffix with the tier precode.
    /// At least one word is marked, so each admitted application changes the tier.
    ///
    /// A target that is the language already in force (every word switched
    /// back to the primary language under a precode naming another one) needs
    /// no precode: [`crate::model::TierContent::set_utterance_language`]
    /// removes the old one rather than writing `[- primary]`, which W780
    /// warns about.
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
        main.content.set_utterance_language(self.language);
    }
}
