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
//!   otherwise be W780); `[- former-primary]` and the rest still switch and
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
//! ([`talkbank_model::model::Utterance::compare_language_declarations`]) under
//! the declaration before and after, so the report says exactly how many words
//! marked by a bare shortcut now resolve differently.
//!
//! Dependent tiers generated from the old labels, such as `%mor`, are not
//! changed and should be regenerated.

use talkbank_model::model::{
    LanguageCode, LanguageDeclarationError, PrecodeReexpression, PromotedLanguages, Promotion,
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
    let after = declaration.as_ref();
    // A precode naming the new primary resolves to the same language both
    // before and after that redundant precode is removed.
    let shortcut_words_reinterpreted = chat_file
        .utterances()
        .map(|utterance| {
            utterance
                .compare_language_declarations(before, after)
                .shortcuts()
                .changed_words()
        })
        .sum();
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{code, parse, render};

    // Test state primary-language-embedded-bytes: authored CHAT bytes embedded at compile time
    // are parsed by the native Tree-sitter parser into an owned editable model; nothing touches
    // disk or the network.

    // Test concurrency primary-language-owned-models: every test parses its own copy of immutable
    // embedded bytes and owns the resulting model, so no state is shared between tests.

    /// Guards: with three declared languages every word marked by a bare
    ///   shortcut is counted when its resolution changes, in any utterance
    ///   language (untagged, the promoted code, the former primary, the former
    ///   secondary). The span counts the two words it governs and skips the
    ///   word with its own explicit marker. The third code keeps its place
    ///   after the former primary and `@ID` is untouched.
    /// Kind: policy
    /// Not a type: Which words change language is computed by the model's
    ///   resolver from concrete declaration roles before and after, per
    ///   utterance; the role enum carries each role but not this comparison.
    /// State: [primary-language-embedded-bytes]
    /// Concurrency: [primary-language-owned-models]
    #[test]
    fn three_languages_count_every_changed_shortcut_word() {
        // ita, eng, deu -> deu, ita, eng. Untagged: eng -> ita. [- deu]: none
        // -> ita, for the two words governed by the span. [- ita]: eng -> deu. [- eng]: ita ->
        // none. Five words change.
        let source = "@UTF8\n@Begin\n@Languages:\tita, eng, deu\n\
            @Participants:\tCHI Target_Child\n@ID:\tita|test|CHI|||||Target_Child|||\n\
            *CHI:\tich will palla@s .\n*CHI:\t[- deu] ich <will dann@s:deu die> [@s] .\n\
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
        assert!(
            out.contains("*CHI:\tich <will dann@s:deu die> [@s] .\n"),
            "{out}"
        );
        assert!(out.contains("[- ita] voglio ball@s"), "{out}");
        assert!(out.contains("@ID:\tita|test|CHI"), "@ID untouched: {out}");
    }
}
