//! Retag every occurrence of one language code as another, throughout a file.
//!
//! # Why this is a tool and not a search-and-replace
//!
//! A language code is named by FIVE notations, and a repair that moves some of
//! them leaves a file that contradicts itself:
//!
//! - `@Languages:` declares it;
//! - the language field of each `@ID` gives a participant's languages, which
//!   must be among the declared ones (E519);
//! - `[- code]` scopes a whole utterance to it;
//! - `word@s:code` marks one word;
//! - `<a b> [@s:code]` marks a span of words.
//!
//! And the code is a SUBSTRING of ordinary transcript content. Retagging `sun`
//! (the CHAT manual's long-standing slip for Finnish, which is `fin`) in the
//! ESF SwedFinn corpus has to leave the Finnish word "sun", colloquial for
//! "your", untouched, along with `messun`, `asunut` and `sung`. Only the typed
//! model can tell the five notations from the seventy-five occurrences of the
//! word.
//!
//! # Refuses rather than half-finishing
//!
//! The span notation has no mutable walk in the model, so a file naming the
//! code that way is REFUSED, not partially retagged. So is a file naming it in
//! a mixed or ambiguous word marker (`@s:sun+swe`, `@s:sun&swe`), which this
//! does not rewrite either. A tool that silently moves four of five notations
//! produces exactly the self-contradicting file this exists to prevent, and it
//! would do it quietly.
//!
//! # Refuses rather than changing meaning
//!
//! A retag relabels: every utterance and word must keep its language under the
//! new name. Merging into a code already declared can move the declaration's
//! SECONDARY language, which is what a bare `@s` (or `<...> [@s]`) switches
//! to: `sun, fin, swe` retagged `sun` to `fin` leaves `fin, swe`, so a bare
//! `ankka@s` that meant Finnish would mean Swedish, and `sun, fin` leaves
//! `fin`, where a bare `@s` means nothing. Such a file is refused when it holds
//! a bare shortcut; without one, order beyond the primary carries no meaning
//! the retag could change.

use talkbank_model::alignment::helpers::{
    WordItem, WordItemMut, walk_code_switch_spans, walk_words, walk_words_mut,
};
use talkbank_model::model::{
    ChatFile, CodeSwitchSpan, DeclaredLanguagesRef, LanguageCode, LanguageMetadata, Line,
    LanguageSlotRefusal, PrecodeReexpression, Relabel, RelabelledHeaders, TierContent,
    UtteranceContent, Word, WordLanguageMark, WordLanguageMarker,
};

/// What a retag changed, per notation, so a caller can report the work done
/// rather than the work requested.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RetagStats {
    /// `@Languages` entries rewritten (0 or 1 per file).
    pub declarations: usize,
    /// `@ID` headers whose language field was rewritten.
    pub id_languages: usize,
    /// `[- code]` utterance scopes rewritten.
    pub utterance_scopes: usize,
    /// `[- code]` utterance scopes removed because, after the retag, they
    /// name the file's primary language, which the utterance is in without
    /// them (W780).
    pub utterance_scopes_removed: usize,
    /// `word@s:code` markers rewritten.
    pub word_markers: usize,
}

impl RetagStats {
    /// Whether anything changed.
    #[must_use]
    pub fn is_empty(self) -> bool {
        self == Self::default()
    }
}

impl std::ops::AddAssign for RetagStats {
    /// Add another file's counts, notation by notation.
    fn add_assign(&mut self, other: Self) {
        let Self {
            declarations,
            id_languages,
            utterance_scopes,
            utterance_scopes_removed,
            word_markers,
        } = other;
        self.declarations += declarations;
        self.id_languages += id_languages;
        self.utterance_scopes += utterance_scopes;
        self.utterance_scopes_removed += utterance_scopes_removed;
        self.word_markers += word_markers;
    }
}

