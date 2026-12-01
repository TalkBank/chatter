//! Scoped, bounded and mutable word traversal share the same container rules.

#![deny(clippy::wildcard_enum_match_arm)]

use super::super::descent::{descend, descend_mut, excluded_by_annotations};
use super::bracketed::{walk_bracketed_words, walk_bracketed_words_mut};
use super::{WordItem, WordItemMut};
use crate::ContentStructure;
use crate::alignment::helpers::domain::TierDomain;
use crate::model::{
    CodeSwitchSpan, ContentAnnotation, ReplacedWord, RetraceCounting, UtteranceContent, Word,
};
use std::convert::Infallible;
use std::ops::ControlFlow;

// ---------------------------------------------------------------------------
// walk_words, word-like items only (replacement for walk_words)
// ---------------------------------------------------------------------------

/// The language scope a walked leaf sits in.
///
/// A word inside `<...> [@s]` takes the span's language exactly as if it
/// carried the `@s` suffix itself, so the resolver needs to know which scope
/// produced the leaf. Carrying that as a VALUE handed to the callback, rather
/// than as a flag the caller maintains across calls, is what keeps the rule out
/// of convention: there is no state to forget to clear when the walk leaves the
/// group.
///
/// Nesting resolves innermost-wins: a span inside a span replaces the outer
/// scope for its own contents, which is the only reading under which each word
/// has one answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LanguageScope<'a> {
    /// No enclosing code-switch span. The word's own marker and the utterance
    /// language decide, as they always have.
    Utterance,

    /// Inside a `<...> [@s]` or `<...> [@s:lang]` span.
    CodeSwitch(&'a CodeSwitchSpan),
}

/// Walk utterance content and call `f` for each word-like leaf item, telling it
/// which [`LanguageScope`] the leaf was found in.
///
/// A convenience filter over the content walk that emits only words, replaced
/// words and separators.
///
/// Which containers `domain` enters is `descent`'s to state. This
/// docstring used to restate it, and had gone stale in a way prose always
/// does: it named retrace and reformulation ANNOTATIONS as the trigger,
/// which stopped being true when retraces became first-class content.
///
/// This is the one descent for word-like leaves: [`walk_words`] wraps it and
/// discards the scope, so the two cannot disagree about which leaves exist. A
/// private second walk with its own leaf set is the bug this module's history
/// is made of.
///
/// An earlier version of this paragraph claimed
/// `model::content::main_tier::language_switch` still ran a walk of its own. It
/// did not; it called [`walk_words`], the scope-DISCARDING wrapper, which was a
/// different and worse problem: its predicate deletes per-word `@s` markers, and
/// without the scope it could not see that an enclosing span would inherit the
/// word. It now uses the scoped early-exit form of this descent.
pub fn walk_words_scoped<'a>(
    content: &'a [UtteranceContent],
    domain: Option<TierDomain>,
    f: &mut impl FnMut(WordItem<'a>, LanguageScope<'a>),
) {
    // The bounded walk with its boundaries forgotten: one descent, one leaf
    // set, so a consumer of either sees exactly the same leaves in the same
    // order.
    walk_words_bounded(content, domain, &mut |step| match step {
        BoundedWordStep::Leaf(item, scope) => f(item, scope),
        BoundedWordStep::Boundary => {}
    });
}

