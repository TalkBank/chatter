//! Flag every line that Tree-sitter's recovery read into the line before it.
//!
//! Recovery from a fault inside a tier can build an `ERROR` node that runs
//! past that tier's line ending and into the next line: the next line's
//! start is then part of the broken tier, and the tier goes on over the rest
//! of that line. Nothing else ever reads that line as a line, so any fault on
//! it would go unreported and the parse would in effect stop at the first
//! error. This pass reports each such line once, so parsing continues past
//! an error: every line of an invalid file is either read as a line or
//! flagged. It claims only that the line is flagged; what recovery made of
//! it is not judged.
//!
//! A line begins after a line ending (LF, CRLF or CR) that a tab does not
//! follow: a tab-led line is a continuation of the line before, part of it
//! by the grammar, and is not a line of its own. A line that recovery still
//! read (an `ERROR` holding complete header, tier or `line` nodes, or the
//! tokens of a last utterance, as when `@End` is missing) is not swallowed:
//! named nodes that are not `ERROR`s cover it from its start to its end.

use std::collections::BTreeSet;

use talkbank_model::{ErrorCode, ParseError, Span};

/// E316 for each nonempty line whose start lies inside an `ERROR` node
/// under `root`, for the backstop to report where nothing flags it yet. A
/// valid file has no `ERROR` node, so this finds nothing for it.
pub(super) fn swallowed_lines(root: tree_sitter::Node<'_>, source: &str) -> Vec<ParseError> {
    if !root.has_error() {
        return Vec::new();
    }
    let bytes = source.as_bytes();
    let mut starts = BTreeSet::new();
    collect(root, bytes, &mut starts);
    starts.retain(|&start| {
        let end = line_end(bytes, start);
        !bytes
            .get(start..end)
            .is_some_and(|line| line == b"@End" || line == b"@End\r" || line == b"@End\n")
    });
    starts
        .into_iter()
        .map(|start| {
            ParseError::at_span(
                ErrorCode::UnparsableContent,
                Span::new(start, line_end(bytes, start)),
                "this line was read into the recovery of the line before it, so it could not \
                 be read",
            )
            .with_suggestion("Repair the line before this one, then validate again")
        })
        .collect()
}

/// Gather the swallowed line starts of every `ERROR` node at or below
/// `node`, each judged against what was read inside that node. A nested
/// `ERROR` is judged too: the outer one can hold a whole tier that covers a
/// line the inner one swallowed.
fn collect(node: tree_sitter::Node<'_>, source: &[u8], starts: &mut BTreeSet<usize>) {
    if node.is_error() {
        let mut read = Vec::new();
        named_extents(node, &mut read);
        starts.extend(
            line_starts_inside(source, node.start_byte(), node.end_byte())
                .filter(|&start| {
                    !source.get(start..).is_some_and(|rest| {
                        rest.starts_with(b"@End\r")
                            || rest.starts_with(b"@End\n")
                            || rest == b"@End"
                    })
                })
                .filter(|&start| {
                    let end = line_end(source, start);
                    source.get(start..end).is_none_or(|line| {
                        line != b"@End" && line != b"@End\r" && line != b"@End\n"
                    })
                })
                .filter(|&start| !covered(&read, start, line_end(source, start))),
        );
    }
    if !node.has_error() {
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect(child, source, starts);
    }
}

/// Gather the byte extent of every named node below `node` that is not
/// itself an `ERROR`.
fn named_extents(node: tree_sitter::Node<'_>, extents: &mut Vec<(usize, usize)>) {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.is_named() && !child.is_error() {
            extents.push((child.start_byte(), child.end_byte()));
        }
        named_extents(child, extents);
    }
}

/// Whether `extents` together cover every byte of `start..end`.
fn covered(extents: &[(usize, usize)], start: usize, end: usize) -> bool {
    let mut position = start;
    while position < end {
        let reach = extents
            .iter()
            .filter(|&&(from, to)| from <= position && position < to)
            .map(|&(_, to)| to)
            .max();
        match reach {
            Some(to) => position = to,
            None => return false,
        }
    }
    true
}

/// The starts of nonempty, non-continuation lines strictly inside
/// `start..end`: each just after a line ending found in that range.
fn line_starts_inside(source: &[u8], start: usize, end: usize) -> impl Iterator<Item = usize> + '_ {
    let end = end.min(source.len());
    (start..end).filter_map(move |index| {
        let after = match (source[index], source.get(index + 1)) {
            // The LF of a CRLF pair ends the line; its CR is not an ending.
            (b'\r', Some(b'\n')) => return None,
            (b'\r' | b'\n', _) => index + 1,
            _ => return None,
        };
        match source.get(after) {
            Some(b'\t' | b'\r' | b'\n') | None => None,
            Some(_) if after < end => Some(after),
            Some(_) => None,
        }
    })
}

/// The end of the line starting at `start`, before its line ending.
fn line_end(source: &[u8], start: usize) -> usize {
    source[start..]
        .iter()
        .position(|byte| matches!(byte, b'\r' | b'\n'))
        .map_or(source.len(), |offset| start + offset)
}
