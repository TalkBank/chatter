//! Allocation capacity derived from Tree-sitter child counts.

use tree_sitter::Node;

/// An allocation-capacity estimate expressed in Tree-sitter's `u32` count
/// domain.
///
/// Tree-sitter 0.27 deliberately uses `u32` for child counts and indices,
/// whereas Rust collections use `usize`. Keeping the estimate wrapped until
/// allocation prevents it from being confused with a child index and gives
/// the conversion one fail-safe boundary. On a target whose `usize` cannot
/// represent the estimate, parsing remains correct and merely skips the
/// reservation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ChildCapacity(u32);

impl ChildCapacity {
    /// Use a node's complete child count as an upper-bound estimate.
    pub(crate) fn for_node(node: Node<'_>) -> Self {
        Self(node.child_count())
    }

    /// Use half a node's child count as the upper bound, for a node whose
    /// children come in pairs that each yield at most one value.
    pub(crate) fn for_pairs_of(node: Node<'_>) -> Self {
        Self(node.child_count() / 2)
    }

    /// Convert an estimate to a collection hint, if the platform can hold it.
    pub(crate) fn estimate(self) -> usize {
        usize::try_from(self.0).unwrap_or_default()
    }

    /// Create an empty vector, reserving the estimate when it fits `usize`.
    pub(crate) fn into_vec<T>(self) -> Vec<T> {
        let mut values = Vec::new();
        // Capacity is only a performance hint. Allocation failure must not
        // turn otherwise recoverable parsing into a panic or abort.
        let _ = values.try_reserve_exact(self.estimate());
        values
    }
}
