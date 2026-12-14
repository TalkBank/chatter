//! Member, choice and repeat selection over a walked child slice.

use vstd::prelude::*;
use vstd::slice::slice_subrange;

use super::{Lexical, Placement, Pos, Reconstruction};

pub mod observations;
mod repeat;

pub use repeat::*;

verus! {

/// A contiguous scope of a verified walk. A root borrows the whole
/// reconstruction; a repeat iteration borrows part of the enclosing scope.
#[derive(Debug, PartialEq, Eq)]
pub struct Scope<'c, T> {
    children: &'c [(T, Placement)],
}

impl<'c, T> Scope<'c, T> {
    /// The placements and their payloads, in scope order.
    pub closed spec fn view(self) -> Seq<(T, Placement)> {
        self.children@
    }

    /// The root scope, borrowed from one verified walk.
    #[must_use]
    pub const fn of(reconstruction: &'c Reconstruction<T>) -> (scope: Self)
        ensures scope.view() == reconstruction.child_view(),
    {
        Self { children: reconstruction.children() }
    }
}

/// The positions a part of the body covers, from start up to end.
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

    pub closed spec fn includes(self, position: Pos) -> bool {
        self.start.0 <= position.0 && position.0 < self.end.0
    }

    /// Whether `position` is in this span.
    #[must_use]
    pub const fn contains(self, position: Pos) -> (inside: bool)
        ensures inside == self.includes(position),
    {
        self.start.0 <= position.0 && position.0 < self.end.0
    }
}

/// Whether the child fills a position in the span.
pub open spec fn in_span(span: Span, placement: Placement) -> bool {
    &&& placement matches Placement::Placed { arc, .. }
    &&& span.includes(arc.target)
}

/// The child that fills a position in a generated view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Member<T> {
    /// The child placed there.
    Present(T),
    /// The zero-width child the parser inserted there.
    Missing(T),
    /// No child was placed there.
    Absent,
}

pub open spec fn fills(placement: Placement, position: Pos) -> bool {
    &&& placement matches Placement::Placed { arc, .. }
    &&& arc.target == position
}

pub open spec fn member_value<T>(entry: (T, Placement)) -> Member<T> {
    match entry.1 {
        Placement::Placed { lexical: Lexical::Concrete, .. } => Member::Present(entry.0),
        Placement::Placed { lexical: Lexical::Missing, .. } => Member::Missing(entry.0),
        Placement::Extra | Placement::Listed(_) => Member::Absent,
    }
}

/// A member backed by a placement, preserving its lexical status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectedMember<T> {
    /// The child placed there.
    Present(T),
    /// The zero-width child the parser inserted there.
    Missing(T),
}

impl<T> SelectedMember<T> {
    pub open spec fn as_member(self) -> Member<T> {
        match self {
            Self::Present(child) => Member::Present(child),
            Self::Missing(child) => Member::Missing(child),
        }
    }
}

impl<T: Copy> SelectedMember<T> {
    const fn classify(child: T, lexical: Lexical) -> (out: Self)
        ensures
            out.as_member() == match lexical {
                Lexical::Concrete => Member::Present(child),
                Lexical::Missing => Member::Missing(child),
            },
    {
        match lexical {
            Lexical::Concrete => Self::Present(child),
            Lexical::Missing => Self::Missing(child),
        }
    }
}

