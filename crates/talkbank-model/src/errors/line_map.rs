//! Byte-oriented line index used by parser and validator diagnostics.
//!
//! `LineMap` is the shared bridge between byte spans (`Span`, `DiagnosticLocation`)
//! and human-facing line/column coordinates.
//!
//! ## Coordinate model
//!
//! - Input offsets are interpreted as UTF-8 byte offsets.
//! - Returned `(line, column)` pairs are 0-indexed.
//! - A byte offset on a newline byte belongs to the preceding line.
//! - Out-of-range offsets clamp to the last known line.
//!
//! This keeps line lookups deterministic and avoids repeated O(n) scans over
//! source text in every diagnostic path.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
//!
/// Immutable index from byte offsets to line/column coordinates.
///
/// Stores the byte offset of the start of each line. Construction is a single
/// O(n) pass over the source; lookups are O(log n) via binary search.
///
/// All line/column values returned are **0-indexed**. Callers that need
/// 1-indexed values (e.g., for display) should add 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineMap {
    /// Each line's start and the end of its content (before its LF, CRLF or
    /// CR), as [`PhysicalLines`](super::PhysicalLines) split them. The first
    /// line starts at 0 and there is always at least one line.
    lines: Vec<LineBounds>,
}

/// One line's byte range in its source, terminator excluded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LineBounds {
    start: usize,
    end: usize,
}

/// Line boundaries bound to the immutable source from which they were derived.
///
/// Construct once for repeated diagnostic lookups. No source copy is retained;
/// the borrow prevents editing or dropping the source while this index is used.
/// Unlike a bare `LineMap`, this value can safely supply both text and line
/// boundaries to diagnostic enrichment.
///
/// ```
/// use talkbank_model::SourceIndex;
/// let index = SourceIndex::new("first\nsecond");
/// assert_eq!(index.line_col_of(6), (1, 0));
/// ```
///
/// ```compile_fail,E0502
/// # use talkbank_model::SourceIndex;
/// # let mut text = String::from("first\nsecond");
/// # let index = SourceIndex::new(&text);
/// text.clear();
/// # let _ = index.line_col_of(0);
/// ```
#[derive(Debug)]
pub struct SourceIndex<'source> {
    source: &'source str,
    /// Built here by [`Self::new`], or borrowed from the
    /// [`IndexedSource`] that owns this same source.
    lines: std::borrow::Cow<'source, LineMap>,
}

/// An owned source and its line map, computed on first use and kept with
/// it: `IndexedSource<NamedSource>` for a diagnostics batch that owns its file and its name,
/// `IndexedSource<Arc<str>>` for an editor revision shared between threads.
/// The map can be read only through [`Self::index`], against this source.
#[derive(Debug, Clone)]
pub struct IndexedSource<S> {
    source: S,
    lines: std::sync::OnceLock<LineMap>,
}

impl<S: AsRef<str>> IndexedSource<S> {
    /// Own `source`; its lines are split on first use.
    #[must_use]
    pub const fn new(source: S) -> Self {
        Self {
            source,
            lines: std::sync::OnceLock::new(),
        }
    }

    /// The source text.
    #[must_use]
    pub fn source(&self) -> &str {
        self.source.as_ref()
    }

    /// The owned source itself (to share an `Arc<str>` without copying it).
    #[must_use]
    pub const fn owner(&self) -> &S {
        &self.source
    }

    /// Release the source.
    #[must_use]
    pub fn into_source(self) -> S {
        self.source
    }

    /// The source's line index, borrowing the map computed once.
    #[must_use]
    pub fn index(&self) -> SourceIndex<'_> {
        SourceIndex {
            source: self.source(),
            lines: std::borrow::Cow::Borrowed(self.map()),
        }
    }

    fn map(&self) -> &LineMap {
        self.lines.get_or_init(|| LineMap::new(self.source()))
    }
}

impl<'source> SourceIndex<'source> {
    /// Build line boundaries from the borrowed source, in one O(n) pass.
    #[must_use]
    pub fn new(source: &'source str) -> Self {
        Self {
            source,
            lines: std::borrow::Cow::Owned(LineMap::new(source)),
        }
    }

