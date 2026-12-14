//! Admit a catalogue once and resolve its exact kind identity by index.

use std::cmp::Ordering;
use vstd::prelude::*;
use vstd::slice::slice_index_get;

mod coverage;
mod order;
pub use coverage::CatalogueCoverage;
use order::compare_bytes;

use crate::KindId;

verus! {

/// A complete Tree-sitter kind key borrowed from a catalogue or language.
#[derive(Clone, Copy, Debug)]
pub struct KindKey<'name> {
    /// The UTF-8 spelling Tree-sitter reports.
    pub name: &'name str,
    /// Tree-sitter's namedness flag. Anonymous and named kinds can share a spelling.
    pub named: bool,
}

pub open spec fn before(left: KindKey<'_>, right: KindKey<'_>) -> bool {
    let a = vstd::utf8::encode_utf8(left.name@);
    let b = vstd::utf8::encode_utf8(right.name@);
    ||| order::lex_before(a, b)
    ||| a == b && !left.named && right.named
}

pub open spec fn same_kind(left: KindKey<'_>, right: KindKey<'_>) -> bool {
    left.name@ == right.name@ && left.named == right.named
}

impl KindKey<'_> {
    /// Compare the name bytes, considering anonymous kinds first on a name tie.
    #[must_use]
    pub const fn compare(self, other: Self) -> (result: Ordering)
        ensures
            result == Ordering::Equal ==> same_kind(self, other),
            result == Ordering::Less ==> before(self, other),
            result == Ordering::Greater ==> before(other, self),
    {
        match compare_bytes(self.name.as_bytes(), other.name.as_bytes()) {
            Ordering::Equal => {
                proof {
                    vstd::utf8::encode_utf8_decode_utf8(self.name@);
                    vstd::utf8::encode_utf8_decode_utf8(other.name@);
                    assert(self.name@ == other.name@);
                }
                if self.named == other.named {
                    Ordering::Equal
                } else if self.named {
                    Ordering::Greater
                } else {
                    Ordering::Less
                }
            },
            unequal @ (Ordering::Less | Ordering::Greater) => unequal,
        }
    }
}

