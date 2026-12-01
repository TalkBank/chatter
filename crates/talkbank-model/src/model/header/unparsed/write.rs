//! CHAT writing of the unparsed header states: the observed source, as it
//! was read.
//!
//! Only a recovered model of an invalid file holds these states (a parser
//! keeps a header line it could not read as one), so writing them is
//! recovery fidelity: it decides what a tool that writes a recovered model
//! back (the sanitizer, JSON-to-CHAT of such a model) emits, never whether a
//! file is valid, and no valid file reaches it.

use super::{UnparsedIDHeader, UnparsedLanguageHeader, UnparsedParticipantHeader};
use crate::model::ChatWriter;
use crate::model::header::WriteChat;

/// The observed source without the one line ending the parser's span owns:
/// the enclosing file writes the line ending. Internal continuations and
/// malformed bytes are kept as read.
fn without_line_ending(source: &str) -> &str {
    source
        .strip_suffix("\r\n")
        .or_else(|| source.strip_suffix('\n'))
        .or_else(|| source.strip_suffix('\r'))
        .unwrap_or(source)
}

impl WriteChat for UnparsedLanguageHeader {
    fn write_chat<W: ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_str(without_line_ending(self.source()))
    }
}

impl WriteChat for UnparsedParticipantHeader {
    fn write_chat<W: ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_str(without_line_ending(self.source()))
    }
}

impl WriteChat for UnparsedIDHeader {
    fn write_chat<W: ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        w.write_str(without_line_ending(self.source()))
    }
}
