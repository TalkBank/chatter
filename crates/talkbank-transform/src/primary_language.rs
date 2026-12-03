//! Make one declared language the primary language of a file.
//!
//! # The defect this repairs
//!
//! In CHAT the FIRST code in `@Languages` is the language of every utterance
//! without a `[- code]` precode, and a bare `@s` (or `<...> [@s]`) switches
//! between the first and the SECOND code. A file declaring `ita, deu` whose
//! untagged lines are German, with its Italian lines marked `[- ita]`, says
//! the opposite of what it holds: every untagged line is claimed Italian.
//!
//! The repair promotes the language the untagged lines are actually in:
//!
//! - `@Languages`: the code moves to first place, the former primary becomes
//!   second, and every other code keeps its relative order after them
//!   ([`talkbank_model::model::DeclaredLanguage::promote`]).
//! - Every `[- code]` precode is re-expressed under the new declaration
//!   ([`talkbank_model::model::TierContent::reexpress_utterance_language`]): one naming the promoted
//!   language now names the language in force and is REMOVED (it would
//!   otherwise be E780); `[- former-primary]` and the rest still switch and
//!   stay.
//! - Explicit `word@s:code` markers, `<...> [@s:code]` spans and `@ID` lines
//!   are left as they are: they name their language outright.
//!
//! # Bare shortcuts change meaning, on purpose
//!
//! Unlike `retag_language`, which relabels and refuses to change what any
//! word means, this changes the declaration's order, so a bare `@s` can
//! resolve to a different language afterwards. That is the intended repair:
//! a bare `@s` on an untagged German line of an `ita, deu` file resolved to
//! `deu`, the language the line was already in. The change is not refused; it
//! is COUNTED, per word, with the model's own resolver
//! ([`talkbank_model::model::Utterance::resolve_languages`]) run under the
//! declaration before and after, so the report says exactly how many words
//! marked by a bare shortcut now resolve differently.
//!
//! Dependent tiers generated from the old labels, such as `%mor`, are not
//! changed and should be regenerated.

use talkbank_model::model::{
    ChatFile, DeclaredLanguagesRef, LanguageCode, LanguageDeclarationError, LanguageMetadata,
    LanguageSource, PrecodeReexpression, PromotedLanguages, Promotion,
};

/// What a promotion did to one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrimaryLanguageOutcome {
    /// The code was already the primary language: nothing changed.
    AlreadyPrimary,
    /// The code is now the primary language.
    Promoted(PromotionStats),
}

/// What a promotion changed, so a caller reports the work done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromotionStats {
    declaration: PromotedLanguages,
    precodes_removed: usize,
    shortcut_words_reinterpreted: usize,
}

impl PromotionStats {
    /// The language that was primary, now declared second.
    #[must_use]
    pub fn former_primary(&self) -> &LanguageCode {
        self.declaration.former_primary()
    }

    /// `[- code]` precodes removed because they now name the primary language.
    #[must_use]
    pub const fn precodes_removed(&self) -> usize {
        self.precodes_removed
    }

    /// Words marked by a bare `@s` or inside a `<...> [@s]` span that resolve
    /// to a different language under the new declaration.
    #[must_use]
    pub const fn shortcut_words_reinterpreted(&self) -> usize {
        self.shortcut_words_reinterpreted
    }
}

/// Why a file's primary language could not be changed. Nothing is written.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PrimaryLanguageRefusal {
    /// The requested code is not declared in `@Languages`.
    #[error("language `{0}` is not declared in @Languages")]
    NotDeclared(LanguageCode),
    /// The file has no single usable `@Languages` declaration.
    #[error(transparent)]
    Declaration(#[from] LanguageDeclarationError),
}

