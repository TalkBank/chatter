//! CHAT writing of retained dependent-tier lines.
//!
//! A retained line exists only where a parser could not read a tier of an
//! invalid file; writing it back is recovery fidelity, reached only when a
//! recovered model is written.

use super::{StructuredTierLabel, UnparsedStructuredTier, UnparsedTier, without_line_ending};

impl crate::model::WriteChat for UnparsedTier {
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        // The enclosing utterance writes the line ending. Remove only the
        // one observed ending; preserve internal continuation and malformed
        // bytes.
        w.write_str(without_line_ending(self.source()))
    }
}

impl<L: StructuredTierLabel> crate::model::WriteChat for UnparsedStructuredTier<L> {
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        self.raw.write_chat(w)
    }
}
