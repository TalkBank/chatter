//! Source-bound ordinal traversal for immutable retained relationship rows.

use std::ops::Range;

/// Each private row owner supplies its actual population and lookup together.
/// Imported row count is its supplied slice length, including absent endpoints.
/// Row lookup projects retained values. Counting and skipping can omit those reads.
pub(super) trait RowSource {
    type Pair;
    fn row_count(&self) -> usize;
    fn row_at(&self, ordinal: usize) -> Option<Self::Pair>;
}

/// The constructor derives its complete ordinal range from the borrowed owner.
/// Standard range transitions carry exhaustion and bounded skipping forward.
pub(super) struct RowCursor<'a, S> {
    source: &'a S,
    remaining: Range<usize>,
}
impl<'a, S: RowSource> RowCursor<'a, S> {
    pub(super) fn new(source: &'a S) -> Self {
        Self {
            source,
            remaining: 0..source.row_count(),
        }
    }
}
impl<S: RowSource> Iterator for RowCursor<'_, S> {
    type Item = S::Pair;

    fn next(&mut self) -> Option<Self::Item> {
        self.source.row_at(self.remaining.next()?)
    }
    fn nth(&mut self, n: usize) -> Option<Self::Item> {
        self.source.row_at(self.remaining.nth(n)?)
    }
    fn last(mut self) -> Option<Self::Item> {
        self.source.row_at(self.remaining.next_back()?)
    }
    fn count(self) -> usize {
        self.remaining.len()
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.remaining.size_hint()
    }
}
impl<S: RowSource> ExactSizeIterator for RowCursor<'_, S> {}
