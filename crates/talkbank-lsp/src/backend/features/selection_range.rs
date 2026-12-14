//! Selection range provider for CHAT-aware smart expand-selection.
//!
//! Expands selection through CHAT structural levels:
//! word → tier content → line → utterance block → file.
//! Only levels containing the cursor and nested within their parent are offered.

use talkbank_model::PhysicalLine;
use tower_lsp::lsp_types::*;

use crate::backend::utils::{LineIndex, byte_in_line, utf16_width};

/// Build nested selection ranges for CHAT structure at cursor positions.
pub fn selection_range(lines: &LineIndex<'_>, positions: &[Position]) -> Vec<SelectionRange> {
    if positions.is_empty() {
        return Vec::new();
    }
    let document = SelectionDocument::new(lines);
    positions
        .iter()
        .map(|position| document.select(*position))
        .collect()
}

/// The revision's line index and its whole-file range, shared by every
/// cursor in a request.
struct SelectionDocument<'index, 'source> {
    lines: &'index LineIndex<'source>,
    range: Range,
}

/// A line admitted against this document's index.
struct SelectedLine<'document, 'index, 'source> {
    document: &'document SelectionDocument<'index, 'source>,
    position: Position,
    line: PhysicalLine<'source>,
}

impl<'index, 'source> SelectionDocument<'index, 'source> {
    fn new(lines: &'index LineIndex<'source>) -> Self {
        let end = lines.offset_to_position(lines.source().len());
        Self {
            lines,
            range: Range::new(Position::new(0, 0), end),
        }
    }

    fn select(&self, position: Position) -> SelectionRange {
        let Some(line) = self.lines.line(position.line) else {
            return point_range(position);
        };
        SelectedLine {
            document: self,
            position,
            line,
        }
        .selection()
    }
}

impl SelectedLine<'_, '_, '_> {
    fn selection(self) -> SelectionRange {
        let position = self.position;
        let line = self.line.text();
        // Level 1: Current word (find word boundaries around cursor).
        let col = byte_in_line(self.line, position.character);
        let word_range = find_word_range(line, col, position.line);

        // Level 2: Line content (after the tab delimiter, if any).
        let content_range = find_content_range(line, position.line);

        // Level 3: Full current line.
        let line_range = Range {
            start: Position {
                line: position.line,
                character: 0,
            },
            end: Position {
                line: position.line,
                character: utf16_width(line),
            },
        };

        // Level 4: Utterance block (main tier + dependent tiers).
        let block_range = self.utterance_block();

        // Level 5: Entire file.
        let Some(chain) = SelectionChain::new(self.document.range, position) else {
            return point_range(position);
        };
        chain
            .descend(block_range)
            .descend(line_range)
            .descend(content_range)
            .descend(word_range)
            .selection
    }
}

/// Owns a cursor-containing chain; candidates cannot bypass nesting admission.
struct SelectionChain {
    cursor: Range,
    selection: SelectionRange,
}

impl SelectionChain {
    fn new(outer: Range, position: Position) -> Option<Self> {
        let cursor = Range::new(position, position);
        contains_range(outer, cursor).then_some(Self {
            cursor,
            selection: SelectionRange {
                range: outer,
                parent: None,
            },
        })
    }

    fn descend(self, candidate: Range) -> Self {
        if !contains_range(self.selection.range, candidate)
            || !contains_range(candidate, self.cursor)
        {
            return self;
        }
        Self {
            cursor: self.cursor,
            selection: SelectionRange {
                range: candidate,
                parent: Some(Box::new(self.selection)),
            },
        }
    }
}

fn contains_range(outer: Range, inner: Range) -> bool {
    let key = |position: Position| (position.line, position.character);
    key(outer.start) <= key(inner.start)
        && key(inner.start) <= key(inner.end)
        && key(inner.end) <= key(outer.end)
}

/// Find the word boundaries around the cursor column.
fn find_word_range(line: &str, col: usize, line_num: u32) -> Range {
    let bytes = line.as_bytes();
    let col = col.min(line.len());

    let start = (0..col)
        .rev()
        .find(|&i| bytes.get(i).is_none_or(|b| *b == b' ' || *b == b'\t'))
        .map_or(0, |i| i + 1);

    let end = (col..line.len())
        .find(|&i| bytes.get(i).is_none_or(|b| *b == b' ' || *b == b'\t'))
        .unwrap_or(line.len());

    Range {
        start: Position {
            line: line_num,
            character: utf16_width(&line[..start]),
        },
        end: Position {
            line: line_num,
            character: utf16_width(&line[..end]),
        },
    }
}

/// Find the content portion of a tier line (after the tab).
fn find_content_range(line: &str, line_num: u32) -> Range {
    let content_start = line.find('\t').map_or(0, |i| i + 1);
    Range {
        start: Position {
            line: line_num,
            character: utf16_width(&line[..content_start]),
        },
        end: Position {
            line: line_num,
            character: utf16_width(line),
        },
    }
}

