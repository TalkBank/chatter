//! Content tree walkers for traversing [`UtteranceContent`] and [`BracketedItem`].
//!
//! Centralizes the recursive traversal of [`UtteranceContent`] (24 variants) and
//! [`BracketedItem`] (22 variants) so callers provide only item-handling logic.
//! Container gating is owned by `helpers::descent`, once, for every traversal
//! in the crate rather than only for the walkers here. It used to be written
//! once per container VARIANT per walker, and it drifted; that module's header
//! has the account.
//!
//! # Walkers
//!
//! - [`walk_content`] / [`walk_content_mut`], emit ALL non-container items
//! - [`walk_words`] / [`walk_words_mut`], convenience filter for word-like items only
//! - [`try_walk_words`], the same descent with a carried early-exit result
//! - [`walk_words_scoped`], the same leaves with their code-switch scope
//!
//! `walk_content_mut`, `try_walk_words`, `walk_code_switch_spans` and
//! `visit_counted_words` live in `tool_walks`: only the transforms,
//! `chatter clean` and tests call them. `walk_words_mut` stays here, since
//! parsing runs it (CA omission normalization on both backends).
//! - [`walk_words_bounded`], the descent `walk_words_scoped` runs, which also
//!   reports a [`BoundedWordStep::Boundary`] at every scope edge and wherever a
//!   non-leaf item or excluded content stood
//!
// The sibling gating modules (`count.rs`, `overlap.rs`) carry this and these
// depend on exhaustiveness harder than either: a new container variant that
// lands in the wrong arm here silently stops eight walkers descending.
#![deny(clippy::wildcard_enum_match_arm)]

use std::{convert::Infallible, ops::ControlFlow};

use crate::alignment::helpers::domain::TierDomain;
use crate::model::{
    Action, BulletState, Event, Freecode, LongFeatureBegin, LongFeatureEnd, NonvocalBegin,
    NonvocalEnd, NonvocalSimple, OtherSpokenEvent, OverlapPoint, Pause, ReplacedWord, Separator,
    UnderlineMarker, UtteranceContent, Word,
};

// `bracketed` holds the bracketed-content recursors, split out to keep this
// file browseable. The rule deciding whether a traversal enters a container
// at all lives one level up, in `helpers::descent`, because `count.rs` needs
// it too and needs the outcome this module's walkers discard.
mod bracketed;
use super::descent::{descend, excluded_by_annotations};
use bracketed::try_walk_bracketed_content;

// ---------------------------------------------------------------------------
// ContentItem, every non-container item
// ---------------------------------------------------------------------------

