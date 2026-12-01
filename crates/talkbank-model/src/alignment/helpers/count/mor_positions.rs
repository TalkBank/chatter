//! Borrowed MOR position, source spelling and location from one canonical walk.

use super::{AlignablePosition, Mor, walk_indexed_positions};
use std::{convert::Infallible, ops::ControlFlow};

use crate::alignment::MainWordIndex;
use crate::model::{ChatWriter, NonEmptyStr, UtteranceContent, Word, WriteChat};

/// A canonically selected morphology position retaining its exact source payload.
/// Private construction binds its index, lexical choice, spelling and location.
#[derive(Clone, Copy)]
pub struct MorPosition<'main> {
    index: MainWordIndex,
    position: AlignablePosition<'main, Mor>,
}

impl<'main> MorPosition<'main> {
    /// Index in the complete morphology sequence, including tag separators.
    #[must_use]
    pub const fn index(&self) -> MainWordIndex {
        self.index
    }

    /// The selected lexical word. A tag separator occupies a non-word slot.
    #[must_use]
    pub const fn word(&self) -> Option<&'main Word> {
        match self.position {
            AlignablePosition::Word(word) => Some(word.selected().word()),
            AlignablePosition::Atomic(never) => match never {},
            AlignablePosition::Other(_) => None,
        }
    }

    /// The nonempty cleaned spelling admitted for this morphology position.
    /// A tag separator has no lexical text.
    #[must_use]
    pub const fn cleaned_word(&self) -> Option<NonEmptyStr<'main>> {
        match self.position {
            AlignablePosition::Word(word) => Some(word.selected().text()),
            AlignablePosition::Atomic(never) => match never {},
            AlignablePosition::Other(_) => None,
        }
    }

    /// Authored replacement owner for selecting a correction from its original word.
    /// Other positions have no replacement owner.
    #[must_use]
    pub const fn anchor_location(&self) -> Option<crate::Location> {
        match self.position {
            AlignablePosition::Word(word) => word.anchor_location(),
            AlignablePosition::Atomic(never) => match never {},
            AlignablePosition::Other(_) => None,
        }
    }

    /// Location of the selected source spelling, including local word annotations.
    #[must_use]
    pub const fn location(&self) -> crate::Location {
        match self.position {
            AlignablePosition::Word(word) => word.selected().location(),
            AlignablePosition::Atomic(never) => match never {},
            AlignablePosition::Other(separator) => separator.location(),
        }
    }
}

impl WriteChat for MorPosition<'_> {
    fn write_chat<W: ChatWriter>(&self, writer: &mut W) -> Result<(), W::Error> {
        match self.position {
            AlignablePosition::Word(word) => word.selected().write_chat(writer),
            AlignablePosition::Atomic(never) => match never {},
            AlignablePosition::Other(separator) => separator.write_chat(writer),
        }
    }
}

/// Visit selected morphology payloads once, retaining canonical membership/order.
/// Completed dependent-tier alignment remains the utterance's separate evidence.
pub fn visit_mor_positions<'main>(
    content: &'main [UtteranceContent],
    sink: &mut impl FnMut(MorPosition<'main>),
) {
    let ControlFlow::Continue(()) = try_visit_mor_positions(content, &mut |position| {
        sink(position);
        ControlFlow::<Infallible>::Continue(())
    });
}

/// Visit canonical MOR positions until the callback returns a borrowed result.
///
/// Break propagates through replacements and enclosing groups without visiting the tail.
/// Full completion retains the same membership and numbering as [`visit_mor_positions`].
pub fn try_visit_mor_positions<'main, B>(
    content: &'main [UtteranceContent],
    sink: &mut impl FnMut(MorPosition<'main>) -> ControlFlow<B>,
) -> ControlFlow<B> {
    walk_indexed_positions(content, Mor, &mut |index, position| {
        sink(MorPosition { index, position })
    })
}