/// Make `to` the primary language of `chat_file`.
///
/// The new declaration is computed ONCE, from the role proof of `to` in the
/// current one, before any line is touched, and both written to the header and
/// used to decide every precode.
///
/// # Errors
///
/// Every refusal is decided before any mutation and changes nothing:
/// [`PrimaryLanguageRefusal::Declaration`] when the file has no usable
/// language declaration, [`PrimaryLanguageRefusal::NotDeclared`] when `to` is
/// not one of its declared codes.
pub fn promote_primary_language(
    chat_file: &mut talkbank_model::ChatFileEdit,
    to: &LanguageCode,
) -> Result<PrimaryLanguageOutcome, PrimaryLanguageRefusal> {
    // The edit owns mutable access. Completed output must pass its consuming admission.
    let chat_file = chat_file.document_mut();
    let before = chat_file.language_declaration()?;
    let member = before
        .member(to)
        .ok_or_else(|| PrimaryLanguageRefusal::NotDeclared(to.clone()))?;
    let declaration = match member.promote() {
        Promotion::AlreadyPrimary => return Ok(PrimaryLanguageOutcome::AlreadyPrimary),
        Promotion::Promoted(declaration) => declaration,
    };
    // Resolved before any edit, while the file still reads under `before`.
    let shortcut_words_reinterpreted =
        reinterpreted_shortcut_words(chat_file, before, declaration.as_ref());

    let after = declaration.as_ref();
    chat_file.replace_language_declaration(after)?;
    let precodes_removed = chat_file
        .utterances_mut()
        .map(|utterance| {
            match utterance
                .edit_tiers()
                .main
                .content
                .reexpress_utterance_language(after)
            {
                PrecodeReexpression::Removed => 1,
                PrecodeReexpression::Absent
                | PrecodeReexpression::Kept
                | PrecodeReexpression::Undeclared => 0,
            }
        })
        .sum();
    Ok(PrimaryLanguageOutcome::Promoted(PromotionStats {
        declaration,
        precodes_removed,
        shortcut_words_reinterpreted,
    }))
}

/// Words whose language comes from a bare shortcut (`word@s` or a
/// `<...> [@s]` span) under either declaration and resolves differently
/// under `after` than under `before`.
///
/// Both resolutions are the model's own, per word in canonical order, so
/// each utterance's baseline (its precode, or the declaration's primary) and
/// every span scope are decided exactly as validation decides them. A precode
/// naming the new primary resolves to the same language whether or not it is
/// later removed, so resolving before the removal is exact.
fn reinterpreted_shortcut_words(
    chat_file: &ChatFile,
    before: DeclaredLanguagesRef<'_>,
    after: DeclaredLanguagesRef<'_>,
) -> usize {
    chat_file
        .utterances()
        .map(|utterance| {
            let (_, old) = utterance.resolve_languages(Ok(before)).into_parts();
            let (_, new) = utterance.resolve_languages(Ok(after)).into_parts();
            shortcut_words_changed(&old, &new)
        })
        .sum()
}

/// Of one utterance's words, resolved in canonical order under two
/// readings (`old`, `new`), how many take their language from a bare
/// shortcut on either side and resolve differently.
///
/// Shared by every repair that changes what a bare shortcut means: a
/// reordered declaration ([`promote_primary_language`]) and a new precode
/// ([`crate::language_tagging`]), which moves the baseline a bare `@s`
/// switches away from.
pub(crate) fn shortcut_words_changed(old: &LanguageMetadata, new: &LanguageMetadata) -> usize {
    old.word_languages
        .iter()
        .zip(new.word_languages.iter())
        .filter(|(old, new)| {
            (by_shortcut(&old.source) || by_shortcut(&new.source)) && old.languages != new.languages
        })
        .count()
}

