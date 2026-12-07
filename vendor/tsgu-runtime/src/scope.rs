//! Views over a walked child list: the one projector every generated view
//! module reads its children through.
//!
//! A view is a scope (a contiguous range of the walked children) read
//! through the positions of one part of the rule body. Positions are
//! numbered in order, so every part covers a contiguous span of them:
//!
//! - a position's member is the last child in the scope placed there;
//! - a repeat's iterations split the scope at each child whose transition
//!   begins a new iteration of that repeat or of a repeat enclosing it;
//! - a choice takes the alternative of the first child placed in its span,
//!   on a damaged list as on a clean one, and every child stays in the
//!   ordered list either way.
//!
//! The generator's property test (`views_read_back_the_derivation`) reads
//! derivations back through exactly this module, so the tested code is the
//! shipped code.

use std::iter::FusedIterator;

pub use tsgu_kernel::projection::{Member, Scope, SelectedMember, Selection, Span, select};
use tsgu_kernel::{Pos, RepeatId, projection};

/// The member at `position`: the last child in the scope placed there.
#[must_use]
#[allow(
    clippy::missing_const_for_fn,
    reason = "Const eligibility would trigger this lint in already generated accessors"
)]
pub fn member<T: Copy>(scope: &Scope<'_, T>, position: Pos) -> Member<T> {
    projection::member(scope, position)
}

/// The position of the first child in the scope placed within `span`.
#[must_use]
#[allow(
    clippy::missing_const_for_fn,
    reason = "Const eligibility would trigger this lint in already generated accessors"
)]
pub fn first_position<T>(scope: &Scope<'_, T>, span: Span) -> Option<Pos> {
    projection::first_position(scope, span)
}

/// The iterations of a repeat within a scope.
///
/// `span` is the positions one iteration covers, and `begins` the repeat itself with every repeat of
/// the rule that encloses it, any of whose new iterations begins one of
/// this repeat. The first child placed in the span begins an iteration
/// too, and an iteration's scope ends at its last child placed in the span.
#[must_use]
pub const fn iterations<'c, T>(
    scope: &Scope<'c, T>,
    span: Span,
    begins: &'c [RepeatId],
) -> Iterations<'c, T> {
    Iterations {
        remaining: Some(*scope),
        span,
        begins,
    }
}

/// The iterations of one repeat, each as the scope of its children.
pub struct Iterations<'c, T> {
    remaining: Option<Scope<'c, T>>,
    span: Span,
    begins: &'c [RepeatId],
}

impl<'c, T> Iterator for Iterations<'c, T> {
    type Item = Scope<'c, T>;

    fn next(&mut self) -> Option<Self::Item> {
        let split = projection::split_repeat(self.remaining.take()?, self.span, self.begins)?;
        self.remaining = Some(split.remaining());
        Some(split.iteration())
    }
}

impl<T> FusedIterator for Iterations<'_, T> {}
