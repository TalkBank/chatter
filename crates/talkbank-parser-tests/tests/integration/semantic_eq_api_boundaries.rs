//! Exact scalar equality is a downstream API contract, not a CHAT specimen.
//! Keep these controls in the separate public-boundary measurement family.

use std::fmt::Debug;
use talkbank_model::SemanticEq;

/// Every position names a distinct scalar. Checking the entire relation also
/// exercises reflexivity and both directions without deriving the oracle from
/// the implementation's own equality operation.
fn assert_distinct_scalar_relation<T: SemanticEq + Debug>(values: &[T]) {
    for (left_index, left) in values.iter().enumerate() {
        for (right_index, right) in values.iter().enumerate() {
            assert_eq!(
                left.semantic_eq(right),
                left_index == right_index,
                "{left:?} versus {right:?}",
            );
        }
    }
}

/// Guards: case and distinct Unicode scalar values remain semantically distinct
/// Kind: contract
/// Not a type: Rust char already guarantees a Unicode scalar; SemanticEq derives the comparison
///   contract across model fields. The semantic equality implementation must match scalar identity
///   rather than folding case or width.
/// State: none
/// Concurrency: none
#[test]
fn char_equality_preserves_case_and_unicode_scalar_identity() {
    // NUL and noncharacters are legal Rust scalars, not claims of valid CHAT.
    // Case folding, accent removal or truncated code points would lose identity.
    assert_distinct_scalar_relation(&[
        '\0',
        'A',
        'a',
        'e',
        'é',
        '\u{100}',
        '\u{10000}',
        '\u{10FFFE}',
        '\u{10FFFF}',
    ]);
}

/// Guards: Signed scalar equality preserves sign and full-width extrema.
/// Kind: contract
/// Not a type: Rust supplies the widths and one implementation generates all
///   four SemanticEq instances. The remaining independent API check is that
///   the shared operation preserves identity at MIN, MAX and across zero.
/// State: none
/// Concurrency: none
#[test]
fn signed_equality_preserves_sign_and_extrema() {
    assert_distinct_scalar_relation(&[i64::MIN, -1, 0, 1, i64::MAX]);
}
