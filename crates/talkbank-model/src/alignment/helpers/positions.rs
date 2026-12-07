//! Typed payloads emitted by the single positional alignment traversal.
#![deny(clippy::wildcard_enum_match_arm)]

use crate::model::dependent_tier::wor::WorSeparator;
use crate::model::{Action, Annotated, Pause, ReplacedWord, Separator, Word};

use super::count::TierPosition;
use super::descent::AtomicUnit;
use super::domain::PositionalDomain;
use super::measurement::{AtomicFor, Mor, Pho, Sin, TraversalDomain};
use super::position_word::{MorWord, SelectedWord, SpokenWord};
use super::to_chat_display_string as to_string;
use std::ops::ControlFlow;

#[derive(Clone, Copy)]
pub(super) enum PositionLeaf<'a> {
    Separator(&'a Separator),
    Pause(&'a Pause),
    Action(&'a Action),
    AnnotatedAction(&'a Annotated<Action>),
}

/// A main-tier tag separator admitted as a morphology position.
#[derive(Clone, Copy)]
pub struct MorTagPosition<'a> {
    source: &'a Separator,
    glyph: WorSeparator,
}

impl<'a> MorTagPosition<'a> {
    fn admit(source: &'a Separator) -> Option<Self> {
        let (glyph, _) = WorSeparator::from_main(source)?;
        Some(Self { source, glyph })
    }

    /// The exact separator from the main tier.
    #[must_use]
    pub const fn separator(self) -> &'a Separator {
        self.source
    }

    /// The canonical CHAT glyph, available without rendering or allocation.
    #[must_use]
    pub const fn text(self) -> &'static str {
        self.glyph.as_str()
    }
}

#[derive(Clone, Copy)]
pub(super) enum SignAction<'a> {
    Plain(&'a Action),
    Annotated(&'a Annotated<Action>),
}

/// A domain owns both leaf admission and its resulting payload type. In
/// particular, a phonology position has no representation for a sign action.
pub(super) trait PositionDomain: TraversalDomain + Copy {
    type Other<'a>;
    type Word<'a>: Copy;
    fn authored_word(word: SelectedWord<'_, Self>) -> Self::Word<'_>;
    fn display_word<'a>(word: Self::Word<'a>) -> &'a Word;
    fn emit_replaced<'a, B>(
        entry: &'a ReplacedWord,
        sink: &mut impl FnMut(AlignablePosition<'a, Self>) -> ControlFlow<B>,
    ) -> ControlFlow<B>;
    const POSITIONAL: PositionalDomain;
    /// Emit only admitted payloads; the traversal does not re-test a domain's
    /// admission result or manufacture a position for an excluded leaf.
    fn emit_leaf<'a, B>(
        leaf: PositionLeaf<'a>,
        sink: &mut impl FnMut(AlignablePosition<'a, Self>) -> ControlFlow<B>,
    ) -> ControlFlow<B>;
    fn render_atomic(atomic: AtomicFor<'_, Self>) -> TierPosition;
    fn render_other(other: Self::Other<'_>) -> TierPosition;
}

impl PositionDomain for Mor {
    type Other<'a> = MorTagPosition<'a>;
    type Word<'a> = MorWord<'a>;
    fn authored_word(word: SelectedWord<'_, Self>) -> MorWord<'_> {
        MorWord::Authored(word)
    }
    fn display_word<'a>(word: Self::Word<'a>) -> &'a Word {
        word.selected().word()
    }
    fn emit_replaced<'a, B>(
        entry: &'a ReplacedWord,
        sink: &mut impl FnMut(AlignablePosition<'a, Self>) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        for correction in MorWord::corrections(entry) {
            sink(AlignablePosition::Word(correction))?;
        }
        ControlFlow::Continue(())
    }

    const POSITIONAL: PositionalDomain = PositionalDomain::Mor;

    fn emit_leaf<'a, B>(
        leaf: PositionLeaf<'a>,
        sink: &mut impl FnMut(AlignablePosition<'a, Self>) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        match leaf {
            PositionLeaf::Separator(sep) => {
                if let Some(tag) = MorTagPosition::admit(sep) {
                    sink(AlignablePosition::Other(tag))?;
                }
            }
            PositionLeaf::Pause(_) | PositionLeaf::Action(_) | PositionLeaf::AnnotatedAction(_) => {
            }
        }
        ControlFlow::Continue(())
    }

    fn render_atomic(never: AtomicFor<'_, Self>) -> TierPosition {
        match never {}
    }

    fn render_other(tag: MorTagPosition<'_>) -> TierPosition {
        TierPosition {
            text: tag.text().to_owned(),
            description: None,
        }
    }
}

