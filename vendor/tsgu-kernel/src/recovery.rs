//! The one-position recovery scan, characterized by its distinct offers.
//! References to proof helpers live inside proof items so the ordinary
//! Cargo build erases them along with the proof.
use vstd::prelude::*;

verus! {

use super::Table;

/// The scan summarizes the set of offers in its prefix. Different
/// outgoing arcs may lead to the same offer, which the set counts once.
proof fn lemma_scan_offers(
    table: Table<'_>,
    state: super::State,
    kind: super::KindId,
    count: int,
) -> (offers: Set<(super::Pos, super::Arc)>)
    requires
        0 <= count <= table.arcs(state).len(),
    ensures
        forall|pair: (super::Pos, super::Arc)| #[trigger] offers.contains(pair) <==>
            (exists|i: int| 0 <= i < count && #[trigger] table.via(state, kind, i) == Some(pair)),
        match table.scan(state, kind, count) {
            super::Scan::Nothing => offers =~= Set::<(super::Pos, super::Arc)>::empty(),
            super::Scan::One(q, a) => offers =~= Set::empty().insert((q, a)),
            super::Scan::Tie => exists|one: (super::Pos, super::Arc), two: (super::Pos, super::Arc)|
                #[trigger] offers.contains(one) && #[trigger] offers.contains(two) && one != two,
        },
    decreases count,
{
    if count == 0 {
        return Set::empty();
    }

    let earlier = lemma_scan_offers(table, state, kind, count - 1);
    let next = table.via(state, kind, count - 1);
    let offers = match next {
        Some(pair) => earlier.insert(pair),
        None => earlier,
    };
    assert forall|pair: (super::Pos, super::Arc)| #[trigger] offers.contains(pair) <==>
        (exists|i: int| 0 <= i < count && #[trigger] table.via(state, kind, i) == Some(pair))
    by {
        if offers.contains(pair) && next != Some(pair) {
            assert(earlier.contains(pair));
            let i = choose|i: int| 0 <= i < count - 1 && #[trigger] table.via(state, kind, i) == Some(pair);
            assert(0 <= i < count && table.via(state, kind, i) == Some(pair));
        } else if !offers.contains(pair) && (exists|i: int| 0 <= i < count
            && #[trigger] table.via(state, kind, i) == Some(pair))
        {
            let i = choose|i: int| 0 <= i < count && #[trigger] table.via(state, kind, i) == Some(pair);
            if i < count - 1 {
                assert(earlier.contains(pair));
            }
        }
    }

    match table.scan(state, kind, count - 1) {
        super::Scan::Nothing => {
            if let Some(pair) = next {
                assert(offers =~= Set::empty().insert(pair));
            }
        },
        super::Scan::One(q, a) => {
            if let Some(pair) = next {
                if pair == (q, a) {
                    assert(offers =~= earlier);
                } else {
                    assert(offers.contains((q, a)) && offers.contains(pair));
                }
            }
        },
        super::Scan::Tie => {
            let (one, two) = choose|one: (super::Pos, super::Arc), two: (super::Pos, super::Arc)|
                #[trigger] earlier.contains(one) && #[trigger] earlier.contains(two) && one != two;
            assert(offers.contains(one) && offers.contains(two));
        },
    }
    offers
}

impl Table<'_> {
    /// Exactly the legal one-position recovery choices. An offer identifies
    /// a required position reachable in one step and the outgoing arc
    /// from that position on the observed kind. Recovery can take a skip
    /// only when the offer is unique. A direct match still takes priority.
    pub proof fn lemma_skip_offers(self, state: super::State, kind: super::KindId) -> (offers: Set<(super::Pos, super::Arc)>)
        requires
            self.wf(),
        ensures
            forall|pair: (super::Pos, super::Arc)| #[trigger] offers.contains(pair) <==> {
                &&& exists|i: int| 0 <= i < self.arcs(state).len()
                    && (#[trigger] self.arcs(state)[i]).target == pair.0
                &&& self.is_required(pair.0)
                &&& pair.1.kind == kind
                &&& super::has_arc(self.arcs(super::State::At(pair.0)), pair.1)
            },
            match self.skip_spec(state, kind) {
                super::Scan::Nothing => offers =~= Set::<(super::Pos, super::Arc)>::empty(),
                super::Scan::One(q, a) => offers =~= Set::empty().insert((q, a)),
                super::Scan::Tie => exists|one: (super::Pos, super::Arc), two: (super::Pos, super::Arc)|
                    #[trigger] offers.contains(one) && #[trigger] offers.contains(two) && one != two,
            },
    {
        let successors = self.arcs(state);
        let offers = lemma_scan_offers(self, state, kind, successors.len() as int);
        assert forall|pair: (super::Pos, super::Arc)| #[trigger] offers.contains(pair) <==> {
            &&& exists|i: int| 0 <= i < successors.len() && (#[trigger] successors[i]).target == pair.0
            &&& self.is_required(pair.0)
            &&& pair.1.kind == kind
            &&& super::has_arc(self.arcs(super::State::At(pair.0)), pair.1)
        } by {
            let arcs = self.arcs(super::State::At(pair.0));
            if offers.contains(pair) {
                let i = choose|i: int| 0 <= i < successors.len()
                    && #[trigger] self.via(state, kind, i) == Some(pair);
                assert(successors[i].target == pair.0);
                super::lemma_lookup_finds_arc(arcs, kind, 0, pair.1);
            } else if self.is_required(pair.0) && pair.1.kind == kind && super::has_arc(arcs, pair.1)
                && (exists|i: int| 0 <= i < successors.len() && (#[trigger] successors[i]).target == pair.0)
            {
                let i = choose|i: int| 0 <= i < successors.len() && (#[trigger] successors[i]).target == pair.0;
                let j = choose|j: int| 0 <= j < arcs.len() && #[trigger] arcs[j] == pair.1;
                self.lemma_arcs(super::State::At(pair.0));
                super::lemma_member(arcs, kind, j, 0);
                assert(self.via(state, kind, i) == Some(pair));
            }
        }
        offers
    }
}

} // verus!
