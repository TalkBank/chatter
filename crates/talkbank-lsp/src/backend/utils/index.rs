//! Immutable source ownership and borrowing views of its line geometry.
//!
//! The line table is the model's: [`talkbank_model::IndexedSource`] owns a
//! revision's text and its [`talkbank_model::LineMap`], and
//! [`talkbank_model::SourceIndex`] reads lines from it. This module adds
//! only what the protocol needs on top: UTF-16 columns.

use super::{ResolvedPosition, boundary_offset, position_on_line, resolve_column, resolve_on};
use std::sync::Arc;
use talkbank_model::{IndexedSource, PhysicalLine, SourceIndex};
use tower_lsp::lsp_types::Position;

/// The immutable source and its lazily completed line geometry have one owner.
/// Editor revisions and analysis share this source owner without a reference
/// from analysis back to the editor's analysis cell.
pub(crate) struct SourceCoordinates(IndexedSource<Arc<str>>);

impl SourceCoordinates {
    pub(crate) fn new(source: Arc<str>) -> Arc<Self> {
        Arc::new(Self(IndexedSource::new(source)))
    }

    pub(crate) fn source(&self) -> &str {
        self.0.source()
    }

    /// The native parser receives the same allocation used by coordinate admission.
    pub(crate) fn source_arc(&self) -> Arc<str> {
        Arc::clone(self.0.owner())
    }

    /// Borrow completed geometry. Initialization reads this owner's exact source.
    pub(crate) fn index(&self) -> LineIndex<'_> {
        LineIndex(self.0.index())
    }
}

/// Source-bound line geometry with protocol (UTF-16) positions. Revision
/// views borrow their owner's table; standalone input builds its own.
pub struct LineIndex<'source>(SourceIndex<'source>);

impl<'source> LineIndex<'source> {
    /// Admit standalone source geometry once in O(n) time.
    pub fn new(text: &'source str) -> Self {
        Self(SourceIndex::new(text))
    }

    /// The original source, which cannot be replaced beside this geometry.
    pub fn source(&self) -> &'source str {
        self.0.source()
    }

    /// Find the line in O(log n), then count UTF-16 units through the byte offset.
    pub fn offset_to_position(&self, offset: usize) -> Position {
        self.position_and_line(offset).0
    }

    /// Resolve a wire position through this same completed geometry.
    pub fn position_to_offset(&self, position: Position) -> usize {
        match self.resolve_position(position) {
            ResolvedPosition::Existing(column) => column.offset,
            ResolvedPosition::MissingLine(offset) => offset,
        }
    }

    fn resolve_position(&self, position: Position) -> ResolvedPosition {
        resolve_on(self.line(position.line), self.source(), position)
    }

    /// The line at zero-based protocol `row`, terminator excluded.
    pub(crate) fn line(&self, row: u32) -> Option<PhysicalLine<'source>> {
        self.0.line(row as usize)
    }

    /// The lines from row `first` through the line holding `offset`.
    pub(crate) fn lines_through(
        &self,
        first: usize,
        offset: usize,
    ) -> impl Iterator<Item = PhysicalLine<'source>> + '_ {
        self.0.lines_through(first, offset)
    }

    /// Retain the selected actual line and its clamped UTF-8 column boundary.
    /// An absent row is refused before a cursor or prefix can be constructed.
    pub(crate) fn line_cursor(&self, position: Position) -> Option<LineCursor<'source>> {
        let line = self.line(position.line)?;
        let column = resolve_column(line, position.character);
        Some(LineCursor {
            line,
            offset: column.offset,
            position: Position::new(position.line, column.units),
        })
    }

    pub(crate) fn position_and_line(&self, offset: usize) -> (Position, &'source str) {
        let offset = boundary_offset(self.source(), offset);
        let (row, line) = self.0.line_containing(offset);
        (position_on_line(row, line, offset), line.text())
    }

    /// Refuse interior UTF-8/CRLF offsets and unrepresentable protocol positions.
    pub(crate) fn exact_position_and_line(
        &self,
        offset: usize,
    ) -> Option<(Position, &'source str)> {
        let cursor = self.exact_cursor(offset)?;
        Some((cursor.position(), cursor.line.text()))
    }

    /// Carry an exact protocol position together with its originating line.
    pub(crate) fn exact_cursor(&self, offset: usize) -> Option<LineCursor<'source>> {
        let (row, line) = self.0.line_containing(offset);
        let prefix = line.text().get(..offset.checked_sub(line.start())?)?;
        Some(LineCursor {
            line,
            offset,
            position: Position {
                line: u32::try_from(row).ok()?,
                character: u32::try_from(prefix.encode_utf16().count()).ok()?,
            },
        })
    }

    /// Zero-based protocol line, including the final empty line after a terminator.
    pub(crate) fn byte_to_line(&self, offset: usize) -> usize {
        self.0.line_col_of(offset).0
    }
}

/// The selected line, row and byte boundary were admitted from the same index.
#[derive(Clone, Copy)]
pub(crate) struct LineCursor<'source> {
    line: PhysicalLine<'source>,
    offset: usize,
    position: Position,
}

impl<'source> LineCursor<'source> {
    pub(crate) fn offset(self) -> usize {
        self.offset
    }
    pub(crate) fn start(self) -> usize {
        self.line.start()
    }
    pub(crate) fn prefix(self) -> &'source str {
        &self.line.text()[..self.offset - self.line.start()]
    }

    pub(crate) fn position(self) -> Position {
        self.position
    }

    /// Advance on the retained line without looking it up or rereading its prefix.
    pub(crate) fn advance_on_line(self, offset: usize) -> Option<Self> {
        let origin = self.line.start();
        let gap = self
            .line
            .text()
            .get((self.offset - origin)..offset.checked_sub(origin)?)?;
        let units = u32::try_from(gap.encode_utf16().count()).ok()?;
        Some(Self {
            offset,
            position: Position::new(
                self.position.line,
                self.position.character.checked_add(units)?,
            ),
            ..self
        })
    }
    /// Only an actual line end grants a whole-line draft capability.
    pub(crate) fn complete(self) -> Option<CompleteLine<'source>> {
        (self.offset == self.line.end()).then_some(CompleteLine {
            text: self.line.text(),
            range: tower_lsp::lsp_types::Range::new(
                Position::new(self.position.line, 0),
                self.position,
            ),
        })
    }
}

/// A whole-line draft cannot contain text beyond its admitted line end.
pub(crate) struct CompleteLine<'source> {
    text: &'source str,
    range: tower_lsp::lsp_types::Range,
}

impl<'source> CompleteLine<'source> {
    pub(crate) fn text(&self) -> &'source str {
        self.text
    }
    pub(crate) fn range(&self) -> tower_lsp::lsp_types::Range {
        self.range
    }
}