/// One step of [`walk_words_bounded`]: a word-like leaf, or a boundary.
///
/// The leaves are exactly the leaves of [`walk_words_scoped`], in the same
/// order and with the same scopes. A [`BoundedWordStep::Boundary`] says that
/// between the leaf before it and the leaf after it the walk passed something
/// that is not a word-like leaf of this walk, or the edge of a scope. A
/// consumer that groups ADJACENT words (for example into runs that a
/// tokenizer may re-split) needs exactly this fact, and cannot recover it from
/// the leaves alone: `a b` and `a (.) b` hand over the same two leaves.
///
/// Boundaries carry no reason on purpose. Every reason means the same thing to
/// the one consumer that needs them (the two neighbours are not adjacent), and
/// a reason enum would be a second classification of content items beside the
/// match that already classifies them here.
pub enum BoundedWordStep<'a> {
    /// A word-like leaf, exactly as [`walk_words_scoped`] hands it over.
    Leaf(WordItem<'a>, LanguageScope<'a>),
    /// The walk passed a scope edge or a non-leaf item here.
    ///
    /// Emitted:
    ///
    /// - at the opening and the closing edge of every container (groups,
    ///   phonological and sign groups, quotations, retraces, and their
    ///   annotated forms), whether or not `domain` enters it: a retrace
    ///   under `%mor`, a scope its annotations exclude and an atomic group
    ///   have their two edges and no leaves between them;
    /// - at both edges of an annotated word and of a replaced word, because a
    ///   scoped annotation attached to ONE item opens a scope of that one
    ///   item: the walk already treats `hallo [@s]` exactly as
    ///   `<hallo> [@s]` for its language scope, and the edges follow the
    ///   same reading (an annotated word the domain excludes keeps its
    ///   edges and loses its leaf);
    /// - once for every non-word item: events, pauses, actions, freecodes,
    ///   overlap points, internal bullets, long-feature, underline and
    ///   nonvocal markers, other-speaker events and orphan annotations.
    ///
    /// Consecutive boundaries are not merged; two in a row mean the same as
    /// one.
    Boundary,
}

/// Walk utterance content and call `f` for each word-like leaf item AND for
/// each boundary between leaves; see [`BoundedWordStep`] for where boundaries
/// fall.
///
/// This is the descent [`walk_words_scoped`] runs, not a second one: that
/// function is this one with its boundaries dropped. Which containers
/// `domain` enters is still `descent`'s to state, and which annotated words it
/// excludes is still `excluded_by_annotations`'s.
pub fn walk_words_bounded<'a>(
    content: &'a [UtteranceContent],
    domain: Option<TierDomain>,
    f: &mut impl FnMut(BoundedWordStep<'a>),
) {
    let _: ControlFlow<Infallible> = walk_words_in_scope(
        content,
        WordWalkMode::Tier(domain),
        LanguageScope::Utterance,
        &mut |step| {
            f(step);
            ControlFlow::Continue(())
        },
    );
}

impl<'a> LanguageScope<'a> {
    /// The scope in force INSIDE a group carrying `annotations`.
    ///
    /// A `<...> [@s]` group opens a code-switch scope for its contents;
    /// anything else leaves the enclosing scope alone. Innermost wins, so a
    /// nested span replaces this one rather than combining with it.
    ///
    /// One owner on purpose. This was spelled out at both descent sites, in two
    /// files, so "innermost wins" was a rule two call sites had to keep
    /// agreeing on and a change to precedence was two edits that could silently
    /// disagree.
    ///
    /// At most one span per group is meaningful; a second is a validation
    /// finding rather than something to merge, so the first is taken. Nothing
    /// reports the second yet.
    pub(in crate::alignment::helpers) fn inside(
        self,
        annotations: &'a [ContentAnnotation],
    ) -> Self {
        match Self::selected_by(annotations) {
            Some(span) => Self::CodeSwitch(span),
            None => self,
        }
    }

