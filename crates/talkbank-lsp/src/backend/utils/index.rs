//! Immutable source ownership and borrowing views of its completed line geometry.

use super::{
    ProtocolLine, ResolvedPosition, boundary_offset, position_on_line, resolve_column, split_lines,
};
use std::borrow::Cow;
use std::sync::{Arc, OnceLock};
use tower_lsp::lsp_types::Position;

/// Only splitting the original source creates this private geometry.
#[derive(Clone, Copy)]
struct LineExtent {
    start: usize,
    end: usize,
}

impl LineExtent {
    fn observed(line: ProtocolLine<'_>) -> Self {
        Self {
            start: line.start(),
            end: line.end(),
        }
    }

    fn project(self, source: &str) -> ProtocolLine<'_> {
        ProtocolLine::from_source_range(source, self.start..self.end)
    }
}

struct LineLayout {
    first: LineExtent,
    remaining: Vec<LineExtent>,
}

impl LineLayout {
    fn new(source: &str) -> Self {
        let (first, remaining) = split_lines(source);
        Self {
            first: LineExtent::observed(first),
            remaining: remaining.map(LineExtent::observed).collect(),
        }
    }
}

/// The immutable source and its lazily completed line geometry have one owner.
/// Editor revisions and analysis share this source owner without a reference
/// from analysis back to the editor's analysis cell.
pub(crate) struct SourceCoordinates {
    source: Arc<str>,
    lines: OnceLock<LineLayout>,
}

impl SourceCoordinates {
    pub(crate) fn new(source: Arc<str>) -> Arc<Self> {
        Arc::new(Self {
            source,
            lines: OnceLock::new(),
        })
    }

    pub(crate) fn source(&self) -> &str {
        &self.source
    }

    /// The native parser receives the same allocation used by coordinate admission.
    pub(crate) fn source_arc(&self) -> Arc<str> {
        Arc::clone(&self.source)
    }

    /// Borrow completed geometry. Initialization reads this owner's exact source.
    pub(crate) fn index(&self) -> LineIndex<'_> {
        let lines = self.lines.get_or_init(|| LineLayout::new(&self.source));
        LineIndex {
            text: &self.source,
            first: lines.first,
            remaining: Cow::Borrowed(&lines.remaining),
        }
    }
}

/// Source-bound line geometry. Revision views borrow their completed table.
/// Standalone input can build an independent index at its own admission edge.
pub struct LineIndex<'source> {
    text: &'source str,
    first: LineExtent,
    remaining: Cow<'source, [LineExtent]>,
}

impl<'source> LineIndex<'source> {
    /// Admit standalone source geometry once in O(n) time.
    pub fn new(text: &'source str) -> Self {
        let lines = LineLayout::new(text);
        Self {
            text,
            first: lines.first,
            remaining: Cow::Owned(lines.remaining),
        }
    }

    /// The original source, which cannot be replaced beside this geometry.
    pub fn source(&self) -> &'source str {
        self.text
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
        match self.extent(position.line) {
            Some(extent) => ResolvedPosition::Existing(resolve_column(
                extent.project(self.text),
                position.character,
            )),
            None => ResolvedPosition::MissingLine(self.text.len()),
        }
    }

    fn extent(&self, row: u32) -> Option<LineExtent> {
        if row == 0 {
            Some(self.first)
        } else {
            self.remaining.get(row as usize - 1).copied()
        }
    }

    /// Retain the selected actual line and its clamped UTF-8 column boundary.
    /// An absent row is refused before a cursor or prefix can be constructed.
    pub(crate) fn line_cursor(&self, position: Position) -> Option<LineCursor<'source>> {
        let line = self.extent(position.line)?.project(self.text);
        let column = resolve_column(line, position.character);
        Some(LineCursor {
            line,
            offset: column.offset,
            position: Position::new(position.line, column.units),
        })
    }

    pub(crate) fn position_and_line(&self, offset: usize) -> (Position, &'source str) {
        let offset = boundary_offset(self.text, offset);
        let (line, content) = self.line_at(offset);
        (position_on_line(line, content, offset), content.text())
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
        let (row, line) = self.line_at(offset);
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

    fn line_at(&self, offset: usize) -> (usize, ProtocolLine<'source>) {
        let line = self.byte_to_line(offset);
        let extent = if line == 0 {
            self.first
        } else {
            self.remaining[line - 1]
        };
        (line, extent.project(self.text))
    }

    /// Zero-based protocol line, including the final empty line after a terminator.
    pub(crate) fn byte_to_line(&self, offset: usize) -> usize {
        self.remaining.partition_point(|line| line.start <= offset)
    }
}

/// The selected line, row and byte boundary were admitted from the same index.
#[derive(Clone, Copy)]
pub(crate) struct LineCursor<'source> {
    line: ProtocolLine<'source>,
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
