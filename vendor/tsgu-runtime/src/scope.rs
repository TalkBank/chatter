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

use std::ops::Range;

use tsgu_kernel::{Lexical, Placement, Pos, Recovery, RepeatId};

/// What the projector reads of a child's placement. Positions and repeats
/// are the kernel's own types all the way from the generated tables, so an
/// index into the child list can never be read as either.
pub trait Placed {
    /// The position the child fills, if it was placed.
    fn position(&self) -> Option<Pos>;
    /// The repeat whose new iteration the child's transition begins, if any.
    fn opens(&self) -> Option<RepeatId>;
    /// Whether the placed child is a zero-width child the parser inserted.
    fn missing(&self) -> bool;
}

/// One position of a view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Member<T> {
    /// The child placed there.
    Present(T),
    /// The zero-width child the parser inserted there.
    Missing(T),
    /// No child was placed there.
    Absent,
}

/// The positions one part of a rule body covers: a half-open range of
/// them, which is contiguous because positions are numbered in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    start: Pos,
    end: Pos,
}

impl Span {
    /// The positions from `start` up to, not including, `end`.
    #[must_use]
    pub const fn new(start: Pos, end: Pos) -> Self {
        Self { start, end }
    }

    /// Whether `position` is one of the span's.
    #[must_use]
    pub const fn contains(self, position: Pos) -> bool {
        self.start.0 <= position.0 && position.0 < self.end.0
    }
}

/// The children a view reads: a range of the walked list, as its bounds so
/// a view can copy it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scope {
    start: usize,
    end: usize,
}

impl Scope {
    /// Every child of the node: the scope of exactly these children.
    #[must_use]
    pub const fn of<T, P>(children: &[(T, P)]) -> Self {
        Self {
            start: 0,
            end: children.len(),
        }
    }

    /// The scope's indices into the walked list.
    const fn range(self) -> Range<usize> {
        self.start..self.end
    }
}

/// The scope's children with their indices.
fn within<'c, T, P>(
    children: &'c [(T, P)],
    scope: &Scope,
) -> impl DoubleEndedIterator<Item = (usize, &'c (T, P))> + 'c {
    let range = scope.range();
    // `skip` on a slice iterator is constant time.
    children
        .iter()
        .enumerate()
        .skip(range.start)
        .take(range.len())
}

/// The member at `position`: the last child in the scope placed there.
#[must_use]
pub fn member<T: Copy, P: Placed>(children: &[(T, P)], scope: &Scope, position: Pos) -> Member<T> {
    within(children, scope)
        .rev()
        .find(|(_, (_, placed))| placed.position() == Some(position))
        .map_or(Member::Absent, |(_, &(child, ref placed))| {
            if placed.missing() {
                Member::Missing(child)
            } else {
                Member::Present(child)
            }
        })
}

/// The position of the first child in the scope placed within `span`.
#[must_use]
pub fn first_position<T, P: Placed>(children: &[(T, P)], scope: &Scope, span: Span) -> Option<Pos> {
    within(children, scope).find_map(|(_, (_, placed))| {
        placed
            .position()
            .filter(|&position| span.contains(position))
    })
}

/// The iterations of a repeat within a scope.
///
/// `span` is the positions one iteration covers, and `begins` the repeat itself with every repeat of
/// the rule that encloses it, any of whose new iterations begins one of
/// this repeat. The first child placed in the span begins an iteration
/// too, and an iteration's scope ends at its last child placed in the span.
#[must_use]
pub const fn iterations<'c, T, P: Placed>(
    children: &'c [(T, P)],
    scope: &Scope,
    span: Span,
    begins: &'c [RepeatId],
) -> Iterations<'c, T, P> {
    Iterations {
        children,
        scope: scope.range(),
        span,
        begins,
    }
}

/// The iterations of one repeat, each as the scope of its children.
pub struct Iterations<'c, T, P> {
    children: &'c [(T, P)],
    scope: Range<usize>,
    span: Span,
    begins: &'c [RepeatId],
}

impl<T, P: Placed> Iterations<'_, T, P> {
    fn in_span(&self, index: usize) -> Option<&P> {
        self.children
            .get(index)
            .map(|(_, placed)| placed)
            .filter(|placed| {
                placed
                    .position()
                    .is_some_and(|position| self.span.contains(position))
            })
    }
}

impl<T, P: Placed> Iterator for Iterations<'_, T, P> {
    type Item = Scope;

    fn next(&mut self) -> Option<Scope> {
        let start = self
            .scope
            .clone()
            .find(|&index| self.in_span(index).is_some())?;
        let mut end = start + 1;
        for index in start + 1..self.scope.end {
            match self.in_span(index) {
                Some(placed)
                    if placed
                        .opens()
                        .is_some_and(|repeat| self.begins.contains(&repeat)) =>
                {
                    break;
                }
                Some(_) => end = index + 1,
                None => {}
            }
        }
        self.scope = end..self.scope.end;
        Some(Scope { start, end })
    }
}

/// The kernel's placements, read by the projector: a placed child's
/// position and opened repeat are its transition's; an extra or a listed
/// child fills no position.
impl Placed for Placement {
    fn position(&self) -> Option<Pos> {
        match self {
            Self::Placed { arc, .. } => Some(arc.target),
            Self::Extra | Self::Listed(Recovery::Error | Recovery::Unexpected) => None,
        }
    }

    fn opens(&self) -> Option<RepeatId> {
        match self {
            Self::Placed { arc, .. } => arc.opens,
            Self::Extra | Self::Listed(Recovery::Error | Recovery::Unexpected) => None,
        }
    }

    fn missing(&self) -> bool {
        matches!(
            self,
            Self::Placed {
                lexical: Lexical::Missing,
                ..
            }
        )
    }
}
