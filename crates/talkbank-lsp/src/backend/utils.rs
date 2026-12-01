//! Source-bound byte offsets and UTF-16 LSP positions.
//!
//! LSP defaults to UTF-16 code units. Default indexed and standalone conversions share
//! the same column calculation, clamp out-of-range positions to line/document
//! ends, and round positions inside an encoded character down to its boundary.
//! Exact projection instead refuses offsets that require rounding.

use tower_lsp::lsp_types::*;

mod lines;
use lines::ProtocolLine;
pub(crate) use lines::protocol_lines;
pub(crate) use lines::split_lines;

mod index;
pub use index::LineIndex;
pub(crate) use index::{LineCursor, SourceCoordinates};

/// Clamp a wire/model offset without ever slicing inside a UTF-8 character.
fn boundary_offset(text: &str, offset: usize) -> usize {
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

/// Offsets within an atomic line ending project to the preceding line end.
fn position_on_line(line: usize, content: ProtocolLine<'_>, offset: usize) -> Position {
    let prefix = &content.text()[..offset.min(content.end()) - content.start()];
    Position {
        // Saturate only if the document exceeds the protocol's integer space.
        line: u32::try_from(line).unwrap_or(u32::MAX),
        character: u32::try_from(prefix.encode_utf16().count()).unwrap_or(u32::MAX),
    }
}

/// Convert one byte offset without allocating an index. O(n) worst case.
pub fn offset_to_position(text: &str, offset: usize) -> Position {
    let offset = boundary_offset(text, offset);
    let (mut content, remaining) = split_lines(text);
    let mut number = 0;
    for line in remaining {
        if line.start() > offset {
            break;
        }
        number += 1;
        content = line;
    }
    position_on_line(number, content, offset)
}

/// Convert a UTF-16 LSP position to a UTF-8 byte boundary in one pass.
///
/// Columns beyond a line clamp before its LF/CRLF/CR terminator. A column between
/// surrogate units clamps to the character's start. Missing lines clamp to EOF.
pub fn position_to_offset(text: &str, position: Position) -> usize {
    match resolve_position(text, position) {
        ResolvedPosition::Existing(column) => column.offset,
        ResolvedPosition::MissingLine(offset) => offset,
    }
}

/// Resolution retains whether a byte boundary required lossy rounding.
enum ResolvedPosition {
    Existing(ResolvedColumn),
    MissingLine(usize),
}

/// A resolved column carries both byte and UTF-16 coordinates on its actual line.
/// Both classifications retain the same completed computation.
struct ResolvedColumn {
    offset: usize,
    units: u32,
    kind: ColumnKind,
}

enum ColumnKind {
    Boundary,
    SplitCharacter,
}

/// Input edits may clamp past a line's end, but cannot split a character or
/// refer to a line absent from the source revision.
#[derive(Debug, thiserror::Error)]
pub(crate) enum EditPositionError {
    #[error("edit position {0:?} splits a UTF-16 character")]
    SplitCharacter(Position),
    #[error("edit position {0:?} names a nonexistent line")]
    MissingLine(Position),
}

pub(crate) fn edit_position_to_offset(
    text: &str,
    position: Position,
) -> Result<usize, EditPositionError> {
    match resolve_position(text, position) {
        ResolvedPosition::Existing(ResolvedColumn {
            kind: ColumnKind::Boundary,
            offset,
            ..
        }) => Ok(offset),
        ResolvedPosition::Existing(ResolvedColumn {
            kind: ColumnKind::SplitCharacter,
            ..
        }) => Err(EditPositionError::SplitCharacter(position)),
        ResolvedPosition::MissingLine(_) => Err(EditPositionError::MissingLine(position)),
    }
}

fn resolve_position(text: &str, position: Position) -> ResolvedPosition {
    for (line, content) in protocol_lines(text).enumerate() {
        if line == position.line as usize {
            return ResolvedPosition::Existing(resolve_column(content, position.character));
        }
    }
    ResolvedPosition::MissingLine(text.len())
}

/// Resolve a UTF-16 column on its admitted original protocol line.
fn resolve_column(content: ProtocolLine<'_>, column: u32) -> ResolvedColumn {
    let mut units = 0;
    for (byte, ch) in content.text().char_indices() {
        // A Rust scalar occupies one or two UTF-16 units.
        let width = ch.len_utf16() as u32;
        if column - units < width {
            return ResolvedColumn {
                offset: content.start() + byte,
                units,
                kind: if units == column {
                    ColumnKind::Boundary
                } else {
                    ColumnKind::SplitCharacter
                },
            };
        }
        // The preceding admission establishes width <= column - units.
        units += width;
    }
    ResolvedColumn {
        offset: content.end(),
        units,
        kind: ColumnKind::Boundary,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards: Incoming edit positions clamp long columns while refusing surrogate splits and
    ///   absent lines.
    /// Kind: boundary
    /// Not a type: LineIndex retains source-owned protocol lines and exact projection refuses
    ///   rounding. ResolvedPosition closes boundary split-character and missing-line outcomes
    ///   before editor mutation can use an offset. LF CRLF and CR source variants must accept the
    ///   listed exact byte boundaries and separately refuse column two inside the emoji and line
    ///   three beyond EOF.
    /// State: none
    /// Concurrency: none
    #[test]
    fn edit_positions_preserve_line_end_clamping_without_surrogate_rounding() {
        for ending in ["\n", "\r\n", "\r"] {
            let source = format!("a😀{ending}b{ending}");
            for (column, offset) in [(0, 0), (1, 1), (3, 5), (4, 5), (u32::MAX, 5)] {
                assert_eq!(
                    edit_position_to_offset(&source, Position::new(0, column)).unwrap(),
                    offset
                );
            }
            assert!(matches!(
                edit_position_to_offset(&source, Position::new(0, 2)),
                Err(EditPositionError::SplitCharacter(_))
            ));
            assert_eq!(
                edit_position_to_offset(&source, Position::new(2, 0)).unwrap(),
                source.len()
            );
            assert!(matches!(
                edit_position_to_offset(&source, Position::new(3, 0)),
                Err(EditPositionError::MissingLine(_))
            ));
        }
    }

    /// Guards: Indexed binary line lookup agrees with streaming lookup at every selected byte
    ///   position.
    /// Kind: boundary
    /// Not a type: LineIndex retains source-owned protocol lines and exact projection refuses
    ///   rounding. ResolvedPosition closes boundary split-character and missing-line outcomes
    ///   before editor mutation can use an offset. All offsets through two bytes beyond the actual
    ///   ASCII CJK emoji empty and newline sources must produce equal protocol positions under both
    ///   algorithms. Retained and standalone tables also agree with streaming incoming conversion
    ///   for long columns, missing rows and UTF-16 surrogate interiors in LF, CRLF and CR sources.
    ///   A source-line cursor must retain the same offset/prefix and issue whole-line completion
    ///   only at an actual end, while absent rows cannot issue a cursor.
    /// State: none
    /// Concurrency: none
    #[test]
    fn line_index_and_standalone_offset_conversion_match() {
        for text in ["ab\ncd\n你z", "😀\r\n", "a😀\rb\r", "", "\n"] {
            let owner = SourceCoordinates::new(std::sync::Arc::from(text));
            let index = owner.index();
            let standalone_index = LineIndex::new(text);
            for row in [0, 1, 2, 3, u32::MAX] {
                for column in [0, 1, 2, 3, 4, u32::MAX] {
                    let position = Position::new(row, column);
                    assert_eq!(
                        index.position_to_offset(position),
                        position_to_offset(text, position)
                    );
                    assert_eq!(
                        standalone_index.position_to_offset(position),
                        index.position_to_offset(position)
                    );
                    match index.line_cursor(position) {
                        Some(cursor) => {
                            assert_eq!(cursor.offset(), position_to_offset(text, position));
                            assert_eq!(cursor.prefix(), &text[cursor.start()..cursor.offset()]);
                            let line_end = protocol_lines(text).nth(row as usize).unwrap().end();
                            assert_eq!(cursor.complete().is_some(), cursor.offset() == line_end);
                            if let Some(line) = cursor.complete() {
                                assert_eq!(line.text(), cursor.prefix());
                                assert_eq!(line.range().start, Position::new(row, 0));
                                assert_eq!(
                                    line.range().end,
                                    index.offset_to_position(cursor.offset())
                                );
                            }
                        }
                        None => assert!(protocol_lines(text).nth(row as usize).is_none()),
                    }
                }
            }
            for offset in 0..=text.len() + 2 {
                let indexed = index.offset_to_position(offset);
                let standalone = offset_to_position(text, offset);
                assert_eq!(indexed, standalone, "text={text:?}, offset={offset}");
            }
        }
    }

    /// Guards: Incoming columns after a newline count Chinese as one UTF-16 unit.
    /// Kind: boundary
    /// Not a type: LineIndex retains source-owned protocol lines and exact projection refuses
    ///   rounding. ResolvedPosition closes boundary split-character and missing-line outcomes
    ///   before editor mutation can use an offset. The a-newline-Chinese-z source must map line-one
    ///   columns one and two to bytes five and six.
    /// State: none
    /// Concurrency: none
    #[test]
    fn position_to_offset_handles_multibyte_characters() {
        let text = "a\n你z";
        let pos_after_chinese = Position {
            line: 1,
            character: 1,
        };
        let pos_after_z = Position {
            line: 1,
            character: 2,
        };

        assert_eq!(position_to_offset(text, pos_after_chinese), 5);
        assert_eq!(position_to_offset(text, pos_after_z), 6);
    }
}