/// Why a file could not be retagged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RetagRefusal {
    /// The file names `from` with a `<...> [@s:code]` span, which this cannot
    /// rewrite. Retagging the other notations would leave the span behind and
    /// the file self-contradicting, so nothing is written.
    NamesCodeInSpan,
    /// The file names `from` inside a mixed or ambiguous word marker
    /// (`@s:a+b`, `@s:a&b`), which this does not rewrite; nothing is written.
    NamesCodeInMixedMarker,
    /// The file names `from` in a `[- code]` scope although `@Languages` does
    /// not declare it (E755), so the retagged scope could not be written as a
    /// declared language; nothing is written.
    UndeclaredScope,
    /// Merging `from` into a code already declared would change what a bare
    /// `@s` switches to (the declaration's primary/secondary pair), and the
    /// file holds a bare `@s` or `<...> [@s]`; nothing is written.
    ShortcutMeaningChanges,
    /// Language declaration is not authoritative; no partial retag is allowed.
    Declaration(talkbank_model::model::LanguageDeclarationError),
}

/// Retag the relabel's source as its target everywhere in `chat_file`.
///
/// The target is deduplicated in `@Languages`: retagging a code the file
/// ALREADY declares (the `sun` -> `fin` case, where `fin` is declared
/// alongside it) removes the entry rather than producing a duplicate,
/// keeping the earlier of the two positions so the primary language stays
/// the same language; `@Languages` and every `@ID` follow that one rule
/// ([`Relabel`], [`ChatFile::plan_relabel`]). A code relabelled as itself is
/// not a [`Relabel`], so it never reaches here.
///
/// A retag RELABELS: every utterance and word keeps its language under the
/// new name. A `[- code]` precode that, after the relabel, names the primary
/// language (`[- sun]` retagged to the primary `fin`, or `[- fin]` when the
/// primary `sun` becomes `fin`) is REMOVED rather than written: the utterance
/// is in that language without it, so removal changes no utterance's
/// language, and keeping it would write the precode W780 warns about. The
/// primary itself always keeps its place, so precode removal never needs a
/// refusal; a change to what a bare `@s` means does (see the module notes).
///
/// # Errors
///
/// Every refusal is decided before any mutation and changes NOTHING:
/// [`RetagRefusal::NamesCodeInSpan`] and
/// [`RetagRefusal::NamesCodeInMixedMarker`] for notations this cannot
/// rewrite, [`RetagRefusal::UndeclaredScope`] for a scope naming an
/// undeclared source, [`RetagRefusal::ShortcutMeaningChanges`] when a bare
/// `@s` would switch to a different language, and
/// [`RetagRefusal::Declaration`] when the language declaration is
/// unavailable.
pub fn retag_language(
    chat_file: &mut talkbank_model::ChatFileEdit,
    relabel: Relabel,
) -> Result<RetagStats, RetagRefusal> {
    // The edit owns mutable access. Completed output must pass its consuming admission.
    let chat_file = chat_file.document_mut();
    // The declaration as the retag leaves it, planned ONCE on the file's own
    // declaration, then both written to the headers and used to decide every
    // precode, so the two cannot disagree.
    let plan = chat_file
        .plan_relabel(relabel)
        .map_err(RetagRefusal::Declaration)?;
    let (from, to) = (plan.relabel().source(), plan.relabel().target());
    if names_code_in_span(chat_file, from) {
        return Err(RetagRefusal::NamesCodeInSpan);
    }
    if names_code_in_mixed_marker(chat_file, from) {
        return Err(RetagRefusal::NamesCodeInMixedMarker);
    }
    if !plan.moves_declaration() && scope_names(chat_file, from) {
        return Err(RetagRefusal::UndeclaredScope);
    }
    if shortcut_pair(plan.before(), Some(plan.relabel())) != shortcut_pair(plan.after(), None)
        && holds_shortcut(chat_file)
    {
        return Err(RetagRefusal::ShortcutMeaningChanges);
    }

    let RelabelledHeaders {
        declarations,
        id_languages,
    } = chat_file
        .write_relabel(&plan)
        .map_err(RetagRefusal::Declaration)?;
    let mut stats = RetagStats {
        declarations,
        id_languages,
        ..RetagStats::default()
    };
    // A refused line's bytes are not read, so only utterances are retagged.
    for utterance in chat_file.utterances_mut() {
        let content = &mut utterance.edit_tiers().main.content;
        retag_precode(content, from, to, plan.after(), &mut stats);
        walk_words_mut(content.content.as_mut_slice(), None, &mut |item| {
            stats.word_markers += retag_word_item(item, from, to);
        });
    }

    Ok(stats)
}

