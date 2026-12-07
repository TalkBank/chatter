//! Effects of changing the declaration while the utterance stays fixed.

use std::convert::Infallible;
use std::num::NonZeroUsize;
use std::ops::ControlFlow;

use super::super::{Utterance, UtteranceBaseline};
use super::language::visit_governing_words;
use crate::model::{DeclaredLanguagesRef, SwitchLanguage};
use crate::validation::word::language::ShortcutObservation;

/// The effect on the words governed by a bare shortcut in one utterance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutImpact {
    /// Every governed word kept its reading, or no word was governed by a shortcut.
    Unchanged,
    /// The governed words resolve to a language they did not resolve to before.
    Reinterpreted(NonZeroUsize),
    /// The governed words previously resolved and now have no language.
    Lost(NonZeroUsize),
}

impl ShortcutImpact {
    /// The number of changed readings, including losses.
    #[must_use]
    pub const fn changed_words(self) -> usize {
        match self {
            Self::Unchanged => 0,
            Self::Reinterpreted(words) | Self::Lost(words) => words.get(),
        }
    }
}

/// Baseline and shortcut evidence from comparing one immutable utterance.
#[derive(Debug)]
pub struct UtteranceDeclarationImpact<'input> {
    before: UtteranceBaseline<'input>,
    after: UtteranceBaseline<'input>,
    shortcuts: ShortcutImpact,
}

impl UtteranceDeclarationImpact<'_> {
    /// Whether the language of unmarked words changed.
    #[must_use]
    pub fn baseline_changed(&self) -> bool {
        self.before.code() != self.after.code()
    }

    /// Whether the utterance's precode repeats the proposed primary language.
    #[must_use]
    pub const fn precode_repeats_primary(&self) -> bool {
        matches!(self.after, UtteranceBaseline::Redundant(_))
    }

    /// The effect of the proposed declaration on governed bare shortcuts.
    #[must_use]
    pub const fn shortcuts(&self) -> ShortcutImpact {
        self.shortcuts
    }
}

impl Utterance {
    /// Compare declarations on this utterance without changing its markers.
    ///
    /// All governed bare shortcuts share the utterance's alternate. An
    /// unchanged alternate needs no word walk. Otherwise the canonical scoped
    /// walk counts exactly the words governed by a bare shortcut.
    #[must_use]
    pub fn compare_language_declarations<'input>(
        &'input self,
        before: DeclaredLanguagesRef<'input>,
        after: DeclaredLanguagesRef<'input>,
    ) -> UtteranceDeclarationImpact<'input> {
        let precode = self.main.content.language_code.as_ref();
        let old_baseline = UtteranceBaseline::of(precode, Ok(before));
        let new_baseline = UtteranceBaseline::of(precode, Ok(after));
        let old = ShortcutObservation::observe(old_baseline.code(), Ok(before)).alternate();
        let new = ShortcutObservation::observe(new_baseline.code(), Ok(after)).alternate();
        UtteranceDeclarationImpact {
            before: old_baseline,
            after: new_baseline,
            shortcuts: self.shortcut_impact(old, new),
        }
    }

    /// Write the admitted switch precode and report its effect on bare shortcuts.
    /// The same switch proof supplies both the comparison and the write.
    pub fn write_switch_language(&mut self, language: SwitchLanguage<'_>) -> ShortcutImpact {
        let declaration = Ok(language.declaration());
        let before = UtteranceBaseline::of(self.main.content.language_code.as_ref(), declaration);
        let old = ShortcutObservation::observe(before.code(), declaration).alternate();
        let new = ShortcutObservation::observe(Some(language.code()), declaration).alternate();
        let impact = self.shortcut_impact(old, new);
        self.edit_tiers()
            .main
            .content
            .write_switch_language(language);
        impact
    }

    fn shortcut_impact(
        &self,
        old: Option<&crate::LanguageCode>,
        new: Option<&crate::LanguageCode>,
    ) -> ShortcutImpact {
        if old == new {
            return ShortcutImpact::Unchanged;
        }
        let mut count = 0;
        match visit_governing_words(self, |governor| {
            count += usize::from(governor.shortcut().is_some());
            ControlFlow::<Infallible>::Continue(())
        }) {
            ControlFlow::Continue(()) => {}
            ControlFlow::Break(never) => match never {},
        }
        match (NonZeroUsize::new(count), new) {
            (None, _) => ShortcutImpact::Unchanged,
            (Some(words), Some(_)) => ShortcutImpact::Reinterpreted(words),
            (Some(words), None) => ShortcutImpact::Lost(words),
        }
    }
}
