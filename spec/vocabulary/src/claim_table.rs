//! The claim table of a specification page, read from its Markdown text.
//!
//! A specification directory (`spec/rules/<code>/`, `spec/notation/<name>/`,
//! `spec/gallery/`) holds standalone CHAT files and one `README.md`. The
//! first table on that page with the header `File | What it shows | Must
//! report` lists one row per file:
//!
//! ```markdown
//! | File | What it shows | Must report |
//! | --- | --- | --- |
//! | `tab-only.cha` | A line holding only a tab | E507 line 4 |
//! ```
//!
//! # Why this lives here
//!
//! Two workspaces read these tables: the example harness in the main
//! workspace (which judges each claim) and the documentation generator in
//! the spec workspace (which publishes each rule's files). Each once had its
//! own reader, and the generator's was lenient: a row whose file cell was
//! not backquoted was silently skipped, so the published page could omit a
//! file the harness checked. This module is the one reader, strict for
//! both: a malformed row is an error naming its line, never a skipped row.
//!
//! The table reader keeps claim text intact for source generators.
//! Runtime consumers enable the model adapter and admit the same typed
//! diagnostic claims from that text.

use std::fmt;
use std::path::{Component, Path, PathBuf};

/// The header of the claim table, exactly.
pub const TABLE_HEADER: [&str; 3] = ["File", "What it shows", "Must report"];

/// One row of a claim table, as the page's text gives it.
///
/// Made only by [`parse_table`], so its file is always one relative path to
/// a `.cha` file with no `.`, `..` or root component: it names a file inside
/// the page's own directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableRow {
    line: usize,
    file: PathBuf,
    shows: String,
    claim: String,
}

impl TableRow {
    /// The 1-based line of the page the row is on.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }

    /// The example file, relative to the page's directory (`fixed/x.cha`
    /// included).
    #[must_use]
    pub fn file(&self) -> &Path {
        &self.file
    }

    /// The page's plain-words description of what the file shows.
    #[must_use]
    pub fn shows(&self) -> &str {
        &self.shows
    }

    /// The claim cell, as written (`nothing`, or `E543 line 4; ...`).
    #[must_use]
    pub fn claim(&self) -> &str {
        &self.claim
    }
}

/// Why a page's text has no readable claim table. A reader adds the page's
/// path when it reports one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableError {
    /// The page has no claim table.
    NoTable,
    /// A table row does not have exactly three cells.
    RowShape {
        /// The 1-based line of the row.
        line: usize,
    },
    /// A file cell is not one backquoted relative path to a `.cha` file.
    FileCell {
        /// The 1-based line of the row.
        line: usize,
        /// The cell as written.
        cell: String,
    },
}

impl fmt::Display for TableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoTable => write!(f, "no claim table (header `{}`)", TABLE_HEADER.join(" | ")),
            Self::RowShape { line } => {
                write!(f, "{line}: a claim row has exactly three cells")
            }
            Self::FileCell { line, cell } => write!(
                f,
                "{line}: the file cell `{cell}` is not one backquoted relative `.cha` path"
            ),
        }
    }
}

impl std::error::Error for TableError {}

/// The rows of the first claim table in `text`, in page order.
///
/// The table runs from its header to the first line that is not a table
/// row; its delimiter row (`| --- | --- | --- |`) is skipped. A table with
/// a header and no rows is an empty list, which only a code no CHAT input
/// reaches may have (the readers decide that).
///
/// # Errors
/// When there is no claim table, or a row does not have three cells or a
/// well-formed file cell.
pub fn parse_table(text: &str) -> Result<Vec<TableRow>, TableError> {
    let mut lines = text.lines().enumerate();
    let found_header = lines.by_ref().any(|(_, line)| {
        cells(line).is_some_and(|row| row.iter().map(String::as_str).eq(TABLE_HEADER))
    });
    if !found_header {
        return Err(TableError::NoTable);
    }
    let mut rows = Vec::new();
    for (index, line) in lines {
        let number = index + 1;
        let Some(row) = cells(line) else { break };
        if row
            .iter()
            .all(|cell| cell.chars().all(|c| matches!(c, '-' | ':')))
        {
            continue;
        }
        let Ok([file, shows, claim]) = <[String; 3]>::try_from(row) else {
            return Err(TableError::RowShape { line: number });
        };
        let file = parse_file_cell(&file).ok_or(TableError::FileCell {
            line: number,
            cell: file,
        })?;
        rows.push(TableRow {
            line: number,
            file,
            shows,
            claim,
        });
    }
    Ok(rows)
}

/// The cells of a Markdown table row, or `None` for a line that is not one.
///
/// As in GitHub-flavoured Markdown, `\|` is a bar inside a cell, not a
/// cell boundary, even inside a code span: a page shows `1\|2\|SUBJ` to
/// mean the `%gra` item `1|2|SUBJ`, and the cell's text is unescaped.
fn cells(line: &str) -> Option<Vec<String>> {
    let inner = line.trim().strip_prefix('|')?.strip_suffix('|')?;
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, chars.peek()) {
            ('\\', Some('|')) => {
                cell.push('|');
                chars.next();
            }
            ('|', _) => cells.push(std::mem::take(&mut cell).trim().to_owned()),
            _ => cell.push(c),
        }
    }
    cells.push(cell.trim().to_owned());
    Some(cells)
}

/// A file cell: one backquoted path, relative with only normal components,
/// to a `.cha` file. `None` for anything else.
fn parse_file_cell(cell: &str) -> Option<PathBuf> {
    let inner = cell.strip_prefix('`')?.strip_suffix('`')?;
    let path = PathBuf::from(inner);
    let relative = path
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    let chat = path.extension().is_some_and(|ext| ext == "cha");
    (relative && chat && path.file_stem().is_some()).then_some(path)
}

#[cfg(test)]
mod tests;
