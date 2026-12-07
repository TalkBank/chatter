//! Borrowed phonological and sign positions from the canonical domain walk.

use super::super::positions::SignAction;
use super::{AlignablePosition, Pho, Sin, walk_indexed_positions};
use std::{convert::Infallible, ops::ControlFlow};

use crate::alignment::MainWordIndex;
use crate::model::{ChatWriter, UtteranceContent, WriteChat};

/// One phonological main-tier slot, including atomic groups and standalone pauses.
/// Its private constructor retains the source payload selected by domain policy.
#[derive(Clone, Copy)]
pub struct PhoPosition<'main> {
    index: MainWordIndex,
    position: AlignablePosition<'main, Pho>,
}

impl<'a> PhoPosition<'a> {
    /// Index in the complete phonological sequence, including pauses.
    #[must_use]
    pub const fn index(&self) -> MainWordIndex {
        self.index
    }

    /// Source geometry of the selected lexical, grouped or pause payload.
    #[must_use]
    pub const fn location(&self) -> crate::Location {
        match &self.position {
            AlignablePosition::Word(word) => word.location(),
            AlignablePosition::Atomic(group) => group.location,
            AlignablePosition::Other(pause) => pause.location,
        }
    }

    /// The selected spelling used in an alignment table. Lexical cells omit
    /// scoped annotations, while groups and pauses keep their CHAT form.
    pub fn alignment_text(self) -> impl WriteChat + 'a {
        AlignmentText(self)
    }
}

struct AlignmentText<P>(P);

impl WriteChat for AlignmentText<PhoPosition<'_>> {
    fn write_chat<W: ChatWriter>(&self, writer: &mut W) -> Result<(), W::Error> {
        match &self.0.position {
            AlignablePosition::Word(word) => word.word().write_chat(writer),
            AlignablePosition::Atomic(group) => group.write_chat(writer),
            AlignablePosition::Other(pause) => pause.write_chat(writer),
        }
    }
}

impl WriteChat for PhoPosition<'_> {
    fn write_chat<W: ChatWriter>(&self, writer: &mut W) -> Result<(), W::Error> {
        match &self.position {
            AlignablePosition::Word(word) => word.write_chat(writer),
            AlignablePosition::Atomic(group) => group.write_chat(writer),
            AlignablePosition::Other(pause) => pause.write_chat(writer),
        }
    }
}

/// Visit complete phonological slots once. Words inside an atomic group share
/// its slot, while every admitted pause occupies a slot of its own.
pub fn visit_pho_positions<'main>(
    content: &'main [UtteranceContent],
    sink: &mut impl FnMut(PhoPosition<'main>),
) {
    let ControlFlow::Continue(()) = try_visit_pho_positions(content, &mut |position| {
        sink(position);
        ControlFlow::<Infallible>::Continue(())
    });
}

/// Visit canonical PHO positions until the callback returns a borrowed result.
///
/// Break propagates through replacements and enclosing groups without visiting the tail.
/// Full completion retains the same membership and numbering as [`visit_pho_positions`].
pub fn try_visit_pho_positions<'main, B>(
    content: &'main [UtteranceContent],
    sink: &mut impl FnMut(PhoPosition<'main>) -> ControlFlow<B>,
) -> ControlFlow<B> {
    walk_indexed_positions(content, Pho, &mut |index, position| {
        sink(PhoPosition { index, position })
    })
}

/// One sign-domain main-tier slot, retaining its atomic group or lexical/action payload.
#[derive(Clone, Copy)]
pub struct SinPosition<'main> {
    index: MainWordIndex,
    position: AlignablePosition<'main, Sin>,
}

impl<'a> SinPosition<'a> {
    /// Index in the complete sign sequence.
    #[must_use]
    pub const fn index(&self) -> MainWordIndex {
        self.index
    }

    /// Source geometry of this domain's selected payload.
    #[must_use]
    pub const fn location(&self) -> crate::Location {
        match &self.position {
            AlignablePosition::Word(word) => word.location(),
            AlignablePosition::Atomic(group) => group.location,
            AlignablePosition::Other(SignAction::Plain(action)) => action.location,
            AlignablePosition::Other(SignAction::Annotated(action)) => action.location,
        }
    }

    /// The selected spelling used in an alignment table. Lexical cells omit
    /// scoped annotations, while groups and actions keep their CHAT form.
    pub fn alignment_text(self) -> impl WriteChat + 'a {
        AlignmentText(self)
    }
}

impl WriteChat for AlignmentText<SinPosition<'_>> {
    fn write_chat<W: ChatWriter>(&self, writer: &mut W) -> Result<(), W::Error> {
        match &self.0.position {
            AlignablePosition::Word(word) => word.word().write_chat(writer),
            AlignablePosition::Atomic(group) => group.write_chat(writer),
            AlignablePosition::Other(SignAction::Plain(action)) => action.write_chat(writer),
            AlignablePosition::Other(SignAction::Annotated(action)) => action.write_chat(writer),
        }
    }
}

impl WriteChat for SinPosition<'_> {
    fn write_chat<W: ChatWriter>(&self, writer: &mut W) -> Result<(), W::Error> {
        match &self.position {
            AlignablePosition::Word(word) => word.write_chat(writer),
            AlignablePosition::Atomic(group) => group.write_chat(writer),
            AlignablePosition::Other(SignAction::Plain(action)) => action.write_chat(writer),
            AlignablePosition::Other(SignAction::Annotated(action)) => action.write_chat(writer),
        }
    }
}

/// Visit selected sign payloads once, retaining canonical membership and order.
pub fn visit_sin_positions<'main>(
    content: &'main [UtteranceContent],
    sink: &mut impl FnMut(SinPosition<'main>),
) {
    let ControlFlow::Continue(()) = try_visit_sin_positions(content, &mut |position| {
        sink(position);
        ControlFlow::<Infallible>::Continue(())
    });
}

/// Visit canonical SIN positions until the callback returns a borrowed result.
///
/// Break propagates through replacements and enclosing groups without visiting the tail.
/// Full completion retains the same membership and numbering as [`visit_sin_positions`].
pub fn try_visit_sin_positions<'main, B>(
    content: &'main [UtteranceContent],
    sink: &mut impl FnMut(SinPosition<'main>) -> ControlFlow<B>,
) -> ControlFlow<B> {
    walk_indexed_positions(content, Sin, &mut |index, position| {
        sink(SinPosition { index, position })
    })
}
