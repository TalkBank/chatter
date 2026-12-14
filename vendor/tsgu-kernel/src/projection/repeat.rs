//! Iterate a repeat through scopes of the same walked child list.

use vstd::prelude::*;
use vstd::slice::slice_subrange;

use super::{Scope, Span, first_placement, span_position};
use crate::{Placement, RepeatId};

verus! {

/// Whether the placement starts a new iteration of an enclosing repeat
/// or the repeat itself.
pub open spec fn opens_iteration(placement: Placement, begins: Seq<RepeatId>) -> bool {
    &&& placement matches Placement::Placed { arc, .. }
    &&& arc.opens matches Some(repeat)
    &&& exists|i: int| 0 <= i < begins.len() && #[trigger] begins[i] == repeat
}

const fn begins_iteration(placement: Placement, begins: &[RepeatId]) -> (opens: bool)
    ensures opens == opens_iteration(placement, begins@),
{
    #[allow(non_shorthand_field_patterns, reason = "Verus expands the shorthand pattern in the erased Rust")]
    let Placement::Placed { arc, .. } = placement else { return false; };
    let Some(repeat) = arc.opens else { return false; };
    let mut i = 0usize;
    while i < begins.len()
        invariant
            i <= begins.len(),
            placement matches Placement::Placed { arc, .. } && arc.opens == Some(repeat),
            forall|j: int| 0 <= j < i ==> #[trigger] begins@[j] != repeat,
        decreases begins.len() - i,
    {
        if begins[i].0 == repeat.0 {
            assert(exists|j: int| 0 <= j < begins@.len() && #[trigger] begins@[j] == repeat);
            return true;
        }
        i += 1;
    }
    false
}

/// The first iteration starts at the first matching child, ends after its
/// last matching child, and resumes at the next matching opening marker
/// or the end of the input. Gaps between matching children remain inside
/// the returned iteration.
pub open spec fn repeat_window<T>(
    children: Seq<(T, Placement)>,
    span: Span,
    begins: Seq<RepeatId>,
    start: int,
    end: int,
    next: int,
) -> bool {
    &&& 0 <= start < end <= next <= children.len()
    &&& super::in_span(span, children[start].1)
    &&& super::in_span(span, children[end - 1].1)
    &&& forall|i: int| 0 <= i < start ==> !super::in_span(span, #[trigger] children[i].1)
    &&& forall|i: int| start < i < next && super::in_span(span, #[trigger] children[i].1)
        ==> !opens_iteration(children[i].1, begins)
    &&& forall|i: int| end <= i < next ==> !super::in_span(span, #[trigger] children[i].1)
    &&& next < children.len() ==> super::in_span(span, children[next].1) && opens_iteration(children[next].1, begins)
}

/// Every matching child belongs to exactly one returned scope. The offset
/// in that scope recovers the original pair of payload and placement.
pub proof fn lemma_repeat_window_routes_placement<T>(
    children: Seq<(T, Placement)>,
    span: Span,
    begins: Seq<RepeatId>,
    start: int,
    end: int,
    next: int,
    index: int,
)
    requires
        repeat_window(children, span, begins, start, end, next),
        0 <= index < children.len(),
        super::in_span(span, children[index].1),
    ensures
        start <= index < end || next <= index < children.len(),
        !(start <= index < end && next <= index),
        start <= index < end ==> children.subrange(start, end)[index - start] == children[index],
        next <= index ==> children.skip(next)[index - next] == children[index],
{
    assert(start <= index);
    if end <= index < next {
        assert(!super::in_span(span, children[index].1));
    }
}

/// A walked list, span and set of opening markers determine the same
/// iteration and continuation boundaries whenever a split succeeds.
pub proof fn lemma_repeat_window_unique<T>(
    children: Seq<(T, Placement)>,
    span: Span,
    begins: Seq<RepeatId>,
    left: (int, int, int),
    right: (int, int, int),
)
    requires
        repeat_window(children, span, begins, left.0, left.1, left.2),
        repeat_window(children, span, begins, right.0, right.1, right.2),
    ensures
        left == right,
{
    let (start, end, next) = left;
    let (other_start, other_end, other_next) = right;
    if start < other_start {
        assert(!super::in_span(span, children[start].1));
    } else if other_start < start {
        assert(!super::in_span(span, children[other_start].1));
    }
    assert(start == other_start);

    if next < other_next {
        assert(super::in_span(span, children[next].1));
        assert(!opens_iteration(children[next].1, begins));
    } else if other_next < next {
        assert(super::in_span(span, children[other_next].1));
        assert(!opens_iteration(children[other_next].1, begins));
    }
    assert(next == other_next);

    if end < other_end {
        assert(!super::in_span(span, children[other_end - 1].1));
    } else if other_end < end {
        assert(!super::in_span(span, children[end - 1].1));
    }
}

/// One iteration and the remaining children of the same slice.
pub struct RepeatSplit<'c, T> {
    iteration: Scope<'c, T>,
    remaining: Scope<'c, T>,
}

impl<'c, T> RepeatSplit<'c, T> {
    pub closed spec fn iteration_view(self) -> Seq<(T, Placement)> {
        self.iteration.view()
    }

    pub closed spec fn remaining_view(self) -> Seq<(T, Placement)> {
        self.remaining.view()
    }

    /// Children belonging to the iteration.
    #[must_use]
    pub const fn iteration(&self) -> (scope: Scope<'c, T>)
        ensures scope.view() == self.iteration_view(),
    {
        self.iteration
    }

    /// The suffix beginning at the next iteration, if any.
    #[must_use]
    pub const fn remaining(&self) -> (scope: Scope<'c, T>)
        ensures scope.view() == self.remaining_view(),
    {
        self.remaining
    }
}

/// Split out the first repeat iteration, retaining both slices from the
/// input. Children outside the span between iterations are scanned once.
#[must_use]
pub fn split_repeat<'c, T>(
    scope: Scope<'c, T>,
    span: Span,
    begins: &[RepeatId],
) -> (out: Option<RepeatSplit<'c, T>>)
    ensures
        match out {
            None => forall|i: int| 0 <= i < scope.view().len() ==> !super::in_span(span, #[trigger] scope.view()[i].1),
            Some(split) => {
                &&& split.remaining_view().len() < scope.view().len()
                &&& exists|start: int, end: int, next: int|
                    #[trigger] repeat_window(scope.view(), span, begins@, start, end, next)
                    && split.iteration_view() == scope.view().subrange(start, end)
                    && split.remaining_view() == scope.view().subrange(next, scope.view().len() as int)
            },
        },
{
    let children = scope.children;
    let (start, _, _) = first_placement(children, span)?;
    assert(start < children.len());
    let mut next = start + 1;
    let mut end = next;
    while next < children.len()
        invariant
            start < end <= next <= children.len(),
            super::in_span(span, children@[start as int].1),
            super::in_span(span, children@[end - 1].1),
            forall|i: int| 0 <= i < start ==> !super::in_span(span, #[trigger] children@[i].1),
            forall|i: int| start < i < next && super::in_span(span, #[trigger] children@[i].1)
                ==> !opens_iteration(children@[i].1, begins@),
            forall|i: int| end <= i < next ==> !super::in_span(span, #[trigger] children@[i].1),
        ensures
            next < children.len() ==> super::in_span(span, children@[next as int].1)
                && opens_iteration(children@[next as int].1, begins@),
        decreases children.len() - next,
    {
        let placement = children[next].1;
        if span_position(span, placement).is_some() {
            if begins_iteration(placement, begins) {
                break;
            }
            end = next + 1;
        }
        next += 1;
    }
    assert(repeat_window(children@, span, begins@, start as int, end as int, next as int));
    Some(RepeatSplit {
        iteration: Scope { children: slice_subrange(children, start, end) },
        remaining: Scope { children: slice_subrange(children, next, children.len()) },
    })
}

/// Placements belonging to a repeat, in their original child order.
pub open spec fn matching_children<T>(children: Seq<(T, Placement)>, span: Span) -> Seq<(T, Placement)> {
    children.filter(|entry: (T, Placement)| super::in_span(span, entry.1))
}

proof fn lemma_repeat_window_preserves_order<T>(
    children: Seq<(T, Placement)>,
    span: Span,
    begins: Seq<RepeatId>,
    start: int,
    end: int,
    next: int,
)
    requires
        repeat_window(children, span, begins, start, end, next),
    ensures
        matching_children(children, span)
            == matching_children(children.subrange(start, end), span)
                + matching_children(children.skip(next), span),
{
    let before = children.take(start);
    let iteration = children.subrange(start, end);
    let gap = children.subrange(end, next);
    let remaining = children.skip(next);
    let through_iteration = children.take(end);
    let consumed = children.take(next);
    assert(before + iteration =~= through_iteration);
    assert(through_iteration + gap =~= consumed);
    assert(consumed + remaining =~= children);
    let matches = |entry: (T, Placement)| super::in_span(span, entry.1);
    assert forall|i: int| 0 <= i < before.len() implies !matches(#[trigger] before[i]) by {
        assert(before[i] == children[i]);
    }
    assert forall|i: int| 0 <= i < gap.len() implies !matches(#[trigger] gap[i]) by {
        assert(gap[i] == children[end + i]);
    }
    before.lemma_all_neg_filter_empty(matches);
    gap.lemma_all_neg_filter_empty(matches);
    Seq::filter_distributes_over_add(before, iteration, matches);
    Seq::filter_distributes_over_add(through_iteration, gap, matches);
    Seq::filter_distributes_over_add(consumed, remaining, matches);
    assert(before.filter(matches) + iteration.filter(matches) =~= iteration.filter(matches));
    assert(iteration.filter(matches) + gap.filter(matches) =~= iteration.filter(matches));
}

/// An unread scope tied to the repeat that owns it. Progress carries that
/// same span and opening markers forward with the remaining scope.
pub struct RepeatCursor<'c, T> {
    unread: Scope<'c, T>,
    span: Span,
    begins: &'c [RepeatId],
}

impl<'c, T> RepeatCursor<'c, T> {
    pub closed spec fn unread_view(self) -> Seq<(T, Placement)> {
        self.unread.view()
    }

    pub closed spec fn span_view(self) -> Span {
        self.span
    }

    pub closed spec fn begins_view(self) -> Seq<RepeatId> {
        self.begins@
    }

    /// Start reading iterations in a walked scope.
    #[must_use]
    pub const fn new(scope: Scope<'c, T>, span: Span, begins: &'c [RepeatId]) -> (cursor: Self)
        ensures
            cursor.unread_view() == scope.view(),
            cursor.span_view() == span,
            cursor.begins_view() == begins@,
    {
        Self { unread: scope, span, begins }
    }

    /// Yield the next iteration and carry the remaining scope forward.
    #[must_use]
    pub fn advance(self) -> (out: Option<(Scope<'c, T>, Self)>)
        ensures
            match out {
                None => matching_children(self.unread_view(), self.span_view()).len() == 0,
                Some((iteration, next_cursor)) => {
                    &&& next_cursor.span_view() == self.span_view()
                    &&& next_cursor.begins_view() == self.begins_view()
                    &&& next_cursor.unread_view().len() < self.unread_view().len()
                    &&& matching_children(self.unread_view(), self.span_view())
                        == matching_children(iteration.view(), self.span_view())
                            + matching_children(next_cursor.unread_view(), self.span_view())
                    &&& exists|start: int, end: int, next: int|
                        #[trigger] repeat_window(self.unread_view(), self.span_view(),
                            self.begins_view(), start, end, next)
                        && iteration.view() == self.unread_view().subrange(start, end)
                        && next_cursor.unread_view() == self.unread_view().skip(next)
                },
            },
    {
        match split_repeat(self.unread, self.span, self.begins) {
            Some(split) => {
                proof {
                    let children = self.unread_view();
                    let (start, end, next) = choose|start: int, end: int, next: int|
                        #[trigger] repeat_window(children, self.span, self.begins@, start, end, next)
                        && split.iteration_view() == children.subrange(start, end)
                        && split.remaining_view() == children.skip(next);
                    lemma_repeat_window_preserves_order(children, self.span, self.begins@, start, end, next);
                }
                Some((split.iteration, Self { unread: split.remaining, ..self }))
            },
            None => {
                proof {
                    self.unread_view().lemma_all_neg_filter_empty(
                        |entry: (T, Placement)| super::in_span(self.span_view(), entry.1),
                    );
                }
                None
            },
        }
    }
}

} // verus!
