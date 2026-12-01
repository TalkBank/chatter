//! Selection range provider for CHAT-aware smart expand-selection.
//!
//! Expands selection through CHAT structural levels:
//! word → tier content → line → utterance block → file.
//! Only levels containing the cursor and nested within their parent are offered.

use tower_lsp::lsp_types::*;

use crate::backend::utils::{offset_to_position, position_to_offset};

/// Build nested selection ranges for CHAT structure at cursor positions.
pub fn selection_range(document: &str, positions: &[Position]) -> Vec<SelectionRange> {
    if positions.is_empty() {
        return Vec::new();
    }
    let document = SelectionDocument::new(document);
    positions
        .iter()
        .map(|position| document.select(*position))
        .collect()
}

/// One immutable source decomposition shared by every cursor in a request.
struct SelectionDocument<'source> {
    lines: Vec<&'source str>,
    range: Range,
}

/// A line admitted against this document's retained decomposition.
struct SelectedLine<'document, 'source> {
    document: &'document SelectionDocument<'source>,
    position: Position,
    text: &'source str,
}

impl<'source> SelectionDocument<'source> {
    fn new(source: &'source str) -> Self {
        let (first, remaining) = crate::backend::utils::split_lines(source);
        let mut last = first;
        let mut lines = vec![first.text()];
        for line in remaining {
            last = line;
            lines.push(line.text());
        }
        let end = Position::new(
            u32::try_from(lines.len() - 1).unwrap_or(u32::MAX),
            u32::try_from(last.text().encode_utf16().count()).unwrap_or(u32::MAX),
        );
        Self {
            lines,
            range: Range::new(Position::new(0, 0), end),
        }
    }

    fn select(&self, position: Position) -> SelectionRange {
        let Some(&text) = self.lines.get(position.line as usize) else {
            return point_range(position);
        };
        SelectedLine {
            document: self,
            position,
            text,
        }
        .selection()
    }
}

impl SelectedLine<'_, '_> {
    fn selection(self) -> SelectionRange {
        let position = self.position;
        let line = self.text;
        // Level 1: Current word (find word boundaries around cursor).
        let col = position_to_offset(line, Position::new(0, position.character));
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
                character: offset_to_position(line, line.len()).character,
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
            character: offset_to_position(line, start).character,
        },
        end: Position {
            line: line_num,
            character: offset_to_position(line, end).character,
        },
    }
}

/// Find the content portion of a tier line (after the tab).
fn find_content_range(line: &str, line_num: u32) -> Range {
    let content_start = line.find('\t').map_or(0, |i| i + 1);
    Range {
        start: Position {
            line: line_num,
            character: offset_to_position(line, content_start).character,
        },
        end: Position {
            line: line_num,
            character: offset_to_position(line, line.len()).character,
        },
    }
}

/// Find the utterance block containing the given line.
/// A block starts at `*SPEAKER:` and extends through consecutive `%tier:` lines.
impl SelectedLine<'_, '_> {
    fn utterance_block(&self) -> Range {
        let lines = self.document.lines.as_slice();
        let mut block_start = self.position.line as usize;
        for (index, line) in lines[..=self.position.line as usize]
            .iter()
            .enumerate()
            .rev()
        {
            if line.starts_with('*') {
                block_start = index;
                break;
            }
            if line.starts_with('@') && index < self.position.line as usize {
                break;
            }
        }
        // Carry the actual end line alongside its position. Admission gives a
        // real current line, so there is no missing-line fallback to fabricate.
        let mut end = (self.position.line as usize, self.text);
        for (index, line) in lines.iter().enumerate().skip(block_start + 1) {
            if line.starts_with('*') || line.starts_with('@') {
                break;
            }
            end = (index, line);
        }
        Range::new(
            Position::new(block_start as u32, 0),
            Position::new(
                end.0 as u32,
                offset_to_position(end.1, end.1.len()).character,
            ),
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
        let ranges = selection_range("*CHI:\thello .\n", &[Position::new(0, 2)]);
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
        let ranges = selection_range(doc, &[pos]);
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
            let ranges = selection_range(&source, &[Position::new(3, 13)]);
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
        let ranges = selection_range(doc, &[pos]);
        assert_eq!(ranges.len(), 1);
        // Should still produce nested ranges without panicking.
        assert!(ranges[0].parent.is_some());
    }
}