/// Find the utterance block containing the given line.
/// A block starts at `*SPEAKER:` and extends through consecutive `%tier:` lines.
impl SelectedLine<'_, '_, '_> {
    fn utterance_block(&self) -> Range {
        let lines = self.document.lines;
        let row = self.position.line;
        let mut block_start = row;
        for index in (0..=row).rev() {
            let Some(line) = lines.line(index) else { break };
            let text = line.text();
            if text.starts_with('*') {
                block_start = index;
                break;
            }
            if text.starts_with('@') && index < row {
                break;
            }
        }
        // Carry the actual end line alongside its position. Admission gives a
        // real current line, so there is no missing-line fallback to fabricate.
        let mut end = (row, self.line.text());
        for index in block_start.saturating_add(1).. {
            let Some(line) = lines.line(index) else { break };
            let text = line.text();
            if text.starts_with('*') || text.starts_with('@') {
                break;
            }
            end = (index, text);
        }
        Range::new(
            Position::new(block_start, 0),
            Position::new(end.0, utf16_width(end.1)),
        )
    }
}

fn point_range(position: Position) -> SelectionRange {
    SelectionRange {
        range: Range {
            start: position,
            end: position,
        },
        parent: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards: Selection-chain admission refuses reversed noncontaining and outward-expanding
    ///   ranges.
    /// Kind: boundary
    /// Not a type: SelectionDocument retains one source decomposition and final protocol extent per
    ///   nonempty request. SelectedLine binds the admitted cursor to its exact line; consuming
    ///   SelectionChain admits cursor containment before nesting a candidate. The raw numeric range
    ///   matrix must retain the original 0-to-10 selection until a valid 2-to-4 child is supplied.
    /// State: none
    /// Concurrency: none
    #[test]
    fn selection_chain_refuses_noncontaining_candidates() {
        let range = |start, end| Range::new(Position::new(0, start), Position::new(0, end));
        assert!(SelectionChain::new(range(4, 2), Position::new(0, 3)).is_none());
        assert!(SelectionChain::new(range(0, 2), Position::new(0, 3)).is_none());
        let chain = SelectionChain::new(range(0, 10), Position::new(0, 3)).unwrap();
        let chain = chain
            .descend(range(0, 11))
            .descend(range(4, 8))
            .descend(range(4, 2));
        assert_eq!(chain.selection.range, range(0, 10));
        assert!(chain.selection.parent.is_none());
        let chain = chain.descend(range(2, 4));
        assert_eq!(chain.selection.range, range(2, 4));
        assert_eq!(chain.selection.parent.unwrap().range, range(0, 10));
    }

    /// Guards: A cursor inside a speaker prefix selects the prefix before lexical content.
    /// Kind: boundary
    /// Not a type: SelectionDocument retains one source decomposition and final protocol extent per
    ///   nonempty request. SelectedLine binds the admitted cursor to its exact line; consuming
    ///   SelectionChain admits cursor containment before nesting a candidate. Actual CHI hello
    ///   source at column two must produce range zero to five with the expected enclosing origin.
    /// State: none
    /// Concurrency: none
    #[test]
    fn tier_prefix_selection_skips_content() {
        let ranges = selection_range(&LineIndex::new("*CHI:\thello .\n"), &[Position::new(0, 2)]);
        let selection = &ranges[0];
        assert_eq!(
            selection.range,
            Range::new(Position::new(0, 0), Position::new(0, 5))
        );
        assert_eq!(
            selection.parent.as_ref().unwrap().range.start,
            Position::new(0, 0)
        );
    }

    /// Guards: Lexical selection exposes the word content and outer structural levels.
    /// Kind: boundary
    /// Not a type: SelectionDocument retains one source decomposition and final protocol extent per
    ///   nonempty request. SelectedLine binds the admitted cursor to its exact line; consuming
    ///   SelectionChain admits cursor containment before nesting a candidate. The actual hello
    ///   cursor must yield columns six through eleven followed by both content and higher enclosing
    ///   selections.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_selection_range_nesting() {
        let doc = "@UTF8\n@Begin\n@Participants:\tCHI Child\n*CHI:\thello world .\n%mor:\tn|hello n|world .\n@End\n";
        let pos = Position {
            line: 3,
            character: 8,
        }; // on "hello"
        let ranges = selection_range(&LineIndex::new(doc), &[pos]);
        assert_eq!(ranges.len(), 1);

        // Innermost should be word-level range.
        let sel = &ranges[0];
        assert_eq!(sel.range.start.character, 6); // after tab
        assert_eq!(sel.range.end.character, 11); // "hello"

        // Should have nested parents.
        assert!(sel.parent.is_some());
        let content = sel.parent.as_ref().unwrap();
        assert!(content.parent.is_some());
        let unicode = doc.replace("hello world", "hello 😀 world");
        for ending in ["\n", "\r\n", "\r"] {
            let source = unicode.replace('\n', ending);
            let ranges = selection_range(&LineIndex::new(&source), &[Position::new(3, 13)]);
            assert_eq!(
                ranges[0].range,
                Range::new(Position::new(3, 12), Position::new(3, 14))
            );
        }
    }

    /// Guards: A header-name cursor retains an enclosing selection.
    /// Kind: boundary
    /// Not a type: SelectionDocument retains one source decomposition and final protocol extent per
    ///   nonempty request. SelectedLine binds the admitted cursor to its exact line; consuming
    ///   SelectionChain admits cursor containment before nesting a candidate. The actual UTF8
    ///   header position must produce one selection with a parent under the shared source
    ///   decomposition.
    /// State: none
    /// Concurrency: none
    #[test]
    fn test_selection_range_header_line() {
        let doc = "@UTF8\n@Begin\n@End\n";
        let pos = Position {
            line: 0,
            character: 2,
        };
        let ranges = selection_range(&LineIndex::new(doc), &[pos]);
        assert_eq!(ranges.len(), 1);
        // Should still produce nested ranges without panicking.
        assert!(ranges[0].parent.is_some());
    }
}