    /// The line at zero-based `row`, terminator excluded, or `None` past the
    /// last line.
    #[must_use]
    pub fn line(&self, row: usize) -> Option<super::PhysicalLine<'source>> {
        let bounds = self.lines.lines.get(row)?;
        Some(super::PhysicalLine::indexed(
            self.source,
            bounds.start,
            bounds.end,
        ))
    }

    /// The zero-based row of the line holding `byte_offset`, and that line.
    /// A terminator byte belongs to the line it ends; an offset past the
    /// source belongs to the last line.
    #[must_use]
    pub fn line_containing(&self, byte_offset: usize) -> (usize, super::PhysicalLine<'source>) {
        let row = self.lines.line_of(byte_offset);
        let bounds = self.lines.lines[row];
        (
            row,
            super::PhysicalLine::indexed(self.source, bounds.start, bounds.end),
        )
    }

    /// The lines from row `first` through the line holding `byte_offset`, in
    /// order; none when `first` is already past that line.
    pub fn lines_through(
        &self,
        first: usize,
        byte_offset: usize,
    ) -> impl Iterator<Item = super::PhysicalLine<'source>> + '_ {
        let last = self.lines.line_of(byte_offset);
        // A reversed range (`first` past `last`) selects nothing.
        let rows = self.lines.lines.get(first..=last).unwrap_or_default();
        rows.iter()
            .map(|bounds| super::PhysicalLine::indexed(self.source, bounds.start, bounds.end))
    }

    /// The original immutable source, never a separately supplied replacement.
    #[must_use]
    pub const fn source(&self) -> &'source str {
        self.source
    }

    /// Zero-indexed line and byte column, with the same semantics as `LineMap`.
    #[must_use]
    pub fn line_col_of(&self, byte_offset: usize) -> (usize, usize) {
        self.lines.line_col_of(byte_offset)
    }

    /// The one-based line and byte column of `byte_offset`: the position a
    /// person reads, and the one every diagnostic wire reports.
    #[must_use]
    pub fn position_of(&self, byte_offset: usize) -> super::LineColumn {
        let (line, column) = self.lines.line_col_of(byte_offset);
        super::LineColumn::from_zero_based(line, column)
    }
}

impl LineMap {
    /// Build a `LineMap` from source text. Single O(n) pass.
    #[must_use]
    pub fn new(source: &str) -> Self {
        let lines = super::physical_lines::PhysicalLines::new(source)
            .map(|line| LineBounds {
                start: line.start(),
                end: line.end(),
            })
            .collect();
        Self { lines }
    }

    /// Return the 0-indexed line for a byte offset.
    ///
    /// Uses O(log n) binary search over line starts.
    ///
    /// Offsets beyond the source length are clamped to the last line.
    #[inline]
    #[must_use]
    pub fn line_of(&self, byte_offset: usize) -> usize {
        // partition_point returns the first line whose start is past
        // byte_offset, so subtracting 1 gives the line whose start is <= it.
        self.lines
            .partition_point(|line| line.start <= byte_offset)
            .saturating_sub(1)
    }

    /// Return `(line, column)` for a byte offset.
    ///
    /// Both outputs are 0-indexed. Column is measured in bytes from the start
    /// of the resolved line, so multi-byte Unicode scalars advance by more
    /// than one column.
    #[inline]
    #[must_use]
    pub fn line_col_of(&self, byte_offset: usize) -> (usize, usize) {
        let line = self.line_of(byte_offset);
        let col = byte_offset - self.lines[line].start;
        (line, col)
    }

    /// Byte offset of a line's start. O(1).
    ///
    /// Panics if `line >= self.line_count()`.
    #[inline]
    #[must_use]
    pub fn line_start(&self, line: usize) -> usize {
        self.lines[line].start
    }

