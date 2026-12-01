//! Whole-utterance language-switch observation for main tiers.
//!
//! Validation and rewrite admission share the same scoped switch observation.

use super::MainTier;
use crate::alignment::helpers::{LanguageScope, WordItem, try_walk_words_scoped};
use crate::model::{
    DeclaredLanguagesRef, LanguageCode, LanguageDeclarationError, RegisteredLanguageCode, Word,
    WordLanguageMarker,
};
use crate::validation::word::language::ShortcutObservation;
use std::ops::ControlFlow;

/// A read-only observation that every uttered word has one unspanned target.
///
/// Its private constructor admits a registered target from the current tier.
/// Mutation requires the source-bound [`crate::model::LanguageSwitchRewrite`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnspannedSwitchTarget(RegisteredLanguageCode);

impl UnspannedSwitchTarget {
    /// The language every observed word resolved to.
    #[must_use]
    pub const fn language(&self) -> &LanguageCode {
        self.0.as_code()
    }
}

/// A word can authorize clearing its own marker only while it is outside
/// every code-switch span. The admitted marker comes from that actual word.
struct UnspannedWordMarker<'a>(&'a WordLanguageMarker);

impl<'a> UnspannedWordMarker<'a> {
    fn admit(word: &'a Word, scope: LanguageScope<'_>) -> Option<Self> {
        let LanguageScope::Utterance = scope else {
            return None;
        };
        word.language_marker().map(Self)
    }

    fn single(
        self,
        shortcut: impl FnOnce() -> ShortcutObservation<'a>,
    ) -> Option<&'a LanguageCode> {
        match self.0 {
            WordLanguageMarker::Explicit(code) => Some(code),
            WordLanguageMarker::Shortcut => match shortcut() {
                ShortcutObservation::Alternate(code) => Some(code),
                ShortcutObservation::NoDeclaration
                | ShortcutObservation::UnusableDeclaration
                | ShortcutObservation::NoTierLanguage
                | ShortcutObservation::Tertiary(_)
                | ShortcutObservation::NoAlternate => None,
            },
            WordLanguageMarker::Multiple(_) | WordLanguageMarker::Ambiguous(_) => None,
        }
    }
}

impl MainTier {
    /// Observe a whole-tier switch, including fillers, replacements and retraces.
    /// Every uttered word must carry a marker, be outside code-switch spans and
    /// resolve to the same registered language. A single marked word qualifies.
    /// Whole-utterance precodes route downstream morphotagging, including a
    /// one-word utterance. E255 and rewrite admission use this same policy.
    #[must_use]
    pub fn whole_utterance_language_switch_target<'utterance>(
        &'utterance self,
        declared_languages: Result<DeclaredLanguagesRef<'utterance>, LanguageDeclarationError>,
    ) -> Option<UnspannedSwitchTarget> {
        let default_language = match declared_languages {
            Ok(declared) => Some(declared.primary()),
            Err(_) => None,
        };
        let tier_language = self
            .content
            .language_code
            .as_ref()
            .map(|precode| &precode.code)
            .or(default_language);
        let mut shortcut = None;
        let mut target_language: Option<&LanguageCode> = None;
        let mut observe = |word: &'utterance Word, scope: LanguageScope<'_>| {
            let Some(marker) = UnspannedWordMarker::admit(word, scope) else {
                return ControlFlow::Break(());
            };
            // Every shortcut in this unspanned projection shares the
            // utterance baseline and the same declaration.
            let Some(resolved) = marker.single(|| {
                *shortcut.get_or_insert_with(|| {
                    ShortcutObservation::observe(tier_language, declared_languages)
                })
            }) else {
                return ControlFlow::Break(());
            };
            match target_language {
                Some(existing) if existing != resolved => ControlFlow::Break(()),
                Some(_) => ControlFlow::Continue(()),
                None => {
                    target_language = Some(resolved);
                    ControlFlow::Continue(())
                }
            }
        };
        let observation =
            try_walk_words_scoped(&self.content.content, None, &mut |item, scope| match item {
                WordItem::Word(word) => observe(word, scope),
                WordItem::ReplacedWord(replaced) => {
                    observe(&replaced.word, scope)?;
                    for word in &replaced.replacement.words {
                        observe(word, scope)?;
                    }
                    ControlFlow::Continue(())
                }
                WordItem::Separator(_) => ControlFlow::Continue(()),
            });
        match observation {
            ControlFlow::Break(()) => None,
            ControlFlow::Continue(()) => {
                let target = target_language?;
                if tier_language == Some(target) {
                    return None;
                }
                match RegisteredLanguageCode::try_from(target.clone()) {
                    Ok(code) => Some(UnspannedSwitchTarget(code)),
                    // Keep an invalid marker for its ordinary code validation.
                    Err(_) => None,
                }
            }
        }
    }
}
