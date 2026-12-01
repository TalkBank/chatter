//! The one judgment of a whitespace run between the items of a tier.
//!
//! CHAT separates the items of a main tier and of `%mor`, `%gra` and `%wor`
//! with spaces. A tab marks only the start of a line: the tier delimiter
//! after the label, and a continuation line's leading tab (any tab after a
//! continuation's tab is trimmed). Any other tab, between two items or at
//! the end of a line, which CLAN CHECK 132 refuses, breaks the line's
//! structure (E370). Tree-sitter refused a tab at the end of a line, and
//! re2c accepted it, until both followed the whitespace policy of
//! 2026-11-19.
//!
//! re2c lexes such a run as ordinary whitespace and hands every run that
//! holds a tab to [`TierWhitespace::judge`]. Tree-sitter's whitespace token
//! takes tabs only after a continuation's tab, so a mid-line tab is still
//! recovery there (`stray_tab` in the Tree-sitter parser), which reports
//! [`TierWhitespace::TabWhereSpaceBelongs`] at the same tab: the diagnostic
//! is written once, here. Owed: deciding the Tree-sitter case through
//! `judge` too; admitting a tab in the grammar's whitespace moved recovery
//! in over a hundred spec examples (2026-11-18).

use crate::{ErrorCode, ParseError, Span};

/// A whitespace run between two tier items, judged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[talkbank_derive::chat_model(infrastructure)]
pub enum TierWhitespace {
    /// Spaces, or tabs that are extra whitespace: trimmed, never an error.
    Separator,
    /// A tab on one line after its first item, where a space belongs or the
    /// line ends (E370).
    TabWhereSpaceBelongs {
        /// The tab's bytes in the source.
        tab: Span,
    },
}

impl TierWhitespace {
    /// Judge the run `run`, which starts at byte `start` of its source.
    ///
    /// A tab after a line break inside the run follows a continuation's tab
    /// (Tree-sitter's whitespace token takes a continuation inside it) and
    /// is extra whitespace. The first tab before any line break, between
    /// items or at the end of a line, is misplaced.
    #[must_use]
    pub fn judge(run: &str, start: usize) -> Self {
        let before_break = run.find(['\r', '\n']).map_or(run, |end| &run[..end]);
        match before_break.find('\t') {
            Some(offset) => Self::TabWhereSpaceBelongs {
                tab: Span::new(start + offset, start + offset + 1),
            },
            None => Self::Separator,
        }
    }

    /// The E370 diagnostic for a misplaced tab, if this run holds one.
    #[must_use]
    pub fn diagnostic(self, source: &str) -> Option<ParseError> {
        match self {
            Self::Separator => None,
            Self::TabWhereSpaceBelongs { tab } => Some(
                ParseError::new(
                    ErrorCode::StructuralOrderError,
                    crate::DiagnosticLocation::new(tab),
                    crate::ErrorContext::new(source, tab, "\t"),
                    "Unexpected tab between items: the tab after the speaker code is the tier \
                     delimiter, so a further tab breaks the line's structure"
                        .to_string(),
                )
                .with_suggestion(
                    "Separate items with spaces; use the tab only after the tier label",
                ),
            ),
        }
    }
}
