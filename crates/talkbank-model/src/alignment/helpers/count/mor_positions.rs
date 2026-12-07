//! Borrowed MOR position, source spelling and location from one canonical walk.

use super::super::position_word::MorWord;
use super::super::positions::MorTagPosition;
use super::{AlignablePosition, Mor, walk_indexed_positions};
use std::{convert::Infallible, ops::ControlFlow};

use crate::alignment::MainWordIndex;
use crate::model::{ChatWriter, NonEmptyStr, UtteranceContent, Word, WriteChat};

/// A canonically selected morphology position retaining its exact source payload.
/// Private construction binds its index, lexical choice, spelling and location.
#[derive(Clone, Copy)]
pub struct MorPosition<'main> {
    index: MainWordIndex,
    payload: MorPositionPayload<'main>,
}

/// The two payloads that can occupy a main-tier morphology position.
#[derive(Clone, Copy)]
pub enum MorPositionPayload<'main> {
    /// A lexical word with its admitted cleaned text and source.
    Lexical(MorLexicalPosition<'main>),
    /// A tag separator that consumes a morphology item.
    Tag(MorTagPosition<'main>),
}

/// A word selected by the morphology walk, including editorial corrections.
#[derive(Clone, Copy)]
pub struct MorLexicalPosition<'main>(MorWord<'main>);

impl<'main> MorLexicalPosition<'main> {
    /// The exact source word chosen by the canonical walk.
    #[must_use]
    pub const fn word(self) -> &'main Word {
        self.0.selected().word()
    }

    /// Nonempty cleaned text carried from the admission edge.
    #[must_use]
    pub const fn text(self) -> NonEmptyStr<'main> {
        self.0.selected().text()
    }

    /// Location of the selected source spelling, including local annotations.
    #[must_use]
    pub const fn location(self) -> crate::Location {
        self.0.selected().location()
    }

    /// Location of the enclosing replacement when this word is a correction.
    #[must_use]
    pub const fn anchor_location(self) -> Option<crate::Location> {
        self.0.anchor_location()
    }
}

impl<'main> MorPosition<'main> {
    /// Index in the complete morphology sequence, including tag separators.
    #[must_use]
    pub const fn index(&self) -> MainWordIndex {
        self.index
    }

    /// The exact admitted lexical word or tag separator, with its source evidence.
    #[must_use]
    pub const fn payload(&self) -> MorPositionPayload<'main> {
        self.payload
    }

    /// Cleaned word text or a tag glyph, borrowed and ready for token adapters.
    #[must_use]
    pub const fn token_text(&self) -> &'main str {
        match self.payload {
            MorPositionPayload::Lexical(word) => word.text().as_str(),
            MorPositionPayload::Tag(tag) => tag.text(),
        }
    }

    /// The selected lexical word. A tag separator occupies a non-word slot.
    #[must_use]
    pub const fn word(&self) -> Option<&'main Word> {
        match self.payload {
            MorPositionPayload::Lexical(word) => Some(word.word()),
            MorPositionPayload::Tag(_) => None,
        }
    }

    /// The nonempty cleaned spelling admitted for this morphology position.
    /// A tag separator has no lexical text.
    #[must_use]
    pub const fn cleaned_word(&self) -> Option<NonEmptyStr<'main>> {
        match self.payload {
            MorPositionPayload::Lexical(word) => Some(word.text()),
            MorPositionPayload::Tag(_) => None,
        }
    }

    /// Authored replacement owner for selecting a correction from its original word.
    /// Other positions have no replacement owner.
    #[must_use]
    pub const fn anchor_location(&self) -> Option<crate::Location> {
        match self.payload {
            MorPositionPayload::Lexical(word) => word.anchor_location(),
            MorPositionPayload::Tag(_) => None,
        }
    }

    /// Location of the selected source spelling, including local word annotations.
    #[must_use]
    pub const fn location(&self) -> crate::Location {
        match self.payload {
            MorPositionPayload::Lexical(word) => word.location(),
            MorPositionPayload::Tag(tag) => tag.separator().location(),
        }
    }
}

impl WriteChat for MorPosition<'_> {
    fn write_chat<W: ChatWriter>(&self, writer: &mut W) -> Result<(), W::Error> {
        match self.payload {
            MorPositionPayload::Lexical(word) => word.0.selected().write_chat(writer),
            MorPositionPayload::Tag(tag) => writer.write_str(tag.text()),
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
        let payload = match position {
            AlignablePosition::Word(word) => MorPositionPayload::Lexical(MorLexicalPosition(word)),
            AlignablePosition::Other(tag) => MorPositionPayload::Tag(tag),
            AlignablePosition::Atomic(never) => match never {},
        };
        sink(MorPosition { index, payload })
    })
}
