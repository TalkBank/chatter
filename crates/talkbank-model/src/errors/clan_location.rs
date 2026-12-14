//! CLAN-adjusted error location resolution.
//!
//! CLAN hides certain header lines (@UTF8, @PID, @Color words, @Window,
//! and @Font with a CAfont value)
//! from its editor display and line numbering. When sending an error location
//! to CLAN, the line number must be adjusted to account for these hidden lines.
//!
//! This module provides [`resolve_clan_location`], the single function that
//! both the TUI and desktop app use to convert a finding's admitted position
//! into CLAN-compatible coordinates.

use super::source_location::LineColumn;
use std::num::NonZeroUsize;

/// CLAN-adjusted line and column for sending to the CLAN editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClanLocation {
    /// 1-indexed line number in CLAN's display (hidden headers subtracted).
    pub line: usize,
    /// 1-indexed column number.
    pub column: usize,
}

/// Why a diagnostic has no CLAN coordinate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClanLocationError {
    /// The diagnostic is on a line that CLAN hides from its editor.
    HiddenLine {
        /// The original 1-indexed line number in the source file.
        source_line: usize,
    },
}

impl std::fmt::Display for ClanLocationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::HiddenLine { source_line } => write!(
                f,
                "Error is on line {source_line} which is a CLAN hidden header \
                 (@UTF8/@PID/@Color words/@Window or CAfont metadata), CLAN does not display this line",
            ),
        }
    }
}

impl std::error::Error for ClanLocationError {}

/// Convert a position in the source into CLAN's editor coordinates, by
/// subtracting the hidden CLAN headers above it from its line.
///
/// The position must already belong to `source`: the TUI passes the one its
/// presentation admitted, and the desktop computes one from the byte offset
/// after checking the file has not changed. Returns `Err` if the position is
/// on a hidden header line.
pub fn resolve_clan_location(
    position: LineColumn,
    source: &str,
) -> Result<ClanLocation, ClanLocationError> {
    let line = position.line.get();
    let clan_line =
        visible_line(source, line).ok_or(ClanLocationError::HiddenLine { source_line: line })?;

    Ok(ClanLocation {
        line: clan_line.get(),
        column: position.column.get(),
    })
}

/// Mac CLAN's document reader matches complete, case-insensitive header names.
/// Its font reader removes only CAfont metadata, not arbitrary font headers.
fn is_hidden_header(line: &str) -> bool {
    let Some((name, value)) = line.split_once(':') else {
        return line.eq_ignore_ascii_case("@UTF8");
    };
    if name.eq_ignore_ascii_case("@Font") {
        return value
            .trim_start_matches([' ', '\t'])
            .get(..7)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("CAfont:"));
    }
    ["@PID", "@Color words", "@Window"]
        .iter()
        .any(|header| name.eq_ignore_ascii_case(header))
}

