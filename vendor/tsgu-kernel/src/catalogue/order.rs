//! Compare borrowed UTF-8 name bytes and prove the strict order laws.

use std::cmp::Ordering;
use vstd::prelude::*;

verus! {
pub open spec fn lex_before(a: Seq<u8>, b: Seq<u8>) -> bool {
    ||| a.len() < b.len() && a == b.take(a.len() as int)
    ||| exists|i: int| 0 <= i < a.len() && i < b.len()
        && #[trigger] a[i] < #[trigger] b[i]
        && a.take(i) == b.take(i)
}

pub const fn compare_bytes(a: &[u8], b: &[u8]) -> (result: Ordering)
    ensures
        result == Ordering::Equal ==> a@ == b@,
        result == Ordering::Less ==> lex_before(a@, b@),
        result == Ordering::Greater ==> lex_before(b@, a@),
{
    let mut left = a;
    let mut right = b;
    let ghost mut prefix = 0int;
    loop
        invariant
            0 <= prefix <= a@.len(),
            prefix <= b@.len(),
            left@ == a@.skip(prefix),
            right@ == b@.skip(prefix),
            a@.take(prefix) == b@.take(prefix),
        decreases left@.len(),
    {
        match (left.split_first(), right.split_first()) {
            (None, None) => {
                assert(prefix == a@.len() && prefix == b@.len());
                assert(a@.take(prefix) =~= a@);
                assert(b@.take(prefix) =~= b@);
                return Ordering::Equal;
            },
            (None, Some(_)) => {
                assert(prefix == a@.len() && a@.take(prefix) =~= a@);
                return Ordering::Less;
            },
            (Some(_), None) => {
                assert(prefix == b@.len() && b@.take(prefix) =~= b@);
                return Ordering::Greater;
            },
            (Some((byte, rest_a)), Some((other, rest_b))) => {
                assert(a@[prefix] == *byte && b@[prefix] == *other);
                if *byte < *other {
                    return Ordering::Less;
                }
                if *other < *byte {
                    return Ordering::Greater;
                }
                proof {
                    assert(a@.take(prefix + 1) =~= b@.take(prefix + 1));
                    assert(rest_a@ =~= a@.skip(prefix + 1));
                    assert(rest_b@ =~= b@.skip(prefix + 1));
                    prefix = prefix + 1;
                }
                left = rest_a;
                right = rest_b;
            },
        }
    }
}

spec fn ordered_at(a: Seq<u8>, b: Seq<u8>, i: int) -> bool {
    &&& 0 <= i <= a.len()
    &&& i < b.len()
    &&& a.take(i) == b.take(i)
    &&& (i == a.len() || a[i] < b[i])
}

proof fn witness(a: Seq<u8>, b: Seq<u8>) -> (i: int)
    requires lex_before(a, b),
    ensures ordered_at(a, b, i),
{
    if a.len() < b.len() && a == b.take(a.len() as int) {
        assert(a.take(a.len() as int) =~= a);
        a.len() as int
    } else {
        let i = choose|i: int| 0 <= i < a.len() && i < b.len()
            && #[trigger] a[i] < #[trigger] b[i] && a.take(i) == b.take(i);
        i
    }
}

proof fn before_witness(a: Seq<u8>, b: Seq<u8>, i: int)
    requires ordered_at(a, b, i),
    ensures lex_before(a, b),
{
    if i == a.len() {
        assert(a.take(i) =~= a);
    } else {
        assert(exists|j: int| 0 <= j < a.len() && j < b.len()
            && #[trigger] a[j] < #[trigger] b[j] && a.take(j) == b.take(j));
    }
}

pub proof fn lex_transitive(a: Seq<u8>, b: Seq<u8>, c: Seq<u8>)
    requires lex_before(a, b), lex_before(b, c),
    ensures lex_before(a, c),
{
    let i = witness(a, b);
    let j = witness(b, c);
    let k = if i < j { i } else { j };
    assert(a.take(k) =~= b.take(k));
    assert(b.take(k) =~= c.take(k));
    if i < j {
        assert(b.take(j)[i] == b[i]);
        assert(c.take(j)[i] == c[i]);
    } else if j < i {
        assert(a.take(i)[j] == a[j]);
        assert(b.take(i)[j] == b[j]);
    }
    before_witness(a, c, k);
}

pub proof fn lex_asymmetric(a: Seq<u8>, b: Seq<u8>)
    requires lex_before(a, b),
    ensures a != b, !lex_before(b, a),
{
    if lex_before(b, a) {
        lex_transitive(a, b, a);
    }
    assert(!lex_before(a, a));
}
}
