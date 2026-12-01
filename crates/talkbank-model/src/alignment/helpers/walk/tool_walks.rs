//! Walkers whose callers are the transforms, `chatter clean` and tests:
//! mutable content traversal, code-switch spans, an early-exit word walk and
//! counted words. Parsing, validation and writing never call them, which is
//! why they live apart from the language-path walkers of this module; they
//! share its container rules (`helpers::descent`) and leaf order, so a walk
//! here visits exactly what the language-path walk beside it visits.
//!
//! - [`walk_content_mut`], the mutable form of [`super::walk_content`]
//! - [`walk_code_switch_spans`], every `[@s]` span in source order
//! - [`try_walk_words`], [`super::walk_words`] with a carried early exit
//! - [`visit_counted_words`], the words a counting program selects

#![deny(clippy::wildcard_enum_match_arm)]

use super::super::descent::{descend_mut, excluded_by_annotations};
use super::words::{BoundedWordStep, LanguageScope, WordWalkMode, walk_words_in_scope};
use super::{WordItem, try_walk_words_scoped};
use crate::ContentStructure;
use crate::alignment::helpers::domain::TierDomain;
use crate::model::{
    Action, BracketedItem, BulletState, CodeSwitchSpan, CountingPolicy, Event, Freecode,
    LongFeatureBegin, LongFeatureEnd, NonvocalBegin, NonvocalEnd, NonvocalSimple, OtherSpokenEvent,
    OverlapPoint, Pause, ReplacedWord, ReplacementCounting, Separator, UnderlineMarker,
    UtteranceContent, Word, WordInclusion,
};
use std::convert::Infallible;
use std::ops::ControlFlow;