/// Whether a word's language came from a bare shortcut. A shortcut that
/// switches to nothing (from a further language, or with no secondary) is
/// `Unresolved` on that side, so a caller asks both sides.
const fn by_shortcut(source: &LanguageSource) -> bool {
    match source {
        LanguageSource::WordShortcut | LanguageSource::SpanShortcut => true,
        LanguageSource::Default
        | LanguageSource::TierScoped
        | LanguageSource::WordExplicit
        | LanguageSource::SpanExplicit
        | LanguageSource::Unresolved => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{code, parse, render};

    // Test state primary-language-embedded-bytes: authored CHAT bytes embedded at compile time
    // are parsed by the native Tree-sitter parser into an owned editable model; nothing touches
    // disk or the network.

    // Test concurrency primary-language-owned-models: every test parses its own copy of immutable
    // embedded bytes and owns the resulting model, so no state is shared between tests.

    /// Guards: the reversed-declaration repair produces exactly the authored
    ///   expected bytes: `deu` first, the `[- deu]` precode removed, `[- ita]`
    ///   and the bare `palla@s` kept, and the one shortcut word on an untagged
    ///   line counted as resolving differently.
    /// Kind: transcript
    /// Not a type: The output is a whole rendered transcript whose content
    ///   depends on concrete declaration order and on which utterances carry which
    ///   precode; only authored golden bytes witness the combination.
    /// State: [primary-language-embedded-bytes]
    /// Concurrency: [primary-language-owned-models]
    #[test]
    fn reversed_declaration_matches_golden_output() {
        let mut file = parse(include_str!(
            "../../../test-fixtures/primary-language/reversed.cha"
        ));
        let Ok(PrimaryLanguageOutcome::Promoted(stats)) =
            promote_primary_language(&mut file, &code("deu"))
        else {
            panic!("deu is declared second");
        };
        assert_eq!(stats.former_primary(), &code("ita"));
        assert_eq!(stats.precodes_removed(), 1);
        assert_eq!(stats.shortcut_words_reinterpreted(), 1);
        assert_eq!(
            render(&file),
            include_str!("../../../test-fixtures/primary-language/reversed-expected.cha")
        );
    }

    /// Guards: with three declared languages every word marked by a bare
    ///   shortcut is counted when its resolution changes, in any utterance
    ///   language (untagged, the promoted code, the former primary, the former
    ///   secondary), a span counting each word it governs; the third code keeps
    ///   its place after the former primary and `@ID` is untouched.
    /// Kind: policy
    /// Not a type: Which words change language is computed by the model's
    ///   resolver from concrete declaration roles before and after, per
    ///   utterance; the role enum carries each role but not this comparison.
    /// State: [primary-language-embedded-bytes]
    /// Concurrency: [primary-language-owned-models]
    #[test]
    fn three_languages_count_every_changed_shortcut_word() {
        // ita, eng, deu -> deu, ita, eng. Untagged: eng -> ita. [- deu]: none
        // -> ita, for both span words. [- ita]: eng -> deu. [- eng]: ita ->
        // none. Five words change.
        let source = "@UTF8\n@Begin\n@Languages:\tita, eng, deu\n\
            @Participants:\tCHI Target_Child\n@ID:\tita|test|CHI|||||Target_Child|||\n\
            *CHI:\tich will palla@s .\n*CHI:\t[- deu] ich <will die> [@s] .\n\
            *CHI:\t[- ita] voglio ball@s .\n*CHI:\t[- eng] I want palla@s .\n@End\n";
        let mut file = parse(source);
        let Ok(PrimaryLanguageOutcome::Promoted(stats)) =
            promote_primary_language(&mut file, &code("deu"))
        else {
            panic!("deu is declared third");
        };
        assert_eq!(stats.precodes_removed(), 1);
        assert_eq!(stats.shortcut_words_reinterpreted(), 5);
        let out = render(&file);
        assert!(out.contains("@Languages:\tdeu, ita, eng\n"), "{out}");
        assert!(out.contains("*CHI:\tich <will die> [@s] .\n"), "{out}");
        assert!(out.contains("[- ita] voglio ball@s"), "{out}");
        assert!(out.contains("@ID:\tita|test|CHI"), "@ID untouched: {out}");
    }
}
