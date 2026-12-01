//! Two decisions of grammar preparation, verified with Verus.
//!
//! The generator's stock normalizer ports Tree-sitter's grammar preparation
//! (see `tree-sitter-node-types`, `contract/stock`). Two of its decisions
//! are small enough to state exactly, and each is one a careless port gets
//! subtly wrong, so they are specified and proved here. The normalizer
//! cannot call them yet (it is packaged for publication and this crate is
//! not published), so its own two functions are held to these by test:
//!
//! - [`most_frequent`]: which of a symbol's aliases becomes its default
//!   alias, given how many steps each is on, in first-seen order. Proved to
//!   pick a greatest count and, among equals, the earliest
//!   ([`is_pick`]), which is what Tree-sitter's
//!   `max_by_key(|(i, (_, count))| (count, -i))` picks.
//! - [`matches_empty`]: whether a rule body can match the empty step
//!   sequence. Proved equal to "some path through the body has no step"
//!   ([`has_path`] at zero), with the paths defined as a grammar author
//!   reads a body: a sequence takes one path of each member in order (their
//!   step counts add), and a choice takes a path of one member.
//!
//! Like the rest of the kernel, everything inside `verus!` is ordinary Rust
//! once the specifications are erased.
use vstd::prelude::*;

verus! {

/// `at` is the default alias among `counts`: no count is greater, and no
/// earlier one is as great.
pub open spec fn is_pick(counts: Seq<usize>, at: int) -> bool {
    &&& 0 <= at < counts.len()
    &&& forall|j: int| 0 <= j < counts.len() ==> counts[j] <= counts[at]
    &&& forall|j: int| 0 <= j < at ==> counts[j] < counts[at]
}

/// The position of the greatest count, the earliest among equals; `None`
/// exactly when there is no count.
#[must_use]
pub const fn most_frequent(counts: &[usize]) -> (picked: Option<usize>)
    ensures
        (picked is None) == (counts.len() == 0),
        picked matches Some(at) ==> is_pick(counts@, at as int),
{
    if counts.is_empty() {
        return None;
    }
    let mut best: usize = 0;
    let mut i: usize = 1;
    while i < counts.len()
        invariant
            1 <= i <= counts.len(),
            best < i,
            forall|j: int| 0 <= j < i ==> counts[j] <= counts[best as int],
            forall|j: int| 0 <= j < best ==> counts[j] < counts[best as int],
        decreases counts.len() - i,
    {
        if counts[i] > counts[best] {
            best = i;
        }
        i += 1;
    }
    Some(best)
}

/// A rule body, as far as matching the empty step sequence goes: what a
/// syntax tree is once every alias, field and symbol name is forgotten.
pub enum Body {
    /// Matches without a step.
    Blank,
    /// One step on some symbol.
    Step,
    /// The members in order.
    Seq(Vec<Self>),
    /// One of the members.
    Choice(Vec<Self>),
}

/// `n` steps are `a` steps followed by `b` steps.
pub open spec fn splits(n: nat, a: nat, b: nat) -> bool {
    n == a + b
}

/// Whether a path of `n` steps runs through the first `upto` members of a
/// sequence, given which step counts each member's own paths have: one
/// path of each member, in order, so the counts add ([`splits`]).
pub open spec fn product(members: Seq<spec_fn(nat) -> bool>, upto: nat, n: nat) -> bool
    decreases upto,
{
    if upto == 0 || upto > members.len() {
        n == 0
    } else {
        exists|a: nat, b: nat|
            #[trigger] splits(n, a, b) && product(members, (upto - 1) as nat, a) && (members[upto - 1])(b)
    }
}

/// Whether a path of `n` steps runs through a choice, given which step
/// counts each member's own paths have: a path of any one member.
pub open spec fn union(members: Seq<spec_fn(nat) -> bool>, n: nat) -> bool {
    exists|i: int| 0 <= i < members.len() && #[trigger] (members[i])(n)
}

/// **The specification of a body's paths**: whether some path through it
/// has exactly `n` steps.
pub open spec fn has_path(body: Body, n: nat) -> bool
    decreases body,
{
    match body {
        Body::Blank => n == 0,
        Body::Step => n == 1,
        Body::Seq(members) => product(member_paths(members), members.len() as nat, n),
        Body::Choice(members) => union(member_paths(members), n),
    }
}

/// Each member's own paths, as [`has_path`] of it.
pub open spec fn member_paths(members: Vec<Body>) -> Seq<spec_fn(nat) -> bool>
    decreases members,
{
    Seq::new(
        members.len() as nat,
        |i: int| |m: nat| if 0 <= i < members.len() { has_path(members[i], m) } else { false },
    )
}

/// A sequence has a path with no step exactly when every member has one.
pub proof fn lemma_product_zero(members: Seq<spec_fn(nat) -> bool>, upto: nat)
    requires
        upto <= members.len(),
    ensures
        product(members, upto, 0) == (forall|i: int| 0 <= i < upto ==> (#[trigger] members[i])(0)),
    decreases upto,
{
    if upto > 0 {
        let earlier = (upto - 1) as nat;
        let last = members[upto - 1];
        lemma_product_zero(members, earlier);
        if product(members, upto, 0) {
            // Zero steps split only into zero and zero.
            let (a, b) = choose|a: nat, b: nat|
                #[trigger] splits(0, a, b) && product(members, earlier, a) && last(b);
            assert(a == 0 && b == 0);
            assert forall|i: int| 0 <= i < upto implies (#[trigger] members[i])(0) by {
                if i >= earlier {
                    assert(members[i] == last);
                }
            }
        }
        if forall|i: int| 0 <= i < upto ==> (#[trigger] members[i])(0) {
            assert(members[upto - 1] == last);
            assert(splits(0, 0, 0) && product(members, earlier, 0) && last(0));
        }
    }
}

/// Whether `body` can match the empty step sequence: whether some path
/// through it has no step.
#[must_use]
#[verifier::loop_isolation(false)]
pub fn matches_empty(body: &Body) -> (empty: bool)
    ensures
        empty == has_path(*body, 0),
    decreases body,
{
    match body {
        Body::Blank => true,
        Body::Step => false,
        Body::Seq(members) => {
            let ghost paths = member_paths(*members);
            let mut i: usize = 0;
            while i < members.len()
                invariant
                    i <= members.len(),
                    paths == member_paths(*members),
                    forall|j: int| 0 <= j < i ==> (#[trigger] paths[j])(0),
                decreases members.len() - i,
            {
                proof {
                    vstd::std_specs::vec::axiom_vec_index_decreases(*members, i as int);
                }
                if !matches_empty(&members[i]) {
                    proof {
                        lemma_product_zero(paths, members.len() as nat);
                        assert(!(paths[i as int])(0));
                    }
                    return false;
                }
                i += 1;
            }
            proof {
                lemma_product_zero(paths, members.len() as nat);
            }
            true
        }
        Body::Choice(members) => {
            let ghost paths = member_paths(*members);
            let mut i: usize = 0;
            while i < members.len()
                invariant
                    i <= members.len(),
                    paths == member_paths(*members),
                    forall|j: int| 0 <= j < i ==> !(#[trigger] paths[j])(0),
                decreases members.len() - i,
            {
                proof {
                    vstd::std_specs::vec::axiom_vec_index_decreases(*members, i as int);
                }
                if matches_empty(&members[i]) {
                    proof {
                        assert((paths[i as int])(0));
                    }
                    return true;
                }
                i += 1;
            }
            false
        }
    }
}

} // verus!