    /// The span governing this scope, if any.
    ///
    /// The bridge to [`GoverningMark::of`](crate::validation::word::language::GoverningMark::of),
    /// which takes the `Option` rather
    /// than this enum: the walk threads a scope, word validation stores one,
    /// and only this accessor converts between them.
    #[must_use]
    pub const fn span(self) -> Option<&'a CodeSwitchSpan> {
        match self {
            Self::CodeSwitch(span) => Some(span),
            Self::Utterance => None,
        }
    }

    /// The span an annotation list opens, if any.
    ///
    /// The ONE answer to "does this annotation list open a code-switch scope",
    /// shared by the alignment walk (which threads a borrowed scope) and by
    /// word VALIDATION (which stores an owned span on its context). Those two
    /// carry the scope differently and must not decide it differently: a word
    /// whose metadata says the span governs it, but whose `E220`/`E763` checks
    /// ran against the tier language, is the exact disagreement this prevents.
    #[must_use]
    pub fn selected_by(annotations: &[ContentAnnotation]) -> Option<&CodeSwitchSpan> {
        annotations.iter().find_map(|annotation| match annotation {
            ContentAnnotation::CodeSwitch(span) => Some(span),
            // Every other annotation, listed rather than swept into `_`, so a
            // new one has to be classified here instead of silently answering
            // "opens no scope". This arm was a catch-all until 2026-08-26 and
            // was invisible to the catch-all ratchet, whose scan covers the
            // CONTENT enums; `ContentAnnotation` is a closed vocabulary it does
            // not walk. The file-level deny is what found it.
            ContentAnnotation::Error(_)
            | ContentAnnotation::Explanation(_)
            | ContentAnnotation::OverlapPrecedes(_)
            | ContentAnnotation::OverlapFollows(_)
            | ContentAnnotation::Stressing
            | ContentAnnotation::ContrastiveStressing
            | ContentAnnotation::Uncertain
            | ContentAnnotation::Paralinguistic(_)
            | ContentAnnotation::Alternative(_)
            | ContentAnnotation::PercentComment(_)
            | ContentAnnotation::Exclude
            | ContentAnnotation::Unknown(_) => None,
        })
    }
}

/// Walk utterance content and call `f` for each word-like leaf item.
///
/// Thin wrapper over [`walk_words_scoped`] that discards the language scope, so
/// there is one descent and one leaf set. Callers that need to know whether a
/// word sits inside a `<...> [@s]` span use the scoped form.
pub fn walk_words<'a>(
    content: &'a [UtteranceContent],
    domain: Option<TierDomain>,
    f: &mut impl FnMut(WordItem<'a>),
) {
    walk_words_scoped(content, domain, &mut |item, _scope| f(item));
}

/// Visit scoped leaves until the callback carries an early-exit result.
/// Uses the canonical bounded descent, including annotations and replacements.
pub fn try_walk_words_scoped<'a, B>(
    content: &'a [UtteranceContent],
    domain: Option<TierDomain>,
    f: &mut impl FnMut(WordItem<'a>, LanguageScope<'a>) -> ControlFlow<B>,
) -> ControlFlow<B> {
    walk_words_in_scope(
        content,
        WordWalkMode::Tier(domain),
        LanguageScope::Utterance,
        &mut |step| match step {
            BoundedWordStep::Leaf(item, scope) => f(item, scope),
            BoundedWordStep::Boundary => ControlFlow::Continue(()),
        },
    )
}

#[derive(Clone, Copy)]
pub(super) enum WordWalkMode {
    Tier(Option<TierDomain>),
    Counting(RetraceCounting),
}

impl WordWalkMode {
    const fn tier(self) -> Option<TierDomain> {
        match self {
            Self::Tier(domain) => domain,
            Self::Counting(_) => None,
        }
    }

    const fn enters(self, structure: ContentStructure<'_>) -> bool {
        match self {
            Self::Counting(RetraceCounting::Exclude) => {
                !matches!(structure, ContentStructure::Retrace(_))
            }
            Self::Counting(RetraceCounting::Include) | Self::Tier(_) => true,
        }
    }
}