proof fn lemma_before_transitive(a: KindKey<'_>, b: KindKey<'_>, c: KindKey<'_>)
    requires before(a, b), before(b, c),
    ensures before(a, c),
{
    use order::{lex_before, lex_transitive};
    use vstd::string::StringSliceAdditionalSpecFns;
    if lex_before(a.name.spec_bytes(), b.name.spec_bytes())
        && lex_before(b.name.spec_bytes(), c.name.spec_bytes()) {
        lex_transitive(a.name.spec_bytes(), b.name.spec_bytes(), c.name.spec_bytes());
    }
}

proof fn lemma_before_excludes_equality(a: KindKey<'_>, b: KindKey<'_>)
    requires before(a, b),
    ensures !same_kind(a, b), !before(b, a),
{
    use order::{lex_asymmetric, lex_before};
    use vstd::string::StringSliceAdditionalSpecFns;
    if lex_before(a.name.spec_bytes(), b.name.spec_bytes()) {
        lex_asymmetric(a.name.spec_bytes(), b.name.spec_bytes());
    } else if lex_before(b.name.spec_bytes(), a.name.spec_bytes()) {
        lex_asymmetric(b.name.spec_bytes(), a.name.spec_bytes());
    }
}

pub open spec fn prefix_ordered(keys: Seq<KindKey<'_>>, length: int) -> bool {
    forall|i: int, j: int| 0 <= i < j < length
        ==> before(#[trigger] keys[i], #[trigger] keys[j])
}

/// A strictly ordered catalogue whose indices are the unique kind numbers.
pub struct OrderedCatalogue<'keys, 'name> {
    keys: &'keys [KindKey<'name>],
}

impl<'keys, 'name> OrderedCatalogue<'keys, 'name> {
    pub closed spec fn key_view(&self) -> Seq<KindKey<'name>> {
        self.keys@
    }

    #[verifier::type_invariant]
    pub closed spec fn ordered(&self) -> bool {
        prefix_ordered(self.key_view(), self.key_view().len() as int)
    }

    /// Admit the list in its existing order, or identify the first key
    /// that is equal to or precedes its predecessor.
    ///
    /// # Errors
    /// Return the first key that violates the strict order.
    pub const fn try_from_keys(keys: &'keys [KindKey<'name>]) -> (result: Result<Self, KindKey<'name>>)
        ensures
            match result {
                Ok(catalogue) => catalogue.key_view() == keys@ && catalogue.ordered(),
                Err(key) => exists|i: int|
                    0 < i < keys@.len() && #[trigger] keys@[i] == key
                    && !before(keys@[i - 1], key)
                    && prefix_ordered(keys@, i),
            },
    {
        let mut rest = keys;
        let mut previous: Option<KindKey<'name>> = None;
        let ghost mut index = 0int;
        loop
            invariant
                0 <= index <= keys@.len(),
                index + rest@.len() == keys@.len(),
                rest@ == keys@.skip(index),
                prefix_ordered(keys@, index),
                previous == if index == 0 { None } else { Some(keys@[index - 1]) },
            decreases rest@.len(),
        {
            let Some((&key, tail)) = rest.split_first() else { return Ok(Self { keys }); };
            proof {
                assert(key == keys@[index]);
                assert(tail@ =~= keys@.skip(index + 1));
            }
            if let Some(last) = previous {
                match last.compare(key) {
                    Ordering::Less => {},
                    Ordering::Equal | Ordering::Greater => {
                        proof {
                            if before(last, key) {
                                lemma_before_excludes_equality(last, key);
                            }
                            assert(!before(last, key));
                        }
                        return Err(key);
                    },
                }
                assert forall|i: int| 0 <= i < index implies before(#[trigger] keys@[i], key) by {
                    if i < index - 1 {
                        lemma_before_transitive(keys@[i], last, key);
                    }
                };
            }
            assert(prefix_ordered(keys@, index + 1));
            proof { index = index + 1; }
            previous = Some(key);
            rest = tail;
        }
    }

    /// Resolve a complete kind key to its unique index in the admitted catalogue.
    #[must_use]
    pub fn lookup(&self, query: KindKey<'_>) -> (found: Option<KindId>)
        ensures
            match found {
                Some(id) => id.0 < self.key_view().len()
                    && same_kind(self.key_view()[id.0 as int], query)
                    && forall|i: int| 0 <= i < self.key_view().len()
                        && same_kind(#[trigger] self.key_view()[i], query) ==> i == id.0,
                None => forall|i: int| 0 <= i < self.key_view().len()
                    ==> !same_kind(#[trigger] self.key_view()[i], query),
            },
    {
        proof { use_type_invariant(self); }
        let mut lo = 0usize;
        let mut hi = self.keys.len();
        while lo < hi
            invariant
                lo <= hi <= self.key_view().len(),
                self.ordered(),
                forall|i: int| 0 <= i < lo ==> !same_kind(#[trigger] self.key_view()[i], query),
                forall|i: int| hi <= i < self.key_view().len()
                    ==> !same_kind(#[trigger] self.key_view()[i], query),
            decreases hi - lo,
        {
            let mid = lo + (hi - lo) / 2;
            let key = *slice_index_get(self.keys, mid);
            match key.compare(query) {
                Ordering::Equal => {
                    assert forall|i: int| 0 <= i < self.key_view().len()
                        && same_kind(#[trigger] self.key_view()[i], query) implies i == mid by {
                        if i < mid {
                            lemma_before_excludes_equality(self.key_view()[i], key);
                        } else if i > mid {
                            lemma_before_excludes_equality(key, self.key_view()[i]);
                        }
                    }
                    return Some(KindId(mid));
                },
                Ordering::Less => {
                    assert forall|i: int| lo <= i <= mid implies !same_kind(#[trigger] self.key_view()[i], query) by {
                        if i < mid {
                            lemma_before_transitive(self.key_view()[i], key, query);
                        }
                        lemma_before_excludes_equality(self.key_view()[i], query);
                    }
                    lo = mid + 1;
                },
                Ordering::Greater => {
                    assert forall|i: int| mid <= i < hi implies !same_kind(#[trigger] self.key_view()[i], query) by {
                        if mid < i {
                            lemma_before_transitive(query, key, self.key_view()[i]);
                        }
                        lemma_before_excludes_equality(query, self.key_view()[i]);
                    }
                    hi = mid;
                },
            }
        }
        None
    }
}

} // verus!
