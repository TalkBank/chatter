//! Immutable lexer ranges admitted together against their original source.

use std::ops::Range;

use super::{InvalidSourceRange, SourceSlice, SourceText};

/// A lexer emission cannot partition its offered source.
#[derive(Debug, thiserror::Error)]
pub(crate) enum InvalidSourcePartition {
    #[error(transparent)]
    Range(#[from] InvalidSourceRange),
    #[error("native lexer range {actual:?} must begin at {expected}")]
    Discontinuous {
        expected: usize,
        actual: Range<usize>,
    },
    #[error("native lexer stopped at {end} before source end {source_len}")]
    Incomplete { end: usize, source_len: usize },
}

/// Complete, ordered UTF-8 ranges with no gaps, overlaps or substituted source.
pub(crate) struct SourcePartition<'source> {
    source: SourceText<'source>,
    spans: Vec<Range<usize>>,
}

impl<'source> SourcePartition<'source> {
    /// Consume raw lexer emissions in their collection pass.
    pub(crate) fn admit(
        source: SourceText<'source>,
        ranges: impl IntoIterator<Item = Range<usize>>,
    ) -> Result<Self, InvalidSourcePartition> {
        let mut spans = Vec::new();
        let mut end = 0;
        for range in ranges {
            source.slice(range.clone())?;
            if range.start != end {
                return Err(InvalidSourcePartition::Discontinuous {
                    expected: end,
                    actual: range,
                });
            }
            end = range.end;
            spans.push(range);
        }
        if end != source.whole().end() {
            return Err(InvalidSourcePartition::Incomplete {
                end,
                source_len: source.whole().end(),
            });
        }
        Ok(Self { source, spans })
    }

    pub(crate) const fn source(&self) -> SourceText<'source> {
        self.source
    }

    pub(crate) fn spans(&self) -> &[Range<usize>] {
        &self.spans
    }

    pub(crate) fn whole(&self) -> SourceSpanSlice<'_, 'source> {
        SourceSpanSlice {
            source: self.source,
            spans: &self.spans,
        }
    }

    pub(crate) fn select(&self, range: Range<usize>) -> Option<SourceSpanSlice<'_, 'source>> {
        Some(SourceSpanSlice {
            source: self.source,
            spans: self.spans.get(range)?,
        })
    }
}

/// A selection retaining the partition's source and ordered-range admission.
pub(crate) struct SourceSpanSlice<'tokens, 'source> {
    source: SourceText<'source>,
    spans: &'tokens [Range<usize>],
}

impl<'tokens, 'source> SourceSpanSlice<'tokens, 'source> {
    pub(crate) const fn source(&self) -> SourceText<'source> {
        self.source
    }

    pub(crate) const fn spans(&self) -> &'tokens [Range<usize>] {
        self.spans
    }

    /// Admit nonemptiness while retaining the partition's endpoint proof.
    pub(crate) fn nonempty(self) -> Option<NonEmptySourceSpanSlice<'tokens, 'source>> {
        let (first, rest) = self.spans.split_first()?;
        let last = rest.last().unwrap_or(first);
        Some(NonEmptySourceSpanSlice {
            source: SourceSlice {
                source: self.source,
                text: &self.source.0[first.start..last.end],
                span: talkbank_model::Span::new(first.start, last.end),
            },
            spans: self.spans,
            first,
            last,
        })
    }
}

/// A partition selection with an admitted first and last range.
/// The original source bound both UTF-8 endpoints during lexer collection.
pub(crate) struct NonEmptySourceSpanSlice<'tokens, 'source> {
    source: SourceSlice<'source>,
    spans: &'tokens [Range<usize>],
    first: &'tokens Range<usize>,
    last: &'tokens Range<usize>,
}

impl<'tokens, 'source> NonEmptySourceSpanSlice<'tokens, 'source> {
    pub(crate) const fn source_slice(&self) -> SourceSlice<'source> {
        self.source
    }
    pub(crate) const fn spans(&self) -> &'tokens [Range<usize>] {
        self.spans
    }
    pub(crate) const fn first(&self) -> &'tokens Range<usize> {
        self.first
    }
    pub(crate) const fn last(&self) -> &'tokens Range<usize> {
        self.last
    }
}
