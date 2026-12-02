//! Byte positions a token payload carries, in the lexer's own vocabulary.

/// A byte range of the lexed input, as one lexer rule matched it: a pause's
/// whole extent, or the speaker code of a speaker-qualified header.
///
/// The lexer's own position type, so the lexer depends on nothing outside
/// itself. The parser converts it to the model's span once, at its lexical
/// boundary. Only lexical admission constructs one, from the positions of a
/// single match, so `start <= end` and both lie on the input's character
/// boundaries.
///
/// Not [`crate::lexer::LexerSpan`], the `Range<usize>` paired with every
/// token: a payload position must be `Copy`, so the payloads holding one
/// (`LabelGap`, `HeaderPrefixFamily`) stay `Copy` and their accessors `const`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ByteRange {
    start: usize,
    end: usize,
}

impl ByteRange {
    /// Called only at lexical admission, with positions from one match.
    pub(crate) const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    /// The first byte of the range.
    #[must_use]
    pub const fn start(self) -> usize {
        self.start
    }

    /// The byte after the last byte of the range.
    #[must_use]
    pub const fn end(self) -> usize {
        self.end
    }
}
