//! Canonical admission and source-payload selection for every positional domain.
#![deny(clippy::wildcard_enum_match_arm)]

use super::super::descent::{Descent, descend_for, excluded_by_annotations};
use super::super::measurement::{Mor, Sin};
use super::super::position_word::{SelectedWord, WordSource};
use super::super::positions::{AlignablePosition, PositionDomain, PositionLeaf};
use super::MorAlignableWordCount;
use std::convert::Infallible;
use std::ops::ControlFlow;

use crate::ContentStructure;
use crate::model::{BracketedContent, BracketedItem, MainTier, ReplacedWord, UtteranceContent};

/// The part of a source item shared by every positional traversal.
enum PositionSource<'a> {
    Member(PositionMember<'a>),
    Container(ContentStructure<'a>),
    Irrelevant,
}

#[derive(Clone, Copy)]
enum PositionMember<'a> {
    Word(WordSource<'a>),
    Replacement(&'a ReplacedWord),
    Leaf(PositionLeaf<'a>),
}

impl<'a> PositionSource<'a> {
    fn main(item: &'a UtteranceContent) -> Self {
        use PositionMember::{Leaf, Replacement, Word};
        match item {
            UtteranceContent::Word(word) => Self::Member(Word(WordSource::Plain(word))),
            UtteranceContent::AnnotatedWord(word) => {
                Self::Member(Word(WordSource::Annotated(word)))
            }
            UtteranceContent::ReplacedWord(replaced) => Self::Member(Replacement(replaced)),
            UtteranceContent::Group(_)
            | UtteranceContent::AnnotatedGroup(_)
            | UtteranceContent::PhoGroup(_)
            | UtteranceContent::SinGroup(_)
            | UtteranceContent::Quotation(_)
            | UtteranceContent::AnnotatedQuotation(_)
            | UtteranceContent::Retrace(_)
            | UtteranceContent::AnnotatedRetrace(_) => Self::Container(item.structure()),
            UtteranceContent::Separator(separator) => {
                Self::Member(Leaf(PositionLeaf::Separator(separator)))
            }
            UtteranceContent::Pause(pause) => Self::Member(Leaf(PositionLeaf::Pause(pause))),
            UtteranceContent::Action(action) => Self::Member(Leaf(PositionLeaf::Action(action))),
            UtteranceContent::AnnotatedAction(action) => {
                Self::Member(Leaf(PositionLeaf::AnnotatedAction(action)))
            }
            UtteranceContent::Event(_)
            | UtteranceContent::AnnotatedEvent(_)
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
            | UtteranceContent::OtherSpokenEvent(_) => Self::Irrelevant,
        }
    }

    fn bracketed(item: &'a BracketedItem) -> Self {
        use PositionMember::{Leaf, Replacement, Word};
        match item {
            BracketedItem::Word(word) => Self::Member(Word(WordSource::Plain(word))),
            BracketedItem::AnnotatedWord(word) => Self::Member(Word(WordSource::Annotated(word))),
            BracketedItem::ReplacedWord(replaced) => Self::Member(Replacement(replaced)),
            BracketedItem::Group(_)
            | BracketedItem::AnnotatedGroup(_)
            | BracketedItem::PhoGroup(_)
            | BracketedItem::SinGroup(_)
            | BracketedItem::Quotation(_)
            | BracketedItem::AnnotatedQuotation(_)
            | BracketedItem::Retrace(_)
            | BracketedItem::AnnotatedRetrace(_) => Self::Container(item.structure()),
            BracketedItem::Separator(separator) => {
                Self::Member(Leaf(PositionLeaf::Separator(separator)))
            }
            BracketedItem::Pause(pause) => Self::Member(Leaf(PositionLeaf::Pause(pause))),
            // A bracketed action occupies no sign position. A main-tier
            // action can occupy one, as admitted above.
            BracketedItem::Action(_)
            | BracketedItem::AnnotatedAction(_)
            | BracketedItem::Event(_)
            | BracketedItem::AnnotatedEvent(_)
            | BracketedItem::OrphanAnnotation(_)
            | BracketedItem::Unreadable(_)
            | BracketedItem::Freecode(_)
            | BracketedItem::OverlapPoint(_)
            | BracketedItem::InternalBullet(_)
            | BracketedItem::LongFeatureBegin(_)
            | BracketedItem::LongFeatureEnd(_)
            | BracketedItem::UnderlineBegin(_)
            | BracketedItem::UnderlineEnd(_)
            | BracketedItem::NonvocalBegin(_)
            | BracketedItem::NonvocalEnd(_)
            | BracketedItem::NonvocalSimple(_)
            | BracketedItem::OtherSpokenEvent(_) => Self::Irrelevant,
        }
    }

    fn visit<D: PositionDomain, B>(
        self,
        domain: D,
        sink: &mut impl FnMut(AlignablePosition<'a, D>) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        match self {
            Self::Member(member) => member.visit(domain, sink),
            Self::Container(structure) => match descend_for::<D>(structure) {
                Descent::Into(entered) => walk_alignable_bracketed(entered.content(), domain, sink),
                Descent::Atomic(unit) => sink(AlignablePosition::Atomic(unit)),
                Descent::Excluded => ControlFlow::Continue(()),
            },
            Self::Irrelevant => ControlFlow::Continue(()),
        }
    }
}

impl<'a> PositionMember<'a> {
    fn visit<D: PositionDomain, B>(
        self,
        domain: D,
        sink: &mut impl FnMut(AlignablePosition<'a, D>) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        match self {
            Self::Word(word) => walk_alignable_word(word, domain, sink),
            Self::Replacement(replaced) => walk_alignable_replaced_word(replaced, domain, sink),
            Self::Leaf(leaf) => D::emit_leaf(leaf, sink),
        }
    }
}

/// Walk one main-tier item through one domain.
pub(super) fn walk_alignable_item<'a, D: PositionDomain, B>(
    item: &'a UtteranceContent,
    domain: D,
    sink: &mut impl FnMut(AlignablePosition<'a, D>) -> ControlFlow<B>,
) -> ControlFlow<B> {
    PositionSource::main(item).visit(domain, sink)
}

/// Walk bracketed content through one domain in document order.
pub(super) fn walk_alignable_bracketed<'a, D: PositionDomain, B>(
    content: &'a BracketedContent,
    domain: D,
    sink: &mut impl FnMut(AlignablePosition<'a, D>) -> ControlFlow<B>,
) -> ControlFlow<B> {
    for item in &content.content {
        PositionSource::bracketed(item).visit(domain, sink)?;
    }
    ControlFlow::Continue(())
}

/// Both independently judged populations from one immutable main tier.
pub(crate) struct MorphologyAndSignPositions<'a> {
    main: &'a MainTier,
    counts: JointCounts,
}

impl<'a> MorphologyAndSignPositions<'a> {
    pub(crate) fn observe(main: &'a MainTier) -> Self {
        let mut counts = JointCounts::default();
        for item in &main.content.content {
            counts.record(PositionSource::main(item));
        }
        Self { main, counts }
    }

    pub(crate) const fn main(&self) -> &'a MainTier {
        self.main
    }

    pub(crate) const fn morphology(&self) -> MorAlignableWordCount {
        MorAlignableWordCount::new(self.counts.morphology)
    }

    pub(crate) const fn signs(&self) -> usize {
        self.counts.signs
    }
}

#[derive(Default)]
struct JointCounts {
    morphology: usize,
    signs: usize,
}

impl JointCounts {
    fn record(&mut self, input: PositionSource<'_>) {
        match input {
            PositionSource::Member(member) => {
                let ControlFlow::Continue(()) = member.visit(Mor, &mut |_| {
                    self.morphology += 1;
                    ControlFlow::<Infallible>::Continue(())
                });
                let ControlFlow::Continue(()) = member.visit(Sin, &mut |_| {
                    self.signs += 1;
                    ControlFlow::<Infallible>::Continue(())
                });
            }
            PositionSource::Container(container) => self.record_container(container),
            PositionSource::Irrelevant => {}
        }
    }

    fn record_container(&mut self, source: ContentStructure<'_>) {
        let morphology = descend_for::<Mor>(source).entered();
        let signs = match descend_for::<Sin>(source) {
            Descent::Into(entered) => Some(entered),
            Descent::Atomic(_) => {
                self.signs += 1;
                None
            }
            Descent::Excluded => None,
        };
        match (morphology, signs) {
            (Some(both), Some(_)) => {
                // The two admissions came from the same structural
                // input. Their entered content is the same owner.
                for item in &both.content().content {
                    self.record(PositionSource::bracketed(item));
                }
            }
            (Some(only), None) => {
                let ControlFlow::Continue(()) =
                    walk_alignable_bracketed(only.content(), Mor, &mut |_| {
                        self.morphology += 1;
                        ControlFlow::<Infallible>::Continue(())
                    });
            }
            (None, Some(only)) => {
                let ControlFlow::Continue(()) =
                    walk_alignable_bracketed(only.content(), Sin, &mut |_| {
                        self.signs += 1;
                        ControlFlow::<Infallible>::Continue(())
                    });
            }
            (None, None) => {}
        }
    }
}

/// A word position, unless its own scoped annotations exclude it from the
/// domain or the membership rule does.
fn walk_alignable_word<'a, D: PositionDomain, B>(
    word: WordSource<'a>,
    _domain: D,
    sink: &mut impl FnMut(AlignablePosition<'a, D>) -> ControlFlow<B>,
) -> ControlFlow<B> {
    // A word carries its own scoped annotations exactly as a group does, and
    // the exclusion question is the same one, so it asks the same owner.
    if excluded_by_annotations(word.annotations(), D::DOMAIN) {
        return ControlFlow::Continue(());
    }
    let Some(selected) = SelectedWord::<D>::admit(word) else {
        return ControlFlow::Continue(());
    };
    sink(AlignablePosition::Word(D::authored_word(selected)))
}

/// A replaced word's positions after replacement/retrace rules.
///
/// `%mor` aligns to the replacement words when present, because morphology
/// follows the corrected transcript slot; `%pho` and `%sin` align to the
/// original word (what was actually spoken or produced), at most once
/// whatever the replacement holds.
fn walk_alignable_replaced_word<'a, D: PositionDomain, B>(
    entry: &'a ReplacedWord,
    _domain: D,
    sink: &mut impl FnMut(AlignablePosition<'a, D>) -> ControlFlow<B>,
) -> ControlFlow<B> {
    if excluded_by_annotations(&entry.scoped_annotations, D::DOMAIN) {
        return ControlFlow::Continue(());
    }
    D::emit_replaced(entry, sink)
}