/// Move one utterance precode under the retagged declaration.
///
/// Only a precode naming `from` or `to` can change: `from` is relabelled, and
/// `to` becomes the primary language when `from` was. Either is then
/// re-expressed under the retagged declaration
/// ([`TierContent::reexpress_utterance_language`]), which removes a precode
/// naming the language already in force rather than writing one W780 warns about.
/// The removal keeps the utterance's language: the retag relabels, so the
/// utterance is in the relabelled primary language with or without the
/// precode. A scope naming an undeclared `from` was refused before mutation.
fn retag_precode(
    content: &mut TierContent,
    from: &LanguageCode,
    to: &LanguageCode,
    after: DeclaredLanguagesRef<'_>,
    stats: &mut RetagStats,
) {
    let Some(precode) = &mut content.language_code else {
        return;
    };
    let relabelled = if &precode.code == from {
        precode.code = to.clone();
        true
    } else if &precode.code == to {
        false
    } else {
        return;
    };
    match (content.reexpress_utterance_language(after), relabelled) {
        (PrecodeReexpression::Removed, _) => stats.utterance_scopes_removed += 1,
        (PrecodeReexpression::Kept, true) => stats.utterance_scopes += 1,
        (PrecodeReexpression::Kept, false)
        | (PrecodeReexpression::Absent | PrecodeReexpression::Undeclared, _) => {}
    }
}

/// The languages a bare `@s` switches between, read from a declaration,
/// under `relabel` when given: the primary and the secondary, if any.
fn shortcut_pair<'a>(
    declaration: DeclaredLanguagesRef<'a>,
    relabel: Option<&'a Relabel>,
) -> (&'a LanguageCode, Option<&'a LanguageCode>) {
    let name = |code: &'a LanguageCode| match relabel {
        Some(relabel) => relabel.code(code),
        None => code,
    };
    (
        name(declaration.primary()),
        declaration.additional().first().map(name),
    )
}

/// Whether any word or span of any utterance carries a bare `@s`.
fn holds_shortcut(chat_file: &ChatFile) -> bool {
    any_utterance(chat_file, holds_bare_shortcut)
}

/// Whether a word or span of one main tier carries a bare `@s`, whose
/// language the declaration's primary/secondary pair and the utterance's
/// precode decide. Only such a word can resolve differently when either
/// changes, so a caller counting reinterpreted words resolves an utterance
/// only when this holds.
pub(crate) fn holds_bare_shortcut(content: &[UtteranceContent]) -> bool {
    let mut found = holds_bare_shortcut_span(content);
    walk_words(content, None, &mut |item| {
        for_each_word(item, |word| {
            found |= matches!(word.language_marker(), Some(WordLanguageMarker::Shortcut));
        });
    });
    found
}

/// Whether a `<...> [@s]` span of one main tier carries a bare `@s`: the
/// span half of [`holds_bare_shortcut`].
pub(crate) fn holds_bare_shortcut_span(content: &[UtteranceContent]) -> bool {
    let mut found = false;
    walk_code_switch_spans(content, &mut |span| {
        found |= matches!(span, CodeSwitchSpan::Shortcut);
    });
    found
}

/// The words of every utterance holding a bare shortcut
/// ([`holds_bare_shortcut`]), resolved by the model under `before` and under
/// `after`, per word in canonical order: the only words a change of
/// declaration can resolve differently, so a repair that reorders or
/// promotes counts its reinterpreted (and lost) shortcut words from these.
///
/// Both resolutions are the model's own, so each utterance's baseline (its
/// precode, or the declaration's primary) and every span scope are decided
/// exactly as validation decides them.
pub(crate) fn shortcut_readings<'a>(
    chat_file: &'a ChatFile,
    before: DeclaredLanguagesRef<'a>,
    after: DeclaredLanguagesRef<'a>,
) -> impl Iterator<Item = (LanguageMetadata, LanguageMetadata)> + 'a {
    chat_file
        .utterances()
        .filter(|utterance| holds_bare_shortcut(&utterance.main.content.content))
        .map(move |utterance| {
            let (_, old) = utterance.resolve_languages(Ok(before)).into_parts();
            let (_, new) = utterance.resolve_languages(Ok(after)).into_parts();
            (old, new)
        })
}