pub(super) fn walk_words_in_scope<'a, B>(
    content: &'a [UtteranceContent],
    mode: WordWalkMode,
    scope: LanguageScope<'a>,
    f: &mut impl FnMut(BoundedWordStep<'a>) -> ControlFlow<B>,
) -> ControlFlow<B> {
    for item in content {
        match item {
            UtteranceContent::Word(word) => {
                f(BoundedWordStep::Leaf(WordItem::Word(word), scope))?;
            }
            UtteranceContent::AnnotatedWord(annotated) => {
                annotated_word_steps(
                    &annotated.inner,
                    &annotated.scoped_annotations,
                    mode,
                    scope,
                    f,
                )?;
            }
            UtteranceContent::ReplacedWord(replaced) => {
                replaced_word_steps(replaced, scope, f)?;
            }
            UtteranceContent::Separator(sep) => {
                f(BoundedWordStep::Leaf(WordItem::Separator(sep), scope))?;
            }
            // Containers: ONE arm. `descend` decides whether to enter and
            // `scope_in` carries the code-switch rule; `descent` owns both.
            UtteranceContent::Group(_)
            | UtteranceContent::AnnotatedGroup(_)
            | UtteranceContent::Quotation(_)
            | UtteranceContent::AnnotatedQuotation(_)
            | UtteranceContent::PhoGroup(_)
            | UtteranceContent::SinGroup(_)
            | UtteranceContent::Retrace(_)
            | UtteranceContent::AnnotatedRetrace(_) => {
                container_steps(item.structure(), mode, scope, f)?;
            }
            // Non-word items: events, pauses, actions, overlap markers, bullets,
            // freecodes, long features, underline markers, nonvocal markers,
            // other spoken events. None is a leaf; each stands between leaves.
            UtteranceContent::Event(_)
            | UtteranceContent::AnnotatedEvent(_)
            | UtteranceContent::Pause(_)
            | UtteranceContent::Action(_)
            | UtteranceContent::AnnotatedAction(_)
            | UtteranceContent::OrphanAnnotation(_)
            | UtteranceContent::Unreadable(_)
            | UtteranceContent::Freecode(_)
            | UtteranceContent::OverlapPoint(_)
            | UtteranceContent::InternalBullet(_)
            | UtteranceContent::LongFeatureBegin(_)
            | UtteranceContent::LongFeatureEnd(_)
            | UtteranceContent::UnderlineBegin(_)
            | UtteranceContent::UnderlineEnd(_)
            | UtteranceContent::NonvocalBegin(_)
            | UtteranceContent::NonvocalEnd(_)
            | UtteranceContent::NonvocalSimple(_)
            | UtteranceContent::OtherSpokenEvent(_) => f(BoundedWordStep::Boundary)?,
        }
    }
    ControlFlow::Continue(())
}

// The three fenced shapes below are shared by the top-level and bracketed
// walks, so the two cannot differ on where a boundary falls. Each has the
// same form: a boundary, the item's leaves (if any), a boundary.

/// The steps of one annotated word.
///
/// A scoped annotation may attach to ONE content item without angle brackets,
/// so `hallo [@s]` governs its own word just as `<a b> [@s]` governs the words
/// it encloses. The word is therefore a scope of one: a boundary on each side,
/// exactly as an annotated group has. When the annotations exclude it from the
/// domain it contributes no leaf, and its two boundaries mean one.
pub(super) fn annotated_word_steps<'a, B>(
    inner: &'a Word,
    annotations: &'a [ContentAnnotation],
    mode: WordWalkMode,
    scope: LanguageScope<'a>,
    f: &mut impl FnMut(BoundedWordStep<'a>) -> ControlFlow<B>,
) -> ControlFlow<B> {
    f(BoundedWordStep::Boundary)?;
    if !excluded_by_annotations(annotations, mode.tier()) {
        f(BoundedWordStep::Leaf(
            WordItem::Word(inner),
            scope.inside(annotations),
        ))?;
    }
    f(BoundedWordStep::Boundary)?;
    ControlFlow::Continue(())
}

/// The steps of one replaced word.
///
/// A replacement is written on one word, so for boundaries the replaced word
/// is a scope of one, like an annotated word. Unlike an annotated word, the
/// walk applies no exclusion or language rule to it here: the leaf goes to
/// the consumer whole, as it always has, and the consumer decides which of
/// its words count.
pub(super) fn replaced_word_steps<'a, B>(
    replaced: &'a ReplacedWord,
    scope: LanguageScope<'a>,
    f: &mut impl FnMut(BoundedWordStep<'a>) -> ControlFlow<B>,
) -> ControlFlow<B> {
    f(BoundedWordStep::Boundary)?;
    f(BoundedWordStep::Leaf(
        WordItem::ReplacedWord(replaced),
        scope,
    ))?;
    f(BoundedWordStep::Boundary)?;
    ControlFlow::Continue(())
}