/// Mutable version of [`ContentItem`].
pub enum ContentItemMut<'a> {
    /// Mutable word reference.
    Word(&'a mut Word),
    /// Mutable replaced word reference.
    ReplacedWord(&'a mut ReplacedWord),
    /// Mutable separator reference.
    Separator(&'a mut Separator),
    /// Mutable event reference.
    Event(&'a mut Event),
    /// Mutable pause reference.
    Pause(&'a mut Pause),
    /// Mutable action reference.
    Action(&'a mut Action),
    /// Mutable overlap point reference.
    OverlapPoint(&'a mut OverlapPoint),
    /// Mutable other-speaker spoken event reference.
    OtherSpokenEvent(&'a mut OtherSpokenEvent),
    /// Mutable freecode reference.
    Freecode(&'a mut Freecode),
    /// Rejected annotation without a host.
    OrphanAnnotation(&'a mut crate::model::OrphanAnnotation),
    /// A stretch that could not be read, kept as written.
    Unreadable(&'a mut crate::model::UnreadableContent),
    /// Mutable internal bullet reference.
    InternalBullet(&'a mut BulletState),
    /// Mutable long feature begin reference.
    LongFeatureBegin(&'a mut LongFeatureBegin),
    /// Mutable long feature end reference.
    LongFeatureEnd(&'a mut LongFeatureEnd),
    /// Mutable underline begin reference.
    UnderlineBegin(&'a mut UnderlineMarker),
    /// Mutable underline end reference.
    UnderlineEnd(&'a mut UnderlineMarker),
    /// Mutable nonvocal begin reference.
    NonvocalBegin(&'a mut NonvocalBegin),
    /// Mutable nonvocal end reference.
    NonvocalEnd(&'a mut NonvocalEnd),
    /// Mutable nonvocal simple reference.
    NonvocalSimple(&'a mut NonvocalSimple),
}

/// Walk utterance content mutably and call `f` for every non-container item.
///
/// Same domain-aware gating as [`walk_content`].
pub fn walk_content_mut<'a>(
    content: &'a mut [UtteranceContent],
    domain: Option<TierDomain>,
    f: &mut impl FnMut(ContentItemMut<'a>),
) {
    for item in content {
        match item {
            UtteranceContent::Word(word) => {
                f(ContentItemMut::Word(word));
            }
            UtteranceContent::AnnotatedWord(annotated) => {
                if !excluded_by_annotations(&annotated.scoped_annotations, domain) {
                    f(ContentItemMut::Word(&mut annotated.inner));
                }
            }
            UtteranceContent::ReplacedWord(replaced) => {
                f(ContentItemMut::ReplacedWord(replaced));
            }
            UtteranceContent::Separator(sep) => {
                f(ContentItemMut::Separator(sep));
            }
            UtteranceContent::Event(event) => {
                f(ContentItemMut::Event(event));
            }
            UtteranceContent::AnnotatedEvent(annotated) => {
                f(ContentItemMut::Event(&mut annotated.inner));
            }
            UtteranceContent::Pause(pause) => {
                f(ContentItemMut::Pause(pause));
            }
            UtteranceContent::Action(action) => {
                f(ContentItemMut::Action(action));
            }
            UtteranceContent::AnnotatedAction(annotated) => {
                f(ContentItemMut::Action(&mut annotated.inner));
            }
            UtteranceContent::OrphanAnnotation(raw) => f(ContentItemMut::OrphanAnnotation(raw)),
            UtteranceContent::Unreadable(stretch) => f(ContentItemMut::Unreadable(stretch)),
            UtteranceContent::Freecode(fc) => {
                f(ContentItemMut::Freecode(fc));
            }
            UtteranceContent::OverlapPoint(op) => {
                f(ContentItemMut::OverlapPoint(op));
            }
            UtteranceContent::InternalBullet(bullet) => {
                f(ContentItemMut::InternalBullet(bullet));
            }
            UtteranceContent::LongFeatureBegin(lfb) => {
                f(ContentItemMut::LongFeatureBegin(lfb));
            }
            UtteranceContent::LongFeatureEnd(lfe) => {
                f(ContentItemMut::LongFeatureEnd(lfe));
            }
            UtteranceContent::UnderlineBegin(marker) => {
                f(ContentItemMut::UnderlineBegin(marker));
            }
            UtteranceContent::UnderlineEnd(marker) => {
                f(ContentItemMut::UnderlineEnd(marker));
            }
            UtteranceContent::NonvocalBegin(nv) => {
                f(ContentItemMut::NonvocalBegin(nv));
            }
            UtteranceContent::NonvocalEnd(nv) => {
                f(ContentItemMut::NonvocalEnd(nv));
            }
            UtteranceContent::NonvocalSimple(nv) => {
                f(ContentItemMut::NonvocalSimple(nv));
            }
            UtteranceContent::OtherSpokenEvent(ose) => {
                f(ContentItemMut::OtherSpokenEvent(ose));
            }
            // Containers: ONE arm, and `descent` owns the rule.
            UtteranceContent::Group(_)
            | UtteranceContent::AnnotatedGroup(_)
            | UtteranceContent::Quotation(_)
            | UtteranceContent::AnnotatedQuotation(_)
            | UtteranceContent::PhoGroup(_)
            | UtteranceContent::SinGroup(_)
            | UtteranceContent::Retrace(_)
            | UtteranceContent::AnnotatedRetrace(_) => {
                if let Some(content) = descend_mut(item.container_mut(), domain) {
                    walk_bracketed_content_mut(content.content.as_mut_slice(), domain, f);
                }
            }
        }
    }
}

fn walk_bracketed_content_mut<'a>(
    items: &'a mut [BracketedItem],
    domain: Option<TierDomain>,
    f: &mut impl FnMut(ContentItemMut<'a>),
) {
    for item in items {
        match item {
            BracketedItem::Word(word) => {
                f(ContentItemMut::Word(word));
            }
            BracketedItem::AnnotatedWord(annotated) => {
                if !excluded_by_annotations(&annotated.scoped_annotations, domain) {
                    f(ContentItemMut::Word(&mut annotated.inner));
                }
            }
            BracketedItem::ReplacedWord(replaced) => {
                f(ContentItemMut::ReplacedWord(replaced));
            }
            BracketedItem::Separator(sep) => {
                f(ContentItemMut::Separator(sep));
            }
            BracketedItem::Event(event) => {
                f(ContentItemMut::Event(event));
            }
            BracketedItem::AnnotatedEvent(annotated) => {
                f(ContentItemMut::Event(&mut annotated.inner));
            }
            BracketedItem::Pause(pause) => {
                f(ContentItemMut::Pause(pause));
            }
            BracketedItem::Action(action) => {
                f(ContentItemMut::Action(action));
            }
            BracketedItem::AnnotatedAction(annotated) => {
                f(ContentItemMut::Action(&mut annotated.inner));
            }
            BracketedItem::OverlapPoint(op) => {
                f(ContentItemMut::OverlapPoint(op));
            }
            BracketedItem::InternalBullet(bullet) => {
                f(ContentItemMut::InternalBullet(bullet));
            }
            BracketedItem::Freecode(fc) => {
                f(ContentItemMut::Freecode(fc));
            }
            BracketedItem::OrphanAnnotation(raw) => f(ContentItemMut::OrphanAnnotation(raw)),
            BracketedItem::Unreadable(stretch) => f(ContentItemMut::Unreadable(stretch)),
            BracketedItem::LongFeatureBegin(lfb) => {
                f(ContentItemMut::LongFeatureBegin(lfb));
            }
            BracketedItem::LongFeatureEnd(lfe) => {
                f(ContentItemMut::LongFeatureEnd(lfe));
            }
            BracketedItem::UnderlineBegin(marker) => {
                f(ContentItemMut::UnderlineBegin(marker));
            }
            BracketedItem::UnderlineEnd(marker) => {
                f(ContentItemMut::UnderlineEnd(marker));
            }
            BracketedItem::NonvocalBegin(nv) => {
                f(ContentItemMut::NonvocalBegin(nv));
            }
            BracketedItem::NonvocalEnd(nv) => {
                f(ContentItemMut::NonvocalEnd(nv));
            }
            BracketedItem::NonvocalSimple(nv) => {
                f(ContentItemMut::NonvocalSimple(nv));
            }
            BracketedItem::OtherSpokenEvent(ose) => {
                f(ContentItemMut::OtherSpokenEvent(ose));
            }
            // Containers: ONE gate per rule, not one per variant. These were
            // one arm per variant applying three rules, and they drifted: the two
            // `AnnotatedQuotation` arms shipped ungated on 2026-08-26 while
            // `count.rs` gated the same variant, so the walkers disagreed about
            // one node. `container_mut` hands over the kind, the annotations
            // and the content together, so the gate cannot be dropped by
            // copying the wrong neighbour.
            //
            // The annotations sit on the retrace WRAPPER, are not words, and
            // are not walked; only the retraced content is, which is why the
            // retrace rule reads the domain alone.
            BracketedItem::Group(_)
            | BracketedItem::AnnotatedGroup(_)
            | BracketedItem::PhoGroup(_)
            | BracketedItem::SinGroup(_)
            | BracketedItem::Quotation(_)
            | BracketedItem::AnnotatedQuotation(_)
            | BracketedItem::Retrace(_)
            | BracketedItem::AnnotatedRetrace(_) => {
                if let Some(content) = descend_mut(item.container_mut(), domain) {
                    walk_bracketed_content_mut(content.content.as_mut_slice(), domain, f);
                }
            }
        }
    }
}

/// Visit every `<...> [@s]` / `[@s:code]` span in `content`, once each, in
/// document order.
///
/// # Why this is not the word walk, and not derived from it
///
/// [`walk_words_scoped`] answers "which WORDS are here, and what scope governs
/// each". Reading the set of SPANS off its scope argument looks equivalent and
/// is not: a scope is only delivered when a word is, so a span is reported once
/// per word it encloses, and a span enclosing NO word is reported never.
///
/// The second is the one that matters. `fix-s` collects explicit language codes
/// to append to `@Languages`, on the stated principle that `word@s:fra` and
/// `<word> [@s:fra]` name the same fact and must reach the header identically.
/// Derived from the word walk, that principle failed exactly where the word
/// walk sees no words: `*CHI: I said <how to> [//] [@s:fra] this .` yields no
/// `%mor` word leaves, because the domain filter skips a reformulation group,
/// so `fra` never reached the header while a `deu` from a plain word marker
/// did. Measured on that file before this existed.
///
/// # Why it does NOT take a `TierDomain`
///
/// The domain filter answers a question about morphological analysis: which
/// words get a `%mor` entry. Which languages a tier NAMES is a question about
/// the transcript, and a French reformulation is French whether or not it is
/// morphologically analysed. So this descends through every container
/// unconditionally, including the ones `TierDomain::Mor` skips.
///
/// # Why it asks [`ContentStructure`] rather than matching the enums
///
/// The first version of this hand-wrote two exhaustive matches, one per content
/// enum, each answering "what annotations does this carry" and "what does it
/// enclose". Both questions already have an owner, and the hand-written copy
/// got `ReplacedWord` wrong: it listed the variant as a leaf carrying no
/// annotations, so `the dog [: cat] [@s:fra]` did not declare `fra` while
/// `<the dog> [@s:fra]` did. That is the same notation-dependence this function
/// exists to remove, one variant over, and it is the SAME MISTAKE
/// `ScopedAnnotated` was introduced to stop: its own docs record a previous
/// hand-written accessor answering "no annotations" for exactly that variant.
///
/// Asking `structure()` puts the answer where the field is. A new content
/// variant is handled by the one owner instead of by every copy of the match,
/// and cannot be silently classified as a leaf here.
pub fn walk_code_switch_spans<'a>(
    content: &'a [UtteranceContent],
    f: &mut impl FnMut(&'a CodeSwitchSpan),
) {
    for item in content {
        visit_code_switch_structure(item.structure(), f);
    }
}

/// Emit the span a classified item opens, then descend into what it encloses.
///
/// The whole traversal, written once for both content enums: they classify into
/// the same [`ContentStructure`], so there is no second copy to disagree.
fn visit_code_switch_structure<'a>(
    structure: ContentStructure<'a>,
    f: &mut impl FnMut(&'a CodeSwitchSpan),
) {
    if let Some(span) = LanguageScope::selected_by(structure.scoped_annotations()) {
        f(span);
    }
    if let Some(enclosed) = structure.enclosed() {
        for item in &enclosed.content {
            visit_code_switch_structure(item.structure(), f);
        }
    }
}

/// Visit word-like leaves until the callback returns [`ControlFlow::Break`].
///
/// Uses the same domain gating, leaf order and recursive descent as [`walk_words`].
/// A break propagates immediately through enclosing groups and annotations,
/// carrying the callback's result without visiting subsequent leaves or boundaries.
/// A completed walk returns [`ControlFlow::Continue`].
pub fn try_walk_words<'a, B>(
    content: &'a [UtteranceContent],
    domain: Option<TierDomain>,
    f: &mut impl FnMut(WordItem<'a>) -> ControlFlow<B>,
) -> ControlFlow<B> {
    try_walk_words_scoped(content, domain, &mut |item, _scope| f(item))
}

/// Visit program-selected words with the shared source-order traversal.
pub fn visit_counted_words<'a>(
    content: &'a [UtteranceContent],
    policy: CountingPolicy,
    mut visit: impl FnMut(&'a Word),
) {
    let mut consider = |word: &'a Word| {
        if policy.treatment(word.authored_role()) == WordInclusion::Include {
            visit(word);
        }
    };
    let _: ControlFlow<Infallible> = walk_words_in_scope(
        content,
        WordWalkMode::Counting(policy.retraced),
        LanguageScope::Utterance,
        &mut |step| {
            match step {
                BoundedWordStep::Leaf(WordItem::Word(word), _) => consider(word),
                BoundedWordStep::Leaf(WordItem::ReplacedWord(replaced), _) => {
                    match policy.replacement {
                        ReplacementCounting::Original => consider(&replaced.word),
                        ReplacementCounting::Target => {
                            for word in &replaced.replacement.words {
                                consider(word);
                            }
                        }
                    }
                }
                BoundedWordStep::Leaf(WordItem::Separator(_), _) | BoundedWordStep::Boundary => {}
            }
            ControlFlow::Continue(())
        },
    );
}