/// Admit only a visible, nonzero display row. A hidden source row has no
/// display coordinate, even when visible rows precede it. Unsigned checked
/// arithmetic also preserves cached coordinates larger than `isize::MAX`.
fn visible_line(source: &str, source_line: usize) -> Option<NonZeroUsize> {
    let mut hidden = 0;
    for (index, line) in super::physical_lines::PhysicalLines::new(source)
        .take(source_line)
        .enumerate()
    {
        if is_hidden_header(line.text()) {
            if index + 1 == source_line {
                return None;
            }
            hidden += 1;
        }
    }
    source_line.checked_sub(hidden).and_then(NonZeroUsize::new)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SourceIndex;

    fn at(line: usize) -> Result<LineColumn, &'static str> {
        LineColumn::one_based(line, 1).ok_or("one-based test position")
    }

    /// Guards: All physical line endings preserve CLAN-visible numbering and hidden-header refusal.
    /// Kind: policy
    /// Not a type: `LineColumn` is a paired nonzero position admitted before this call. Actual header bytes determine which native editor rows are
    ///   visible.
    /// State: none
    /// Concurrency: none
    #[test]
    fn physical_terminators_preserve_hidden_and_visible_coordinates()
    -> Result<(), Box<dyn std::error::Error>> {
        for ending in ["\n", "\r\n", "\r"] {
            let source = [
                "@UTF8",
                "@Begin",
                "@Window:\t100,0",
                "*CHI:\thello .",
                "@End",
                "",
            ]
            .join(ending);
            let index = SourceIndex::new(&source);
            let start = source.find("*CHI:").ok_or("main tier")?;
            assert_eq!(
                resolve_clan_location(index.position_of(start), &source)?,
                ClanLocation { line: 2, column: 1 }
            );
            let hidden = source.find("@Window").ok_or("hidden header")?;
            assert_eq!(
                resolve_clan_location(index.position_of(hidden), &source),
                Err(ClanLocationError::HiddenLine { source_line: 3 })
            );
        }
        Ok(())
    }

    /// Guards: UTF8, PID and CAfont headers each withdraw a display row.
    /// Kind: policy
    /// Not a type: `LineColumn` is a paired nonzero position admitted before this call. The editor-specific header set is a semantic choice over external
    ///   text.
    /// State: none
    /// Concurrency: none
    #[test]
    fn multiple_hidden_headers() -> Result<(), Box<dyn std::error::Error>> {
        let source = "@UTF8\n@PID:\t123\n@Font:\tCAfont:13:0\n@Begin\n*CHI:\thello .\n@End\n";
        // Line 5 (*CHI:), 3 hidden headers (@UTF8, @PID, @Font) → CLAN line 2
        let result = resolve_clan_location(at(5)?, source)?;
        assert_eq!(result, ClanLocation { line: 2, column: 1 });
        Ok(())
    }

    /// Guards: A finding on a hidden header reports its source row and refusal wording.
    /// Kind: transcript
    /// Not a type: `LineColumn` is a paired nonzero position admitted before this call. Visibility and the user-facing message depend on the actual
    ///   selected header.
    /// State: none
    /// Concurrency: none
    #[test]
    fn error_on_hidden_line_is_rejected() -> Result<(), Box<dyn std::error::Error>> {
        let source = "@UTF8\n@Begin\n";
        let result = resolve_clan_location(at(1)?, source);
        assert!(result.is_err());
        let err = result.err().ok_or("expected an error, found a success")?;
        assert_eq!(err, ClanLocationError::HiddenLine { source_line: 1 });
        assert!(err.to_string().contains("hidden"));
        Ok(())
    }

    /// Guards: A source with visible headers preserves its authored line number.
    /// Kind: boundary
    /// Not a type: `LineColumn` is a paired nonzero position admitted before this call. The source-specific visibility projection remains dynamic.
    /// State: none
    /// Concurrency: none
    #[test]
    fn no_hidden_headers() -> Result<(), Box<dyn std::error::Error>> {
        let source = "@Begin\n*CHI:\thello .\n@End\n";
        let result = resolve_clan_location(at(2)?, source)?;
        assert_eq!(result, ClanLocation { line: 2, column: 1 });
        Ok(())
    }

    /// Guards: A Window header withdraws its row from CLAN coordinates.
    /// Kind: policy
    /// Not a type: `LineColumn` is a paired nonzero position admitted before this call. The particular editor metadata spelling selects this visibility
    ///   rule.
    /// State: none
    /// Concurrency: none
    #[test]
    fn window_header_is_hidden() -> Result<(), Box<dyn std::error::Error>> {
        let source = "@UTF8\n@Window:\t100,0\n@Begin\n*CHI:\thello .\n@End\n";
        // Line 4 (*CHI:), 2 hidden (@UTF8, @Window) → CLAN line 2
        let result = resolve_clan_location(at(4)?, source)?;
        assert_eq!(result, ClanLocation { line: 2, column: 1 });
        Ok(())
    }

    /// Guards: A Color words header withdraws its row from CLAN coordinates.
    /// Kind: policy
    /// Not a type: `LineColumn` is a paired nonzero position admitted before this call. The native-editor header vocabulary is a semantic choice.
    /// State: none
    /// Concurrency: none
    #[test]
    fn colorwords_header_is_hidden() -> Result<(), Box<dyn std::error::Error>> {
        let source = "@UTF8\n@Color words:\t$BLU\n@Begin\n*CHI:\thello .\n@End\n";
        // Line 4, 2 hidden → CLAN line 2
        let result = resolve_clan_location(at(4)?, source)?;
        assert_eq!(result, ClanLocation { line: 2, column: 1 });
        Ok(())
    }
}
