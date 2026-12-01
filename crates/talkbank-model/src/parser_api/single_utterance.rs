use std::marker::PhantomData;

use super::{DocumentOmissionContext, FragmentSemanticContext};
use crate::model::{LenientChatFile, Line, Utterance};
use crate::{Location, Span};

/// Why a fragment parse's population cannot be returned by a
/// single-utterance API.
///
/// Only cardinality: whether the parse needed recovery is not this type's
/// question. A recovered parse is refused by the fragment admission around
/// the lowering ([`crate::FragmentFindings::single_utterance`]), which every
/// fragment entry point runs, so no backend decides it again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum UtteranceCardinalityError {
    /// No utterance was produced.
    #[error("No utterance found in parsed output")]
    Missing,
    /// Returning one utterance would discard another.
    #[error("Expected one utterance, but the input contains multiple utterances")]
    Multiple,
}

/// Exactly one utterance taken from a fragment's whole-file parse, with the
/// semantic options of the document it came from, inside the fragment
/// admission that made it.
///
/// Made only by [`crate::FragmentFindings::single_utterance`], and bound to
/// that admission's borrow (`'admission`): the lowering that holds it cannot
/// return it, store it past the admission or hand it to a caller, because
/// the admission's lowering closure returns a value chosen before the
/// borrow exists. It proves cardinality, not the absence of recovery: the
/// utterance may be recovered, and then the admission around the lowering
/// has an error in hand and refuses whatever the lowering returns. So a
/// `SingleUtterance` never holds a recovered utterance anywhere a caller can
/// see it.
#[derive(Debug, talkbank_derive::SpanShift)]
pub struct SingleUtterance<'admission> {
    utterance: Utterance,
    #[span_shift(skip)]
    context: DocumentOmissionContext,
    #[span_shift(skip)]
    admission: PhantomData<&'admission ()>,
}

impl<'admission> SingleUtterance<'admission> {
    /// Take the one utterance of a parsed document, retaining its effective
    /// options, and refuse absence or a second utterance. Crate-private: the
    /// file may hold a recovery, so only the fragment admission, which then
    /// refuses the lowering's value, calls this, lending its own borrow.
    pub(crate) fn from_fragment_parse(
        file: LenientChatFile,
        admission: PhantomData<&'admission ()>,
    ) -> Result<Self, UtteranceCardinalityError> {
        let (file, context) = file.into_fragment_parts();
        let mut turns = file
            .into_unrecorded_lines()
            .into_iter()
            .filter_map(|line| match line {
                Line::Utterance(utterance) => Some(*utterance),
                // The surrounding fragment admission handles any recorded recovery.
                Line::Header(_) | Line::Unreadable(_) | Line::Record(_) => None,
            });
        let utterance = turns.next().ok_or(UtteranceCardinalityError::Missing)?;
        if turns.next().is_some() {
            return Err(UtteranceCardinalityError::Multiple);
        }
        Ok(Self {
            utterance,
            context,
            admission,
        })
    }

    /// Project the tier extents into the caller's input without replacing
    /// the utterance that owns them or its document context.
    #[must_use]
    pub fn map_tier_container_spans(self, map: impl FnMut(Span) -> Span) -> Self {
        Self {
            utterance: self.utterance.map_tier_container_spans(map),
            ..self
        }
    }

    /// Apply the caller and document omission context before releasing the
    /// turn to fragment admission.
    ///
    /// # Errors
    ///
    /// The location of a standalone parenthetical requiring CA context when
    /// neither source of options supplies it.
    pub fn interpret_omissions(
        self,
        caller: &FragmentSemanticContext,
    ) -> Result<Utterance, Location> {
        self.context.interpret(self.utterance, caller)
    }
}
