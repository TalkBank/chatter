//! Compose the walk, repeat and member contracts over an original observation range.

use vstd::prelude::*;

verus! {

pub open spec fn observed_member<T>(
    items: Seq<(T, crate::Child)>,
    trace: Seq<crate::Placement>,
    lo: int,
    hi: int,
    position: crate::Pos,
    member: super::Member<T>,
) -> bool {
    use super::{Member, fills};
    use crate::Lexical;
    match member {
        Member::Absent => forall|j: int| lo <= j < hi ==> !fills(#[trigger] trace[j], position),
        Member::Present(_) | Member::Missing(_) => exists|i: int| {
            &&& lo <= i < hi
            &&& fills(#[trigger] trace[i], position)
            &&& member == match trace[i]->Placed_lexical {
                Lexical::Concrete => Member::Present(items[i].0),
                Lexical::Missing => Member::Missing(items[i].0),
            }
            &&& forall|j: int| i < j < hi ==> !fills(#[trigger] trace[j], position)
        },
    }
}

/// A member queried in a contiguous scope of one reconstruction denotes the
/// original observation at its last matching ordinal in that range. The root
/// uses the entire range; an iteration supplies the range from its split.
pub proof fn lemma_member_from_observations<T>(
    table: crate::Table<'_>,
    items: Seq<(T, crate::Child)>,
    walk: &crate::Reconstruction<T>,
    lo: int,
    hi: int,
    position: crate::Pos,
    member: super::Member<T>,
)
    requires
        0 <= lo <= hi <= items.len(),
        walk.child_view().len() == items.len(),
        forall|i: int| 0 <= i < items.len() ==> #[trigger] walk.child_view()[i]
            == (items[i].0, crate::spec_walk(table, crate::observations(items))[i]),
        super::member_of(walk.child_view().subrange(lo, hi), position, member),
    ensures
        observed_member(items, crate::spec_walk(table, crate::observations(items)), lo, hi, position, member),
{
    use super::{Member, fills, last_at};
    use crate::{Lexical, observations, spec_walk};
    let window = walk.child_view().subrange(lo, hi);
    let trace = spec_walk(table, observations(items));
    assert forall|j: int| lo <= j < hi implies #[trigger] window[j - lo]
        == (items[j].0, trace[j]) by {
        assert(window[j - lo] == walk.child_view()[j]);
    }
    match member {
        Member::Absent => {
            assert forall|j: int| lo <= j < hi implies !fills(#[trigger] trace[j], position) by {
                assert(!fills(window[j - lo].1, position));
            }
        },
        Member::Present(_) | Member::Missing(_) => {
            let offset = choose|j: int| #[trigger] last_at(window, position, j)
                && member == super::member_value(window[j]);
            let i = lo + offset;
            assert(fills(trace[i], position));
            assert forall|j: int| i < j < hi implies !fills(#[trigger] trace[j], position) by {
                assert(!fills(window[j - lo].1, position));
            }
            assert(member == match trace[i]->Placed_lexical {
                Lexical::Concrete => Member::Present(items[i].0),
                Lexical::Missing => Member::Missing(items[i].0),
            });
        },
    }
}

/// Rebase the windows of a successful repeat advance to the original walk.
/// The new cursor can supply the input range on the next advance, and the
/// returned iteration can supply it for a nested repeat or member lookup.
pub proof fn lemma_repeat_scopes_in_walk<T>(
    walk: &crate::Reconstruction<T>,
    lo: int,
    hi: int,
    cursor: super::RepeatCursor<'_, T>,
    iteration: super::Scope<'_, T>,
    remaining: super::RepeatCursor<'_, T>,
) -> (bounds: (int, int, int))
    requires
        0 <= lo <= hi <= walk.child_view().len(),
        cursor.unread_view() == walk.child_view().subrange(lo, hi),
        exists|start: int, end: int, next: int|
            #[trigger] super::repeat_window(
                cursor.unread_view(), cursor.span_view(), cursor.begins_view(), start, end, next,
            )
            && iteration.view() == cursor.unread_view().subrange(start, end)
            && remaining.unread_view() == cursor.unread_view().skip(next),
    ensures
        lo <= bounds.0 < bounds.1 <= bounds.2 <= hi,
        lo < bounds.2,
        iteration.view() == walk.child_view().subrange(bounds.0, bounds.1),
        remaining.unread_view() == walk.child_view().subrange(bounds.2, hi),
        super::repeat_window(
            cursor.unread_view(), cursor.span_view(), cursor.begins_view(),
            bounds.0 - lo, bounds.1 - lo, bounds.2 - lo,
        ),
        forall|i: int| lo <= i < hi && super::in_span(cursor.span_view(), #[trigger] walk.child_view()[i].1)
            ==> bounds.0 <= i < bounds.1 || bounds.2 <= i < hi,
{
    let unread = cursor.unread_view();
    let (start, end, next) = choose|start: int, end: int, next: int|
        #[trigger] super::repeat_window(unread, cursor.span_view(), cursor.begins_view(), start, end, next)
        && iteration.view() == unread.subrange(start, end)
        && remaining.unread_view() == unread.skip(next);
    let start_in_walk = lo + start;
    let end_in_walk = lo + end;
    let next_in_walk = lo + next;
    let children = walk.child_view();
    assert(unread.subrange(start, end) =~= children.subrange(start_in_walk, end_in_walk));
    assert(unread.skip(next) =~= children.subrange(next_in_walk, hi));
    assert forall|i: int| lo <= i < hi && super::in_span(cursor.span_view(), #[trigger] children[i].1)
        implies start_in_walk <= i < end_in_walk || next_in_walk <= i < hi by {
        assert(unread[i - lo] == children[i]);
        super::lemma_repeat_window_routes_placement(
            unread, cursor.span_view(), cursor.begins_view(), start, end, next, i - lo,
        );
    }
    (start_in_walk, end_in_walk, next_in_walk)
}

/// A repeat that has exhausted its unread scope has no remaining matching
/// placement in that range of the original walk.
pub proof fn lemma_exhausted_repeat_in_walk<T>(
    walk: &crate::Reconstruction<T>,
    lo: int,
    hi: int,
    cursor: super::RepeatCursor<'_, T>,
)
    requires
        0 <= lo <= hi <= walk.child_view().len(),
        cursor.unread_view() == walk.child_view().subrange(lo, hi),
        super::matching_children(cursor.unread_view(), cursor.span_view()).len() == 0,
    ensures
        forall|i: int| lo <= i < hi ==> !super::in_span(cursor.span_view(), #[trigger] walk.child_view()[i].1),
{
    let children = walk.child_view();
    let unread = cursor.unread_view();
    let span = cursor.span_view();
    let matches = |entry: (T, crate::Placement)| super::in_span(span, entry.1);
    assert forall|i: int| lo <= i < hi implies !super::in_span(span, #[trigger] children[i].1) by {
        assert(unread[i - lo] == children[i]);
        if matches(unread[i - lo]) {
            unread.lemma_filter_contains(matches, i - lo);
            assert(!unread.filter(matches).contains(children[i]));
        }
    }
}

/// Transport the first-position decision of a choice or optional through a
/// nested scope to the corresponding ordinal of the original walk.
pub proof fn lemma_first_position_in_walk<T>(
    walk: &crate::Reconstruction<T>,
    lo: int,
    hi: int,
    scope: super::Scope<'_, T>,
    span: super::Span,
    first: Option<crate::Pos>,
)
    requires
        0 <= lo <= hi <= walk.child_view().len(),
        scope.view() == walk.child_view().subrange(lo, hi),
        match first {
            None => forall|i: int| 0 <= i < scope.view().len()
                ==> !super::in_span(span, #[trigger] scope.view()[i].1),
            Some(position) => exists|i: int| #[trigger] super::first_in_span(scope.view(), span, i, position),
        },
    ensures
        match first {
            None => forall|i: int| lo <= i < hi
                ==> !super::in_span(span, #[trigger] walk.child_view()[i].1),
            Some(position) => exists|i: int| {
                &&& lo <= i < hi
                &&& super::in_span(span, #[trigger] walk.child_view()[i].1)
                &&& super::fills(walk.child_view()[i].1, position)
                &&& forall|j: int| lo <= j < i
                    ==> !super::in_span(span, #[trigger] walk.child_view()[j].1)
            },
        },
{
    let children = walk.child_view();
    let window = scope.view();
    match first {
        None => {
            assert forall|j: int| lo <= j < hi implies !super::in_span(span, #[trigger] children[j].1) by {
                assert(window[j - lo] == children[j]);
            }
        },
        Some(position) => {
            let local = choose|i: int| #[trigger] super::first_in_span(window, span, i, position);
            let first_in_walk = lo + local;
            assert(window[local] == children[first_in_walk]);
            assert(super::in_span(span, children[first_in_walk].1));
            assert forall|j: int| lo <= j < first_in_walk
                implies !super::in_span(span, #[trigger] children[j].1) by {
                assert(window[j - lo] == children[j]);
            }
        },
    }
}

} // verus!