/// Every non-container content item visited during in-order traversal.
/// Groups are descended into transparently. Annotated wrappers are
/// unwrapped to expose the inner item.
pub enum ContentItem<'a> {
    /// Plain word or inner word of an `AnnotatedWord`.
    Word(&'a Word),
    /// Replaced word (`word [: replacement]`).
    ReplacedWord(&'a ReplacedWord),
    /// Separator (comma, tag, vocative, etc.).
    Separator(&'a Separator),
    /// Sound event (`&=laughs`) or inner event of an `AnnotatedEvent`.
    Event(&'a Event),
    /// Pause (`(.)`, `(..)`, `(...)`, or timed).
    Pause(&'a Pause),
    /// Action (`&%action`) or inner action of an `AnnotatedAction`.
    Action(&'a Action),
    /// CA overlap boundary marker.
    OverlapPoint(&'a OverlapPoint),
    /// Other-speaker spoken event (`&*SPK:word`).
    OtherSpokenEvent(&'a OtherSpokenEvent),
    /// Freecode inline annotation (`[^ comment]`).
    Freecode(&'a Freecode),
    /// Rejected annotation without a host.
    OrphanAnnotation(&'a crate::model::OrphanAnnotation),
    /// A stretch that could not be read, kept as written.
    Unreadable(&'a crate::model::UnreadableContent),
    /// Internal timing bullet (mid-utterance media timestamp).
    InternalBullet(&'a BulletState),
    /// Long feature scope begin (`&{l=LABEL`).
    LongFeatureBegin(&'a LongFeatureBegin),
    /// Long feature scope end (`&}l=LABEL`).
    LongFeatureEnd(&'a LongFeatureEnd),
    /// Underline begin marker.
    UnderlineBegin(&'a UnderlineMarker),
    /// Underline end marker.
    UnderlineEnd(&'a UnderlineMarker),
    /// Nonvocal scope begin (`&{n=LABEL`).
    NonvocalBegin(&'a NonvocalBegin),
    /// Nonvocal scope end (`&}n=LABEL`).
    NonvocalEnd(&'a NonvocalEnd),
    /// Simple nonvocal marker (`&{n=LABEL}`).
    NonvocalSimple(&'a NonvocalSimple),
}

// ---------------------------------------------------------------------------
// WordItem, word-like leaf items only
// ---------------------------------------------------------------------------

/// Word-like leaf item yielded by [`walk_words`].
///
/// A word-like content item visited during in-order traversal.
/// Groups are descended into transparently. `AnnotatedWord` is unwrapped.
pub enum WordItem<'a> {
    /// A word (bare or unwrapped from `AnnotatedWord`).
    Word(&'a Word),
    /// Replaced word (`word [: replacement]`).
    ReplacedWord(&'a ReplacedWord),
    /// Separator (comma, tag, vocative, etc.).
    Separator(&'a Separator),
}

/// Mutable version of [`WordItem`].
pub enum WordItemMut<'a> {
    /// Mutable word reference.
    Word(&'a mut Word),
    /// Mutable replaced word reference.
    ReplacedWord(&'a mut ReplacedWord),
    /// Mutable separator reference.
    Separator(&'a mut Separator),
}

impl<'a> WordItem<'a> {
    /// Visit the words this item holds, in the order the model reads them:
    /// a word, or a replaced word and then each of its replacement words; a
    /// separator holds none.
    pub fn for_each_word(self, mut visit: impl FnMut(&'a Word)) {
        match self {
            Self::Word(word) => visit(word),
            Self::ReplacedWord(replaced) => {
                visit(&replaced.word);
                for word in &replaced.replacement.words {
                    visit(word);
                }
            }
            Self::Separator(_) => {}
        }
    }
}

impl WordItemMut<'_> {
    /// Visit, mutably, the words this item holds, in the same order as
    /// [`WordItem::for_each_word`].
    pub fn for_each_word(self, mut visit: impl FnMut(&mut Word)) {
        match self {
            Self::Word(word) => visit(word),
            Self::ReplacedWord(replaced) => {
                visit(&mut replaced.word);
                for word in &mut replaced.replacement.words {
                    visit(word);
                }
            }
            Self::Separator(_) => {}
        }
    }
}

// ---------------------------------------------------------------------------
// walk_content, emit ALL non-container items
// ---------------------------------------------------------------------------

/// Walk utterance content and call `f` for every non-container item.
///
/// Containers are descended into transparently and annotated wrappers are
/// unwrapped to expose the inner item. Which containers `domain` enters is
/// `descent`'s to state, and is deliberately not restated here.
pub fn walk_content<'a>(
    content: &'a [UtteranceContent],
    domain: Option<TierDomain>,
    f: &mut impl FnMut(ContentItem<'a>),
) {
    let ControlFlow::Continue(()) = try_walk_content(content, domain, &mut |item| {
        f(item);
        ControlFlow::<Infallible>::Continue(())
    });
}

/// Walk the canonical content leaves until the callback carries a result out.
///
/// A break propagates through every enclosing container without visiting its
/// later leaves. A complete walk has the same domain selection and ordering as
/// [`walk_content`].
pub fn try_walk_content<'a, B>(
    content: &'a [UtteranceContent],
    domain: Option<TierDomain>,
    f: &mut impl FnMut(ContentItem<'a>) -> ControlFlow<B>,
) -> ControlFlow<B> {
    for item in content {
        match item {
            UtteranceContent::Word(word) => {
                f(ContentItem::Word(word))?;
            }
            UtteranceContent::AnnotatedWord(annotated) => {
                // Single-word retraces (e.g. `cup [/]`) are AnnotatedWord with
                // retrace annotations, skip them in the Mor domain just like
                // multi-word AnnotatedGroup retraces.
                if !excluded_by_annotations(&annotated.scoped_annotations, domain) {
                    f(ContentItem::Word(&annotated.inner))?;
                }
            }
            UtteranceContent::ReplacedWord(replaced) => {
                f(ContentItem::ReplacedWord(replaced))?;
            }
            UtteranceContent::Separator(sep) => {
                f(ContentItem::Separator(sep))?;
            }
            UtteranceContent::Event(event) => {
                f(ContentItem::Event(event))?;
            }
            UtteranceContent::AnnotatedEvent(annotated) => {
                f(ContentItem::Event(&annotated.inner))?;
            }
            UtteranceContent::Pause(pause) => {
                f(ContentItem::Pause(pause))?;
            }
            UtteranceContent::Action(action) => {
                f(ContentItem::Action(action))?;
            }
            UtteranceContent::AnnotatedAction(annotated) => {
                f(ContentItem::Action(&annotated.inner))?;
            }
            UtteranceContent::OrphanAnnotation(raw) => f(ContentItem::OrphanAnnotation(raw))?,
            UtteranceContent::Unreadable(stretch) => f(ContentItem::Unreadable(stretch))?,
            UtteranceContent::Freecode(fc) => {
                f(ContentItem::Freecode(fc))?;
            }
            UtteranceContent::OverlapPoint(op) => {
                f(ContentItem::OverlapPoint(op))?;
            }
            UtteranceContent::InternalBullet(bullet) => {
                f(ContentItem::InternalBullet(bullet))?;
            }
            UtteranceContent::LongFeatureBegin(lfb) => {
                f(ContentItem::LongFeatureBegin(lfb))?;
            }
            UtteranceContent::LongFeatureEnd(lfe) => {
                f(ContentItem::LongFeatureEnd(lfe))?;
            }
            UtteranceContent::UnderlineBegin(marker) => {
                f(ContentItem::UnderlineBegin(marker))?;
            }
            UtteranceContent::UnderlineEnd(marker) => {
                f(ContentItem::UnderlineEnd(marker))?;
            }
            UtteranceContent::NonvocalBegin(nv) => {
                f(ContentItem::NonvocalBegin(nv))?;
            }
            UtteranceContent::NonvocalEnd(nv) => {
                f(ContentItem::NonvocalEnd(nv))?;
            }
            UtteranceContent::NonvocalSimple(nv) => {
                f(ContentItem::NonvocalSimple(nv))?;
            }
            UtteranceContent::OtherSpokenEvent(ose) => {
                f(ContentItem::OtherSpokenEvent(ose))?;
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
                if let Some(into) = descend(item.structure(), domain).entered() {
                    try_walk_bracketed_content(into.content(), domain, f)?;
                }
            }
        }
    }
    ControlFlow::Continue(())
}

mod words;
pub use words::{
    BoundedWordStep, LanguageScope, try_walk_words_scoped, walk_words, walk_words_bounded,
    walk_words_mut, walk_words_scoped,
};

// The walkers only the transforms, `chatter clean` and tests call, apart from
// the language path (see the module's header).
mod tool_walks;
pub use tool_walks::{
    ContentItemMut, try_walk_words, visit_counted_words, walk_code_switch_spans, walk_content_mut,
};
use words::{annotated_word_steps, container_steps, replaced_word_steps};