    /// Total number of lines (including a final empty line after a trailing terminator).
    #[inline]
    #[must_use]
    pub const fn line_count(&self) -> usize {
        self.lines.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards: Mixed LF, CRLF and CR retain every UTF-8 byte coordinate.
    /// Kind: boundary
    /// Not a type: `SourceIndex` owns immutable line geometry and every line it returns borrows that
    ///   source. Raw physical terminator bytes require the correct line boundaries.
    /// State: none
    /// Concurrency: none
    #[test]
    fn mixed_terminators_preserve_every_byte_coordinate() {
        let source = "é\r\n日\rx\n\r";
        let index = SourceIndex::new(source);
        let expected = [
            (0, 0),
            (0, 1),
            (0, 2),
            (0, 3),
            (1, 0),
            (1, 1),
            (1, 2),
            (1, 3),
            (2, 0),
            (2, 1),
            (3, 0),
            (4, 0),
            (4, 1),
        ];
        assert_eq!(index.lines.line_count(), 5);
        for (offset, position) in expected.into_iter().enumerate() {
            assert_eq!(index.line_col_of(offset), position, "byte {offset}");
        }
    }

    /// Guards: The index hands back exactly the lines the splitter made
    ///   (content without terminator, same starts), by row and by any byte
    ///   offset in them, terminator bytes and past-the-end offsets included;
    ///   so the LSP, the CLI and the snippet window read one line table.
    /// Kind: boundary
    /// Not a type: `LineMap` stores the splitter's bounds and rebuilds lines
    ///   from them; the stored representation, the binary search and the
    ///   clamping are an algorithm over outside bytes (LF, CRLF, CR, a final
    ///   terminator, empty input, multibyte text).
    /// State: none
    /// Concurrency: none
    #[test]
    fn the_index_returns_the_splitters_lines() {
        for source in ["", "\n", "a", "é\r\n日\rx\n\r", "ab\r\n\r\ncd", "x\ry\n"] {
            let index = SourceIndex::new(source);
            let split: Vec<_> = super::super::PhysicalLines::new(source).collect();
            for (row, line) in split.iter().enumerate() {
                assert_eq!(index.line(row), Some(*line), "{source:?} row {row}");
            }
            assert_eq!(index.line(split.len()), None);
            for offset in 0..=source.len() + 2 {
                let (row, line) = index.line_containing(offset);
                assert_eq!(line, split[row]);
                // Every first row, before, at and past this one, selects
                // the splitter's lines from there through this row.
                for first in 0..=split.len() + 1 {
                    let through: Vec<_> = index.lines_through(first, offset).collect();
                    let expected = if first <= row {
                        &split[first..=row]
                    } else {
                        &[][..]
                    };
                    assert_eq!(through, expected, "{source:?} {first}..@{offset}");
                }
                // The line holds the (clamped) offset: from its start up to,
                // not including, the next line's start (its terminator bytes
                // belong to it).
                let held = offset.min(source.len());
                let next_start = split.get(row + 1).map_or(usize::MAX, |next| next.start());
                assert!(
                    line.start() <= held && held < next_start,
                    "{source:?} @{offset}"
                );
            }
        }
    }

    /// Empty input still has one logical line at offset 0.
    /// Guards: Empty text retains its single logical line at zero.
    /// Kind: boundary
    /// Not a type: `SourceIndex` owns immutable line geometry and every line it returns borrows that
    ///   source. The index constructor must interpret the outside empty string correctly.
    /// State: none
    /// Concurrency: none
    #[test]
    fn empty_source() {
        let lm = LineMap::new("");
        assert_eq!(lm.line_count(), 1);
        assert_eq!(lm.line_of(0), 0);
        assert_eq!(lm.line_col_of(0), (0, 0));
        assert_eq!(lm.line_start(0), 0);
    }

    /// Single-line input without trailing newline.
    /// Guards: An unterminated hello line preserves its byte columns.
    /// Kind: boundary
    /// Not a type: `SourceIndex` owns immutable line geometry and every line it returns borrows that
    ///   source. The raw line endpoint remains an input parsing decision.
    /// State: none
    /// Concurrency: none
    #[test]
    fn single_line_no_newline() {
        let lm = LineMap::new("hello");
        assert_eq!(lm.line_count(), 1);
        assert_eq!(lm.line_of(0), 0);
        assert_eq!(lm.line_of(4), 0);
        assert_eq!(lm.line_col_of(3), (0, 3));
    }

    /// A trailing newline creates an extra empty terminal line.
    /// Guards: A final newline creates an empty terminal line.
    /// Kind: boundary
    /// Not a type: `SourceIndex` owns immutable line geometry and every line it returns borrows that
    ///   source. EOF line assignment depends on actual terminator bytes.
    /// State: none
    /// Concurrency: none
    #[test]
    fn single_line_with_newline() {
        let lm = LineMap::new("hello\n");
        assert_eq!(lm.line_count(), 2);
        assert_eq!(lm.line_of(0), 0); // 'h'
        assert_eq!(lm.line_of(5), 0); // '\n' at offset 5
        assert_eq!(lm.line_of(6), 1); // start of empty second line
    }

    /// Multi-line mapping across several newline boundaries.
    /// Guards: Three terminated lines preserve their starts and byte columns.
    /// Kind: boundary
    /// Not a type: `SourceIndex` owns immutable line geometry and every line it returns borrows that
    ///   source. The binary search must agree with each observed byte boundary.
    /// State: none
    /// Concurrency: none
    #[test]
    fn multi_line() {
        let src = "abc\ndef\nghi\n";
        let lm = LineMap::new(src);
        assert_eq!(lm.line_count(), 4); // 3 lines + trailing empty

        // Line 0: "abc\n" at offsets 0..4
        assert_eq!(lm.line_of(0), 0);
        assert_eq!(lm.line_of(2), 0); // 'c'
        assert_eq!(lm.line_col_of(2), (0, 2));

        // Line 1: "def\n" at offsets 4..8
        assert_eq!(lm.line_of(4), 1);
        assert_eq!(lm.line_of(6), 1); // 'f'
        assert_eq!(lm.line_col_of(6), (1, 2));

        // Line 2: "ghi\n" at offsets 8..12
        assert_eq!(lm.line_of(8), 2);
        assert_eq!(lm.line_col_of(10), (2, 2));

        // Line 3: empty trailing line at offset 12
        assert_eq!(lm.line_of(12), 3);
        assert_eq!(lm.line_col_of(12), (3, 0));
    }

    /// Offsets on a newline byte map to the preceding line.
    /// Guards: A newline byte belongs to its preceding line.
    /// Kind: policy
    /// Not a type: `SourceIndex` owns immutable line geometry and every line it returns borrows that
    ///   source. The character-boundary convention is a semantic choice.
    /// State: none
    /// Concurrency: none
    #[test]
    fn offset_at_newline_boundary() {
        let src = "ab\ncd\n";
        let lm = LineMap::new(src);

        // '\n' at offset 2 belongs to line 0
        assert_eq!(lm.line_of(2), 0);
        // 'c' at offset 3 belongs to line 1
        assert_eq!(lm.line_of(3), 1);
    }

    /// UTF-8 code points are measured by bytes, not scalar index.
    /// Guards: Multibyte characters advance byte columns and preserve line boundaries.
    /// Kind: boundary
    /// Not a type: `SourceIndex` owns immutable line geometry and every line it returns borrows that
    ///   source. UTF-8 byte counts differ from scalar counts in the supplied source.
    /// State: none
    /// Concurrency: none
    #[test]
    fn utf8_content() {
        // "é" is 2 bytes (0xC3 0xA9), "日" is 3 bytes (0xE6 0x97 0xA5)
        let src = "é\n日\n";
        let lm = LineMap::new(src);
        assert_eq!(lm.line_count(), 3);

        // "é\n" = 3 bytes (offsets 0..3)
        assert_eq!(lm.line_of(0), 0);
        assert_eq!(lm.line_of(1), 0); // second byte of é
        assert_eq!(lm.line_of(2), 0); // '\n'

        // "日\n" = 4 bytes (offsets 3..7)
        assert_eq!(lm.line_of(3), 1);
        assert_eq!(lm.line_of(5), 1); // third byte of 日
        assert_eq!(lm.line_of(6), 1); // '\n'

        assert_eq!(lm.line_of(7), 2); // empty trailing line
    }

    /// Out-of-range offsets clamp to the final line.
    /// Guards: An out-of-range offset selects the final logical line.
    /// Kind: policy
    /// Not a type: `SourceIndex` owns immutable line geometry and every line it returns borrows that
    ///   source. Untrusted offsets require the chosen clamping behavior at lookup.
    /// State: none
    /// Concurrency: none
    #[test]
    fn clamping_beyond_source() {
        let lm = LineMap::new("hi\n");
        // Offset far beyond source: should clamp to last line
        assert_eq!(lm.line_of(999), 1);
    }

    /// `line_start` matches expected per-line byte offsets.
    /// Guards: Each physical line exposes its actual start offset.
    /// Kind: boundary
    /// Not a type: `SourceIndex` owns immutable line geometry and every line it returns borrows that
    ///   source. The source-bound proof still depends on correct initial indexing.
    /// State: none
    /// Concurrency: none
    #[test]
    fn line_start_values() {
        let src = "ab\ncd\nef\n";
        let lm = LineMap::new(src);
        assert_eq!(lm.line_start(0), 0);
        assert_eq!(lm.line_start(1), 3);
        assert_eq!(lm.line_start(2), 6);
        assert_eq!(lm.line_start(3), 9);
    }

    /// Consecutive newlines produce consecutive empty lines.
    /// Guards: Consecutive terminators retain consecutive empty lines.
    /// Kind: boundary
    /// Not a type: `SourceIndex` owns immutable line geometry and every line it returns borrows that
    ///   source. The raw byte sequence must produce the intended empty-line geometry.
    /// State: none
    /// Concurrency: none
    #[test]
    fn consecutive_newlines() {
        let src = "\n\n\n";
        let lm = LineMap::new(src);
        assert_eq!(lm.line_count(), 4);
        assert_eq!(lm.line_start(0), 0);
        assert_eq!(lm.line_start(1), 1);
        assert_eq!(lm.line_start(2), 2);
        assert_eq!(lm.line_start(3), 3);
    }
}
