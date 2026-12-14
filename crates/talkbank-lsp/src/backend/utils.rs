//! Source-bound byte offsets and UTF-16 LSP positions.
//!
//! LSP defaults to UTF-16 code units. Lines come from the model's one index
//! ([`LineIndex`] wraps [`talkbank_model::SourceIndex`]); this module adds
//! the UTF-16 column walk. Conversions clamp out-of-range positions to
//! line/document ends and round positions inside an encoded character down
//! to its boundary. Exact projection instead refuses offsets that require
//! rounding.

use talkbank_model::{PhysicalLine, PhysicalLines};
use tower_lsp::lsp_types::*;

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
fn position_on_line(line: usize, content: PhysicalLine<'_>, offset: usize) -> Position {
    let prefix = &content.text()[..offset.min(content.end()) - content.start()];
    Position {
        // Saturate only if the document exceeds the protocol's integer space.
        line: u32::try_from(line).unwrap_or(u32::MAX),
        character: u32::try_from(prefix.encode_utf16().count()).unwrap_or(u32::MAX),
    }
}

/// Convert one byte offset of a text with no revision index. Builds a
/// [`LineIndex`] for the one lookup: for a single line or a test, never for
/// a document that is converted repeatedly.
pub fn offset_to_position(text: &str, offset: usize) -> Position {
    LineIndex::new(text).offset_to_position(offset)
}

/// Convert a UTF-16 LSP position to a UTF-8 byte boundary of a text with no
/// revision index, as [`offset_to_position`] does.
///
/// Columns beyond a line clamp before its LF/CRLF/CR terminator. A column between
/// surrogate units clamps to the character's start. Missing lines clamp to EOF.
pub fn position_to_offset(text: &str, position: Position) -> usize {
    LineIndex::new(text).position_to_offset(position)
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

/// An edit's position, in a text being edited, which has no index: the row
/// is found by the model's line splitter, stopping at it, with no allocation.
fn resolve_position(text: &str, position: Position) -> ResolvedPosition {
    resolve_on(
        PhysicalLines::new(text).nth(position.line as usize),
        text,
        position,
    )
}

/// Resolve `position`'s column on its row, however the row was found; a
/// missing row resolves to the end of `text`.
fn resolve_on(line: Option<PhysicalLine<'_>>, text: &str, position: Position) -> ResolvedPosition {
    match line {
        Some(line) => ResolvedPosition::Existing(resolve_column(line, position.character)),
        None => ResolvedPosition::MissingLine(text.len()),
    }
}

/// The byte offset within `line` of UTF-16 `character`, clamped to the
/// line's end and rounded down inside a character.
pub(crate) fn byte_in_line(line: PhysicalLine<'_>, character: u32) -> usize {
    resolve_column(line, character).offset - line.start()
}

/// The UTF-16 width of `text`: the protocol column just past it, when it
/// starts a line. Saturates beyond the protocol's integer space.
pub(crate) fn utf16_width(text: &str) -> u32 {
    u32::try_from(text.encode_utf16().count()).unwrap_or(u32::MAX)
}

/// Resolve a UTF-16 column on its admitted original protocol line.
fn resolve_column(content: PhysicalLine<'_>, column: u32) -> ResolvedColumn {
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

    /// Guards: A cursor taken from a revision's shared index keeps its line's
    ///   prefix, offers a whole-line draft only at the line's actual end
    ///   (never past the terminator), and is refused for a row the source
    ///   does not have; an incoming edit position resolves to the same byte.
    /// Kind: boundary
    /// Not a type: The rows, columns and terminators are outside input. The
    ///   line itself comes from the model's index (checked against the
    ///   splitter in `line_map.rs`); what is left here is the UTF-16 column
    ///   walk and the cursor's line-end rule, on LF, CRLF and CR sources with
    ///   surrogate pairs and CJK.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_line_cursor_completes_only_at_its_line_end() {
        for text in ["ab\ncd\n你z", "😀\r\n", "a😀\rb\r", "", "\n"] {
            let owner = SourceCoordinates::new(std::sync::Arc::from(text));
            let index = owner.index();
            for row in [0, 1, 2, 3, u32::MAX] {
                for column in [0, 1, 2, 3, 4, u32::MAX] {
                    let position = Position::new(row, column);
                    match index.line_cursor(position) {
                        Some(cursor) => {
                            assert_eq!(cursor.prefix(), &text[cursor.start()..cursor.offset()]);
                            let line_end =
                                PhysicalLines::new(text).nth(row as usize).unwrap().end();
                            assert_eq!(cursor.complete().is_some(), cursor.offset() == line_end);
                            if let Some(line) = cursor.complete() {
                                assert_eq!(line.text(), cursor.prefix());
                                assert_eq!(line.range().start, Position::new(row, 0));
                                assert_eq!(
                                    line.range().end,
                                    index.offset_to_position(cursor.offset())
                                );
                            }
                            if let Ok(offset) = edit_position_to_offset(text, position) {
                                assert_eq!(offset, cursor.offset());
                            }
                        }
                        None => assert!(PhysicalLines::new(text).nth(row as usize).is_none()),
                    }
                }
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
