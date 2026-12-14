//! The one rule for where a CHAT source's lines begin and end.
//!
//! A line ends at LF, at CRLF (one terminator, both bytes belonging to the
//! line before), or at a bare CR. CHAT files arrive with all three, and a
//! file Chatter flags for its line ends must still be numbered correctly,
//! so no consumer may split lines on LF alone. Every line number Chatter
//! reports, in the CLI, the LSP and the CLAN location, is counted by this
//! module: [`LineMap`](super::LineMap) stores the bounds it splits, and the
//! LSP reads its lines through the same index.

/// A line start and its content, excluding its LF, CRLF, or CR terminator.
/// Only this module's splitter constructs these values, directly or through
/// the bounds a [`LineMap`](super::LineMap) kept from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhysicalLine<'source> {
    start: usize,
    text: &'source str,
}

impl<'source> PhysicalLine<'source> {
    /// The line a [`SourceIndex`](super::SourceIndex) stored as `start..end`,
    /// bounds this module's splitter produced over this same `source` (the
    /// index and its source share one owner).
    pub(super) fn indexed(source: &'source str, start: usize, end: usize) -> Self {
        Self {
            start,
            text: &source[start..end],
        }
    }

    /// The byte offset of the line's first byte in the source.
    #[must_use]
    pub const fn start(&self) -> usize {
        self.start
    }

    /// The line's content, without its terminator.
    #[must_use]
    pub const fn text(&self) -> &'source str {
        self.text
    }

    /// The byte offset just past the content, where the terminator (if any)
    /// begins.
    #[must_use]
    pub const fn end(&self) -> usize {
        self.start + self.text.len()
    }
}

/// The lines of a source, in order. Includes the empty terminal line after
/// a terminator, and one line for empty input. A CRLF pair is indivisible:
/// both bytes belong to the preceding line.
#[derive(Clone, Debug)]
pub struct PhysicalLines<'source> {
    remaining: Option<&'source str>,
    offset: usize,
}

impl<'source> PhysicalLines<'source> {
    /// Every line of `source`, the first included.
    #[must_use]
    pub const fn new(source: &'source str) -> Self {
        Self {
            remaining: Some(source),
            offset: 0,
        }
    }

    /// The first line, which every source has (an empty source has one empty
    /// line), and the lines after it. A caller that treats the first line
    /// apart gets it by type, never by unwrapping `next()`.
    #[must_use]
    pub fn first_and_rest(source: &'source str) -> (PhysicalLine<'source>, Self) {
        split_one(source, 0)
    }
}

/// Split the first line off `remaining`, which starts at byte `offset` of
/// the source; return it and the lines after it. The one place the
/// terminator rule is written.
fn split_one(remaining: &str, offset: usize) -> (PhysicalLine<'_>, PhysicalLines<'_>) {
    let content_end = remaining
        .bytes()
        .position(|byte| matches!(byte, b'\r' | b'\n'));
    match content_end {
        Some(end) => {
            let terminator_len = if remaining[end..].starts_with("\r\n") {
                2
            } else {
                1
            };
            let next = end + terminator_len;
            (
                PhysicalLine {
                    start: offset,
                    text: &remaining[..end],
                },
                PhysicalLines {
                    remaining: Some(&remaining[next..]),
                    offset: offset + next,
                },
            )
        }
        None => (
            PhysicalLine {
                start: offset,
                text: remaining,
            },
            PhysicalLines {
                remaining: None,
                offset: offset + remaining.len(),
            },
        ),
    }
}

impl<'source> Iterator for PhysicalLines<'source> {
    type Item = PhysicalLine<'source>;

    fn next(&mut self) -> Option<Self::Item> {
        let (line, rest) = split_one(self.remaining.take()?, self.offset);
        *self = rest;
        Some(line)
    }
}
