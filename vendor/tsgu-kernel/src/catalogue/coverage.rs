//! Carry the results of successful lookups into the coverage check.

use vstd::pervasive::VecAdditionalExecFns;
use vstd::prelude::*;
use vstd::slice::slice_index_get;

use super::{KindKey, OrderedCatalogue};
use crate::KindId;

verus! {

/// The native kinds seen so far, marked by their admitted catalogue indices.
pub struct CatalogueCoverage<'keys, 'name> {
    catalogue: OrderedCatalogue<'keys, 'name>,
    seen: Vec<bool>,
}

impl<'keys, 'name> CatalogueCoverage<'keys, 'name> {
    pub closed spec fn keys(&self) -> Seq<KindKey<'name>> {
        self.catalogue.key_view()
    }

    pub closed spec fn marks(&self) -> Seq<bool> {
        self.seen@
    }

    #[verifier::type_invariant]
    spec fn indexed(&self) -> bool {
        self.marks().len() == self.keys().len()
    }

    /// Start tracking coverage of one admitted catalogue.
    #[must_use]
    pub fn new(catalogue: OrderedCatalogue<'keys, 'name>) -> (coverage: Self)
        ensures
            coverage.keys() == catalogue.key_view(),
            coverage.marks() == Seq::new(catalogue.key_view().len(), |_: int| false),
    {
        let seen = vec![false; catalogue.keys.len()];
        Self { catalogue, seen }
    }

    /// Resolve an observed visible kind, retaining the result in the coverage
    /// of the very same catalogue. An extra kind leaves all marks unchanged.
    #[must_use]
    pub fn observe(self, key: KindKey<'_>) -> (result: (Self, Option<KindId>))
        ensures
            result.0.keys() == self.keys(),
            match result.1 {
                Some(id) => {
                    &&& id.0 < self.keys().len()
                    &&& super::same_kind(self.keys()[id.0 as int], key)
                    &&& forall|i: int| 0 <= i < self.keys().len()
                        && super::same_kind(#[trigger] self.keys()[i], key) ==> i == id.0
                    &&& result.0.marks() == self.marks().update(id.0 as int, true)
                },
                None => {
                    &&& forall|i: int| 0 <= i < self.keys().len()
                        ==> !super::same_kind(#[trigger] self.keys()[i], key)
                    &&& result.0.marks() == self.marks()
                },
            },
    {
        proof { use_type_invariant(&self); }
        let Self { catalogue: admitted, seen: mut marks } = self;
        let found = admitted.lookup(key);
        if let Some(id) = found {
            marks.set(id.0, true);
        }
        (Self { catalogue: admitted, seen: marks }, found)
    }

    /// The first kind in catalogue order that has no observed symbol.
    #[must_use]
    pub fn first_missing(&self) -> (missing: Option<KindKey<'name>>)
        ensures
            match missing {
                None => forall|i: int| 0 <= i < self.keys().len() ==> #[trigger] self.marks()[i],
                Some(key) => exists|i: int| 0 <= i < self.keys().len()
                    && #[trigger] self.keys()[i] == key && !self.marks()[i]
                    && (forall|j: int| 0 <= j < i ==> #[trigger] self.marks()[j]),
            },
    {
        proof { use_type_invariant(self); }
        let count = self.seen.len();
        let mut index = 0usize;
        while index < count
            invariant
                index <= count,
                count == self.marks().len() == self.keys().len(),
                forall|i: int| 0 <= i < index ==> #[trigger] self.marks()[i],
            decreases count - index,
        {
            if !*slice_index_get(self.seen.as_slice(), index) {
                return Some(*slice_index_get(self.catalogue.keys, index));
            }
            index += 1;
        }
        None
    }
}

} // verus!