pub open spec fn last_at<T>(children: Seq<(T, Placement)>, position: Pos, index: int) -> bool {
    &&& 0 <= index < children.len()
    &&& fills(children[index].1, position)
    &&& forall|j: int| index < j < children.len() ==> !fills(#[trigger] children[j].1, position)
}

pub open spec fn member_of<T>(
    children: Seq<(T, Placement)>,
    position: Pos,
    out: Member<T>,
) -> bool {
    match out {
        Member::Absent => forall|j: int| 0 <= j < children.len()
            ==> !fills(#[trigger] children[j].1, position),
        Member::Present(_) | Member::Missing(_) => exists|i: int|
            #[trigger] last_at(children, position, i) && out == member_value(children[i]),
    }
}

const fn last_placement<T: Copy>(
    children: &[(T, Placement)],
    position: Pos,
) -> (out: Option<SelectedMember<T>>)
    ensures
        match out {
            Some(selected) => exists|i: int| #[trigger] last_at(children@, position, i)
                && selected.as_member() == member_value(children@[i]),
            None => forall|j: int| 0 <= j < children@.len() ==> !fills(#[trigger] children@[j].1, position),
        },
{
    let mut end = children.len();
    while end > 0
        invariant
            end <= children.len(),
            forall|j: int| end <= j < children@.len() ==> !fills(#[trigger] children@[j].1, position),
        decreases end,
    {
        end -= 1;
        let (child, placement) = children[end];
        match placement {
            Placement::Placed { arc, lexical, .. } if arc.target.0 == position.0 => {
                let result = SelectedMember::classify(child, lexical);
                assert(last_at(children@, position, end as int));
                return Some(result);
            }
            Placement::Placed { .. } | Placement::Extra | Placement::Listed(_) => (),
        }
    }
    None
}

/// Select the last child at this position, preserving its payload and
/// whether Tree-sitter inserted it.
#[must_use]
pub const fn member<T: Copy>(scope: &Scope<'_, T>, position: Pos) -> (out: Member<T>)
    ensures member_of(scope.view(), position, out),
{
    match last_placement(scope.children, position) {
        Some(selected) => {
            let result = match selected {
                SelectedMember::Present(child) => Member::Present(child),
                SelectedMember::Missing(child) => Member::Missing(child),
            };
            proof {
                let i = choose|i: int| #[trigger] last_at(scope.view(), position, i)
                    && selected.as_member() == member_value(scope.view()[i]);
                assert(result == member_value(scope.view()[i]));
            }
            result
        }
        None => Member::Absent,
    }
}

const fn span_position(span: Span, placement: Placement) -> (out: Option<(Pos, Lexical)>)
    ensures
        match out {
            Some((position, lexical)) => in_span(span, placement) && fills(placement, position)
                && placement->Placed_lexical == lexical,
            None => !in_span(span, placement),
        },
{
    match placement {
        Placement::Placed { arc, lexical, .. } if span.contains(arc.target) => Some((arc.target, lexical)),
        Placement::Placed { .. } | Placement::Extra | Placement::Listed(_) => None,
    }
}

pub open spec fn first_in_span<T>(
    children: Seq<(T, Placement)>,
    span: Span,
    i: int,
    position: Pos,
) -> bool {
    &&& 0 <= i < children.len()
    &&& in_span(span, children[i].1)
    &&& fills(children[i].1, position)
    &&& forall|j: int| 0 <= j < i ==> !in_span(span, #[trigger] children[j].1)
}

const fn first_placement<T>(children: &[(T, Placement)], span: Span) -> (out: Option<(usize, Pos, Lexical)>)
    ensures
        match out {
            Some((i, position, lexical)) => first_in_span(children@, span, i as int, position)
                && children@[i as int].1->Placed_lexical == lexical,
            None => forall|j: int| 0 <= j < children@.len()
                ==> !in_span(span, #[trigger] children@[j].1),
        },
{
    let mut i = 0usize;
    while i < children.len()
        invariant
            i <= children.len(),
            forall|j: int| 0 <= j < i ==> !in_span(span, #[trigger] children@[j].1),
        decreases children.len() - i,
    {
        if let Some((position, lexical)) = span_position(span, children[i].1) {
            return Some((i, position, lexical));
        }
        i += 1;
    }
    None
}

/// Select the position of the first child placed in the span.
#[must_use]
pub const fn first_position<T>(scope: &Scope<'_, T>, span: Span) -> (out: Option<Pos>)
    ensures
        match out {
            Some(position) => exists|i: int| #[trigger] first_in_span(scope.view(), span, i, position),
            None => forall|j: int| 0 <= j < scope.view().len()
                ==> !in_span(span, #[trigger] scope.view()[j].1),
        },
{
    let children = scope.children;
    match first_placement(children, span) {
        Some((_index, position, _)) => {
            let selected = Some(position);
            assert(first_in_span(scope.view(), span, _index as int, selected->0));
            selected
        },
        None => None,
    }
}

/// A placed position and the rest of the same child scope.
pub struct Selection<'c, T> {
    position: Pos,
    first: SelectedMember<T>,
    tail: &'c [(T, Placement)],
}

impl<T> Selection<'_, T> {
    pub closed spec fn begins_at(self, children: Seq<(T, Placement)>, span: Span, index: int) -> bool {
        &&& first_in_span(children, span, index, self.position)
        &&& self.first.as_member() == member_value(children[index])
        &&& self.tail@ == children.skip(index + 1)
    }

    pub closed spec fn selected_position(self) -> Pos {
        self.position
    }

    pub closed spec fn ends_with(self, result: SelectedMember<T>) -> bool {
        ||| exists|i: int| #[trigger] last_at(self.tail@, self.position, i)
                && result.as_member() == member_value(self.tail@[i])
        ||| (result == self.first
                && forall|j: int| 0 <= j < self.tail@.len()
                    ==> !fills(#[trigger] self.tail@[j].1, self.position))
    }

    /// The selection and last lookup compose to the ordinary last-member
    /// policy over the entire original scope.
    pub proof fn lemma_last_in_scope(
        self,
        children: Seq<(T, Placement)>,
        span: Span,
        first_index: int,
        result: SelectedMember<T>,
    ) -> (index: int)
        requires
            self.begins_at(children, span, first_index),
            self.ends_with(result),
        ensures
            last_at(children, self.selected_position(), index),
            result.as_member() == member_value(children[index]),
    {
        let position = self.position;
        let tail = self.tail@;
        if exists|j: int| #[trigger] last_at(tail, position, j)
            && result.as_member() == member_value(tail[j]) {
            let j = choose|j: int| #[trigger] last_at(tail, position, j)
                && result.as_member() == member_value(tail[j]);
            let i = first_index + 1 + j;
            assert(tail[j] == children[i]);
            assert forall|k: int| i < k < children.len()
                implies !fills(#[trigger] children[k].1, position) by {
                assert(children[k] == tail[k - first_index - 1]);
            }
            assert(last_at(children, position, i));
            i
        } else {
            assert forall|k: int| first_index < k < children.len()
                implies !fills(#[trigger] children[k].1, position) by {
                assert(children[k] == tail[k - first_index - 1]);
            }
            assert(last_at(children, position, first_index));
            first_index
        }
    }

    /// A selected result is the ordinary member of its position in the
    /// same scope. In particular, the ordinary lookup cannot report absence.
    pub proof fn lemma_selection_matches_member(
        self,
        children: Seq<(T, Placement)>,
        span: Span,
        first_index: int,
        selected: SelectedMember<T>,
        ordinary: Member<T>,
    )
        requires
            self.begins_at(children, span, first_index),
            self.ends_with(selected),
            match ordinary {
                Member::Absent => forall|j: int| 0 <= j < children.len()
                    ==> !fills(#[trigger] children[j].1, self.selected_position()),
                Member::Present(_) | Member::Missing(_) =>
                    exists|i: int| #[trigger] last_at(children, self.selected_position(), i)
                        && ordinary == member_value(children[i]),
            },
        ensures
            ordinary == selected.as_member(),
    {
        let index = self.lemma_last_in_scope(children, span, first_index, selected);
        let position = self.selected_position();
        match ordinary {
            Member::Absent => {
                assert(fills(children[index].1, position));
                assert(false);
            },
            Member::Present(_) | Member::Missing(_) => {
                let other = choose|i: int| #[trigger] last_at(children, position, i)
                    && ordinary == member_value(children[i]);
                assert(index == other);
            },
        }
    }

    /// The first placed position in the chosen span.
    #[must_use]
    pub const fn position(&self) -> (position: Pos)
        ensures position == self.selected_position(),
    {
        self.position
    }
}

impl<T: Copy> Selection<'_, T> {
    /// The last member at the selected position in the original scope.
    #[must_use]
    pub const fn last(self) -> (result: SelectedMember<T>)
        ensures self.ends_with(result),
    {
        match last_placement(self.tail, self.position) {
            Some(last) => last,
            None => self.first,
        }
    }
}

/// Select the first placed position and carry the evidence needed to read
/// its last member. A placement outside the span cannot select a position.
#[must_use]
pub fn select<'c, T: Copy>(scope: &Scope<'c, T>, span: Span) -> (out: Option<Selection<'c, T>>)
    ensures
        match out {
            Some(selection) => exists|i: int| #[trigger] selection.begins_at(scope.view(), span, i),
            None => forall|j: int| 0 <= j < scope.view().len()
                ==> !in_span(span, #[trigger] scope.view()[j].1),
        },
{
    let children = scope.children;
    let (index, position, lexical) = first_placement(children, span)?;
    let selection = Selection {
        position,
        first: SelectedMember::classify(children[index].0, lexical),
        tail: slice_subrange(children, index + 1, children.len()),
    };
    assert(selection.begins_at(scope.view(), span, index as int));
    Some(selection)
}

} // verus!

impl<T> Copy for Scope<'_, T> {}

impl<T> Clone for Scope<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}