/// Whether any mixed or ambiguous word marker names `from`.
fn names_code_in_mixed_marker(chat_file: &ChatFile, from: &LanguageCode) -> bool {
    any_utterance(chat_file, |content| {
        let mut found = false;
        walk_words(content, None, &mut |item| {
            for_each_word(item, |word| {
                if let Some(
                    WordLanguageMarker::Multiple(codes) | WordLanguageMarker::Ambiguous(codes),
                ) = word.language_marker()
                {
                    found |= codes.as_slice().contains(from);
                }
            });
        });
        found
    })
}

/// Whether any utterance scope names `code`.
fn scope_names(chat_file: &ChatFile, code: &LanguageCode) -> bool {
    chat_file.lines().iter().any(|line| match line {
        Line::Utterance(utterance) => utterance
            .main
            .content
            .language_code
            .as_ref()
            .is_some_and(|precode| &precode.code == code),
        Line::Header(_) | Line::Unreadable(_) | Line::Record(_) => false,
    })
}

/// Whether `test` holds for the main-tier content of any utterance.
fn any_utterance(chat_file: &ChatFile, mut test: impl FnMut(&[UtteranceContent]) -> bool) -> bool {
    chat_file.lines().iter().any(|line| match line {
        Line::Utterance(utterance) => test(&utterance.main.content.content),
        Line::Header(_) | Line::Unreadable(_) | Line::Record(_) => false,
    })
}

/// Visit the word of a word item and every word of a replacement.
pub(crate) fn for_each_word<'a>(item: WordItem<'a>, mut visit: impl FnMut(&'a Word)) {
    match item {
        WordItem::Word(word) => visit(word),
        WordItem::ReplacedWord(replaced) => {
            visit(&replaced.word);
            for word in &replaced.replacement.words {
                visit(word);
            }
        }
        WordItem::Separator(_) => {}
    }
}

/// Visit, mutably, the word of a word item and every word of a
/// replacement: the twin of [`for_each_word`] for a writer.
pub(crate) fn for_each_word_mut(item: WordItemMut<'_>, mut visit: impl FnMut(&mut Word)) {
    match item {
        WordItemMut::Word(word) => visit(word),
        WordItemMut::ReplacedWord(replaced) => {
            visit(&mut replaced.word);
            for word in &mut replaced.replacement.words {
                visit(word);
            }
        }
        WordItemMut::Separator(_) => {}
    }
}

/// Whether any `<...> [@s:code]` span names `from`.
fn names_code_in_span(chat_file: &ChatFile, from: &LanguageCode) -> bool {
    let mut found = false;
    for line in chat_file.lines() {
        let Line::Utterance(utterance) = line else {
            continue;
        };
        walk_code_switch_spans(&utterance.main.content.content, &mut |span| {
            if let CodeSwitchSpan::Explicit(code) = span
                && code == from
            {
                found = true;
            }
        });
    }
    found
}