/// The steps of one container: its opening edge, its leaves when `domain`
/// enters it, and its closing edge. `descend` decides whether to enter and
/// `scope_in` carries the code-switch rule; `descent` owns both.
pub(super) fn container_steps<'a, B>(
    structure: ContentStructure<'a>,
    mode: WordWalkMode,
    scope: LanguageScope<'a>,
    f: &mut impl FnMut(BoundedWordStep<'a>) -> ControlFlow<B>,
) -> ControlFlow<B> {
    f(BoundedWordStep::Boundary)?;
    if mode.enters(structure)
        && let Some(into) = descend(structure, mode.tier()).entered()
    {
        let inner = into.scope_in(scope);
        walk_bracketed_words(&into.content().content, mode, inner, f)?;
    }
    f(BoundedWordStep::Boundary)?;
    ControlFlow::Continue(())
}

/// Walk utterance content mutably and call `f` for each word-like leaf item.
///
/// Same domain-aware gating as [`walk_words`].
pub fn walk_words_mut<'a>(
    content: &'a mut [UtteranceContent],
    domain: Option<TierDomain>,
    f: &mut impl FnMut(WordItemMut<'a>),
) {
    for item in content {
        match item {
            UtteranceContent::Word(word) => {
                f(WordItemMut::Word(word));
            }
            UtteranceContent::AnnotatedWord(annotated) => {
                // Split borrow: mut inner + shared annotations (disjoint fields).
                if !excluded_by_annotations(&annotated.scoped_annotations, domain) {
                    let a = annotated.as_mut();
                    f(WordItemMut::Word(&mut a.inner));
                }
            }
            UtteranceContent::ReplacedWord(replaced) => {
                f(WordItemMut::ReplacedWord(replaced));
            }
            UtteranceContent::Separator(sep) => {
                f(WordItemMut::Separator(sep));
            }
            // Containers: one gate per RULE. See `walk_bracketed_content_mut`
            // in `bracketed.rs` for the drift this shape exists to prevent.
            UtteranceContent::Group(_)
            | UtteranceContent::AnnotatedGroup(_)
            | UtteranceContent::Quotation(_)
            | UtteranceContent::AnnotatedQuotation(_)
            | UtteranceContent::PhoGroup(_)
            | UtteranceContent::SinGroup(_)
            | UtteranceContent::Retrace(_)
            | UtteranceContent::AnnotatedRetrace(_) => {
                if let Some(content) = descend_mut(item.container_mut(), domain) {
                    walk_bracketed_words_mut(content.content.as_mut_slice(), domain, f);
                }
            }
            UtteranceContent::Event(_)
            | UtteranceContent::AnnotatedEvent(_)
            | UtteranceContent::Pause(_)
            | UtteranceContent::Action(_)
            | UtteranceContent::AnnotatedAction(_)
            | UtteranceContent::OrphanAnnotation(_)
            | UtteranceContent::Unreadable(_)
            | UtteranceContent::Freecode(_)
            | UtteranceContent::OverlapPoint(_)
            | UtteranceContent::InternalBullet(_)
            | UtteranceContent::LongFeatureBegin(_)
            | UtteranceContent::LongFeatureEnd(_)
            | UtteranceContent::UnderlineBegin(_)
            | UtteranceContent::UnderlineEnd(_)
            | UtteranceContent::NonvocalBegin(_)
            | UtteranceContent::NonvocalEnd(_)
            | UtteranceContent::NonvocalSimple(_)
            | UtteranceContent::OtherSpokenEvent(_) => {}
        }
    }
}