impl PositionDomain for Pho {
    type Other<'a> = &'a Pause;
    type Word<'a> = SpokenWord<'a, Self>;
    fn authored_word(word: SelectedWord<'_, Self>) -> SpokenWord<'_, Self> {
        SpokenWord::authored(word)
    }
    fn display_word<'a>(word: Self::Word<'a>) -> &'a Word {
        word.word()
    }
    fn emit_replaced<'a, B>(
        entry: &'a ReplacedWord,
        sink: &mut impl FnMut(AlignablePosition<'a, Self>) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        emit_spoken_replacement(entry, sink)
    }

    const POSITIONAL: PositionalDomain = PositionalDomain::Pho;

    fn emit_leaf<'a, B>(
        leaf: PositionLeaf<'a>,
        sink: &mut impl FnMut(AlignablePosition<'a, Self>) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        match leaf {
            PositionLeaf::Pause(pause) => sink(AlignablePosition::Other(pause))?,
            PositionLeaf::Separator(_)
            | PositionLeaf::Action(_)
            | PositionLeaf::AnnotatedAction(_) => {}
        }
        ControlFlow::Continue(())
    }

    fn render_atomic(group: AtomicFor<'_, Self>) -> TierPosition {
        render_atomic(AtomicUnit::Pho(group))
    }

    fn render_other(pause: &Pause) -> TierPosition {
        TierPosition {
            text: to_string(pause),
            description: Some("pause".to_string()),
        }
    }
}

impl PositionDomain for Sin {
    type Other<'a> = SignAction<'a>;
    type Word<'a> = SpokenWord<'a, Self>;
    fn authored_word(word: SelectedWord<'_, Self>) -> SpokenWord<'_, Self> {
        SpokenWord::authored(word)
    }
    fn display_word<'a>(word: Self::Word<'a>) -> &'a Word {
        word.word()
    }
    fn emit_replaced<'a, B>(
        entry: &'a ReplacedWord,
        sink: &mut impl FnMut(AlignablePosition<'a, Self>) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        emit_spoken_replacement(entry, sink)
    }

    const POSITIONAL: PositionalDomain = PositionalDomain::Sin;

    fn emit_leaf<'a, B>(
        leaf: PositionLeaf<'a>,
        sink: &mut impl FnMut(AlignablePosition<'a, Self>) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        match leaf {
            PositionLeaf::Action(action) => {
                sink(AlignablePosition::Other(SignAction::Plain(action)))?;
            }
            PositionLeaf::AnnotatedAction(action) => {
                sink(AlignablePosition::Other(SignAction::Annotated(action)))?;
            }
            PositionLeaf::Separator(_) | PositionLeaf::Pause(_) => {}
        }
        ControlFlow::Continue(())
    }

    fn render_atomic(group: AtomicFor<'_, Self>) -> TierPosition {
        render_atomic(AtomicUnit::Sin(group))
    }

    fn render_other(action: SignAction<'_>) -> TierPosition {
        let text = match action {
            SignAction::Plain(action) => to_string(action),
            SignAction::Annotated(action) => to_string(action),
        };
        TierPosition {
            text,
            description: Some("action".to_string()),
        }
    }
}

fn emit_spoken_replacement<'a, D, B>(
    entry: &'a ReplacedWord,
    sink: &mut impl FnMut(AlignablePosition<'a, D>) -> ControlFlow<B>,
) -> ControlFlow<B>
where
    D: PositionDomain<Word<'a> = SpokenWord<'a, D>>,
{
    if let Some(word) = SpokenWord::from_replacement(entry) {
        sink(AlignablePosition::Word(word))?;
    }
    ControlFlow::Continue(())
}

fn render_atomic(unit: AtomicUnit<'_>) -> TierPosition {
    TierPosition {
        text: unit.display_text(),
        description: Some(unit.description().to_string()),
    }
}

/// Producer-selected positions; counts and display are sinks on the same walk.
pub(super) enum AlignablePosition<'a, D: PositionDomain> {
    Word(D::Word<'a>),
    Atomic(AtomicFor<'a, D>),
    Other(D::Other<'a>),
}

impl<D: PositionDomain> AlignablePosition<'_, D> {
    pub(super) fn into_tier_position(self) -> TierPosition {
        match self {
            Self::Word(word) => TierPosition {
                text: to_string(D::display_word(word)),
                description: None,
            },
            Self::Atomic(atomic) => D::render_atomic(atomic),
            Self::Other(other) => D::render_other(other),
        }
    }
}

impl<'a, D: PositionDomain> Copy for AlignablePosition<'a, D>
where
    AtomicFor<'a, D>: Copy,
    D::Other<'a>: Copy,
{
}
impl<'a, D: PositionDomain> Clone for AlignablePosition<'a, D>
where
    AtomicFor<'a, D>: Copy,
    D::Other<'a>: Copy,
{
    fn clone(&self) -> Self {
        *self
    }
}