/// Retag one word's own `@s:code` marker, through the one writer of a
/// word's language: `@s:from` becomes `@s:to`, still explicit.
fn retag_word_item(item: WordItemMut<'_>, from: &LanguageCode, to: &LanguageCode) -> usize {
    let mut retagged = 0;
    for_each_word_mut(item, |word| match word.language_slot_mut() {
        Ok(slot) => {
            let names_from = matches!(
                slot.marker(),
                Some(WordLanguageMarker::Explicit(code)) if code == from
            );
            if names_from {
                slot.write_language(&WordLanguageMark::explicit(to.clone()));
                retagged += 1;
            }
        }
        // A word with no language slot holds no `@s:from`.
        Err(LanguageSlotRefusal::Phonetic | LanguageSlotRefusal::FormMarker) => {}
    });
    retagged
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{code, parse, render};

    /// The relabel every test here makes: `sun`, the CHAT manual's slip for
    /// Finnish, to `fin`.
    fn sun_to_fin() -> Relabel {
        Relabel::new(code("sun"), code("fin")).expect("two codes")
    }

    /// All three notations move together, and the header DEDUPLICATES.
    ///
    /// This is the `sun` -> `fin` shape exactly: the right code is already
    /// declared alongside the wrong one, so the header must lose an entry
    /// rather than gain a duplicate.
    /// Guards: retagging moves all supported notations and deduplicates an existing target declaration.
    /// Kind: policy
    /// Not a type: The supplied header, utterance precode and word marker hold the same source code, while the target already exists and must appear only once after rewriting.
    /// State: [native-parser-embedded-bytes]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn every_notation_moves_and_an_already_declared_target_deduplicates() {
        let source = "@UTF8\n@Begin\n@Languages:\tswe, fin, sun\n\
            @Participants:\tCHI Target_Child\n@ID:\tswe|c|CHI|||||Target_Child|||\n\
            *CHI:\t[- sun] ankka .\n*CHI:\tseuraava@s:sun on .\n@End\n";
        let mut file = parse(source);
        let stats = retag_language(&mut file, sun_to_fin()).expect("no span");

        assert_eq!(stats.declarations, 1, "the header entry moved");
        assert_eq!(stats.utterance_scopes, 1, "the [- sun] scope moved");
        assert_eq!(stats.word_markers, 1, "the @s:sun marker moved");

        let out = render(&file);
        assert!(
            out.contains("@Languages:\tswe, fin\n"),
            "deduplicated: {out}"
        );
        assert!(out.contains("[- fin]"), "scope retagged: {out}");
        assert!(out.contains("seuraava@s:fin"), "marker retagged: {out}");
        assert!(!out.contains("sun"), "no `sun` anywhere: {out}");
    }

    /// A code NOT already declared is replaced in place, not removed.
    /// Guards: retagging to an undeclared target replaces the source declaration in place.
    /// Kind: policy
    /// Not a type: The concrete declaration lacks the chosen target code, so retagging must replace the source entry instead of applying the existing-target removal rule.
    /// State: [native-parser-embedded-bytes]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn an_undeclared_target_replaces_rather_than_removes() {
        let source = "@UTF8\n@Begin\n@Languages:\tswe, sun\n\
            @Participants:\tCHI Target_Child\n@ID:\tswe|c|CHI|||||Target_Child|||\n\
            *CHI:\tankka@s:sun .\n@End\n";
        let mut file = parse(source);
        retag_language(&mut file, sun_to_fin()).expect("no span");
        assert!(
            render(&file).contains("@Languages:\tswe, fin\n"),
            "replaced in place: {}",
            render(&file)
        );
    }

    /// The ordinary WORD "sun", colloquial Finnish for "your", is untouched.
    ///
    /// This is why the tool exists rather than a replace: the code is a
    /// substring of real transcript content, 27 times in the corpus this was
    /// built for, plus inside `asunut`, `messun` and `sung`.
    /// Guards: retagging changes language markers while preserving words that spell the code.
    /// Kind: policy
    /// Not a type: Ordinary lexical text can equal the source language code, and the rewrite must distinguish that supplied word from the actual language marker.
    /// State: [native-parser-embedded-bytes]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn the_word_that_spells_the_code_is_untouched() {
        let source = "@UTF8\n@Begin\n@Languages:\tswe, fin, sun\n\
            @Participants:\tCHI Target_Child\n@ID:\tswe|c|CHI|||||Target_Child|||\n\
            *CHI:\tnyt olis sun vuoro asunut@s:sun .\n@End\n";
        let mut file = parse(source);
        retag_language(&mut file, sun_to_fin()).expect("no span");

        let out = render(&file);
        assert!(
            out.contains("nyt olis sun vuoro"),
            "the word survives: {out}"
        );
        assert!(out.contains("asunut@s:fin"), "only the marker moved: {out}");
    }

    /// A scope retagged to the primary language is removed, not written.
    /// Guards: retagging `[- from]` to the primary language removes the scope
    ///   rather than writing the redundant precode W780 warns about.
    /// Kind: policy
    /// Not a type: Which scope names the language in force depends on the concrete declaration
    ///   order after the retag; the writer decides through validation's own comparison, and these
    ///   bytes witness that the utterance keeps its language without the precode.
    /// State: [native-parser-embedded-bytes]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn a_scope_retagged_to_the_primary_language_is_removed() {
        let source = "@UTF8\n@Begin\n@Languages:\tfin, swe, sun\n\
            @Participants:\tCHI Target_Child\n@ID:\tfin|c|CHI|||||Target_Child|||\n\
            *CHI:\t[- sun] ankka .\n*CHI:\t[- swe] hej .\n@End\n";
        let mut file = parse(source);
        let stats = retag_language(&mut file, sun_to_fin()).expect("no span");
        assert_eq!(
            stats,
            RetagStats {
                declarations: 1,
                id_languages: 0,
                utterance_scopes: 0,
                utterance_scopes_removed: 1,
                word_markers: 0,
            }
        );
        let out = render(&file);
        assert!(
            out.contains("@Languages:\tfin, swe\n"),
            "deduplicated: {out}"
        );
        assert!(out.contains("*CHI:\tankka .\n"), "scope removed: {out}");
        assert!(
            out.contains("*CHI:\t[- swe] hej .\n"),
            "other scope kept: {out}"
        );
    }

    /// A merge that moves the bare `@s` alternate is refused while a bare `@s` is present.
    /// Guards: retagging `sun` into a declared `fin` refuses, unchanged, when the merge would change
    ///   what a bare `@s` switches to (secondary moves, or no secondary remains).
    /// Kind: policy
    /// Not a type: Whether a shortcut's meaning changes depends on the concrete declaration order
    ///   before and after the merge and on whether the file holds a bare shortcut at all.
    /// State: [native-parser-embedded-bytes]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn a_merge_that_changes_what_a_bare_shortcut_means_is_refused() {
        for languages in ["sun, fin, swe", "sun, fin"] {
            let source = format!(
                "@UTF8\n@Begin\n@Languages:\t{languages}\n\
                @Participants:\tCHI Target_Child\n@ID:\tfin|c|CHI|||||Target_Child|||\n\
                *CHI:\tankka@s on .\n@End\n"
            );
            let mut file = parse(&source);
            let before = file.document().clone();
            assert_eq!(
                retag_language(&mut file, sun_to_fin()),
                Err(RetagRefusal::ShortcutMeaningChanges),
                "{languages}"
            );
            assert_eq!(*file.document(), before, "nothing was changed");
        }
    }

    /// A mixed marker naming the code is refused, not silently skipped.
    /// Guards: `@s:a+b` and `@s:a&b` markers naming the retagged code refuse the whole file.
    /// Kind: policy
    /// Not a type: The rewrite does not support the mixed marker notations, so the concrete marker
    ///   payload decides refusal before any header or scope moves.
    /// State: [native-parser-embedded-bytes]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn a_mixed_marker_naming_the_code_is_refused() {
        for marker in ["sun+swe", "sun&swe"] {
            let source = format!(
                "@UTF8\n@Begin\n@Languages:\tswe, sun\n\
                @Participants:\tCHI Target_Child\n@ID:\tswe|c|CHI|||||Target_Child|||\n\
                *CHI:\tankka@s:{marker} .\n@End\n"
            );
            let mut file = parse(&source);
            let before = file.document().clone();
            assert_eq!(
                retag_language(&mut file, sun_to_fin()),
                Err(RetagRefusal::NamesCodeInMixedMarker),
                "{marker}"
            );
            assert_eq!(*file.document(), before, "nothing was changed");
        }
    }

    /// A file naming the code in a span is REFUSED and left alone, rather than
    /// three-quarters retagged into self-contradiction.
    /// Guards: unsupported language spans refuse before any partial retagging.
    /// Kind: policy
    /// Not a type: The supplied explicit span cannot be handled by this rewrite, whose preflight must reject it before any header or word marker changes.
    /// State: [native-parser-embedded-bytes]
    /// Concurrency: [immutable-input-owned-models]
    #[test]
    fn a_span_notation_is_refused_and_changes_nothing() {
        let source = "@UTF8\n@Begin\n@Languages:\tswe, sun\n\
            @Participants:\tCHI Target_Child\n@ID:\tswe|c|CHI|||||Target_Child|||\n\
            *CHI:\t<ankka on> [@s:sun] .\n@End\n";
        let mut file = parse(source);
        let before = file.document().clone();
        assert_eq!(
            retag_language(&mut file, sun_to_fin()),
            Err(RetagRefusal::NamesCodeInSpan)
        );
        assert_eq!(*file.document(), before, "nothing was changed");
    }
}
