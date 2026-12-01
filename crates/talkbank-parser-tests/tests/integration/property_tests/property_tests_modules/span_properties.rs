//! Property-based tests for `Span` type invariants.
//!
//! These tests verify that `Span` methods maintain their documented contracts
//! over their generated domains. Properties cover
//! construction, containment, merge, and conversion.

use proptest::prelude::*;
use talkbank_model::Span;

/// Strategy for generating a `Span` with a bounded start and length.
///
/// Both components are bounded below eleven thousand total bytes.
fn arb_span() -> impl Strategy<Value = Span> {
    (0usize..10_000, 0usize..1_000).prop_map(|(start, len)| Span::new(start, start + len))
}

/// Strategy for generating a non-empty `Span` (start < end).
fn arb_nonempty_span() -> impl Strategy<Value = Span> {
    (0usize..10_000, 1usize..1_000).prop_map(|(start, len)| Span::new(start, start + len))
}

/// Nested geometry carries its contained point from one bounded construction.
/// No independently chosen spans or offsets can enter this fixture.
#[derive(Debug)]
struct NestedSpans {
    outer: Span,
    inner: Span,
    point: usize,
}

fn nested_spans() -> impl Strategy<Value = NestedSpans> {
    (
        0usize..10_000,
        0usize..1_000,
        0usize..1_000,
        0usize..1_000,
        0usize..1_000,
    )
        .prop_map(|(start, leading, before_point, after_point, trailing)| {
            let inner_start = start + leading;
            let point = inner_start + before_point;
            let inner_end = point + 1 + after_point;
            NestedSpans {
                outer: Span::new(start, inner_end + trailing),
                inner: Span::new(inner_start, inner_end),
                point,
            }
        })
}

proptest! {
    // Test concurrency property-owns-values-runner-isolation: each property owns its values and runner. Proptest
    // manages any source-file failure persistence.

    // Test state proptest-owns-generated-numeric-state: proptest owns generated numeric geometry and local random draws.
    // Its default runner may retain minimized failures through its regression-file policy. The
    // geometry operations are pure.

    /// Checked admission refuses exactly the inverted ranges, and every
    /// admitted span measures `end - start`.
    ///
    /// An inverted span cannot be constructed through the checked path, so
    /// `len()` never meets one.
    /// Guards: Raw endpoint admission rejects exactly inverted ranges and retains width.
    /// Kind: boundary
    /// Not a type: Span admits ordered endpoints. NestedSpans constructs one enclosing range with
    ///   an inner range and contained point, while TranslatableSpan carries bounded shiftable
    ///   geometry before the operation. Generated independent endpoints up to unsigned
    ///   thirty-two-bit maximum must produce either their exact inversion error or the exact
    ///   admitted length.
    /// State: [proptest-owns-generated-numeric-state]
    /// Concurrency: [property-owns-values-runner-isolation]
    #[test]
    fn span_admission_refuses_inversion_and_measures_length(
        start in 0usize..=u32::MAX as usize,
        end in 0usize..=u32::MAX as usize,
    ) {
        match Span::try_new(start, end) {
            Ok(span) => {
                prop_assert!(start <= end);
                prop_assert_eq!(span.len(), end - start);
            }
            Err(refused) => {
                prop_assert!(start > end);
                prop_assert_eq!(refused, talkbank_model::InvertedSpan { start, end });
            }
        }
    }

    /// A non-empty span contains its own start offset.
    ///
    /// `contains_offset` uses half-open `[start, end)` semantics, so the
    /// start byte is always included when the span is non-empty.
    /// Guards: Nonempty range containment includes its starting byte.
    /// Kind: policy
    /// Not a type: Span admits ordered endpoints. NestedSpans constructs one enclosing range with
    ///   an inner range and contained point, while TranslatableSpan carries bounded shiftable
    ///   geometry before the operation. Generated bounded positive-width spans must report their
    ///   exact start offset as contained.
    /// State: [proptest-owns-generated-numeric-state]
    /// Concurrency: [property-owns-values-runner-isolation]
    #[test]
    fn span_contains_offset_boundary(span in arb_nonempty_span()) {
        prop_assert!(
            span.contains_offset(span.start()),
            "Span({}, {}) should contain its start offset {}",
            span.start(), span.end(), span.start()
        );
    }

    /// A span never contains its own end offset (exclusive upper bound).
    ///
    /// This is the half-open interval invariant: `end` is the first byte
    /// that is NOT part of the span.
    /// Guards: Half-open range containment excludes its ending byte.
    /// Kind: policy
    /// Not a type: Span admits ordered endpoints. NestedSpans constructs one enclosing range with
    ///   an inner range and contained point, while TranslatableSpan carries bounded shiftable
    ///   geometry before the operation. Generated bounded spans including empty ranges must exclude
    ///   their exact end offset.
    /// State: [proptest-owns-generated-numeric-state]
    /// Concurrency: [property-owns-values-runner-isolation]
    #[test]
    fn span_contains_offset_exclusive_end(span in arb_span()) {
        prop_assert!(
            !span.contains_offset(span.end()),
            "Span({}, {}) should NOT contain its end offset {}",
            span.start(), span.end(), span.end()
        );
    }

    /// `merge` is commutative: `a.merge(b) == b.merge(a)`.
    ///
    /// The merge operation computes `min(start)..max(end)`, which is
    /// symmetric by definition.
    /// Guards: Merging admitted ranges preserves operand-order independence.
    /// Kind: contract
    /// Not a type: Span admits ordered endpoints. NestedSpans constructs one enclosing range with
    ///   an inner range and contained point, while TranslatableSpan carries bounded shiftable
    ///   geometry before the operation. Two generated bounded ranges must yield equal merged
    ///   extents under both argument orders.
    /// State: [proptest-owns-generated-numeric-state]
    /// Concurrency: [property-owns-values-runner-isolation]
    #[test]
    fn span_merge_commutative(a in arb_span(), b in arb_span()) {
        let ab = a.merge(b);
        let ba = b.merge(a);
        prop_assert_eq!(ab, ba, "merge must be commutative");
    }

    /// The merged span contains both input spans.
    ///
    /// Since `merge` computes the smallest enclosing span, both originals
    /// must be fully contained within the result.
    /// Guards: Merged ranges contain both admitted original ranges.
    /// Kind: contract
    /// Not a type: Span admits ordered endpoints. NestedSpans constructs one enclosing range with
    ///   an inner range and contained point, while TranslatableSpan carries bounded shiftable
    ///   geometry before the operation. Two generated bounded ranges must each be contained by the
    ///   actual merged interval.
    /// State: [proptest-owns-generated-numeric-state]
    /// Concurrency: [property-owns-values-runner-isolation]
    #[test]
    fn span_merge_contains_both(a in arb_span(), b in arb_span()) {
        let merged = a.merge(b);
        prop_assert!(
            merged.contains_span(a),
            "merged({:?}) must contain a({:?})",
            merged, a
        );
        prop_assert!(
            merged.contains_span(b),
            "merged({:?}) must contain b({:?})",
            merged, b
        );
    }

    /// `Span::at(x)` always produces an empty (zero-width) span.
    ///
    /// A point span has `start == end`, so `is_empty()` must be true.
    /// Guards: Point-span construction retains zero extent at arbitrary offsets.
    /// Kind: contract
    /// Not a type: Span admits ordered endpoints. NestedSpans constructs one enclosing range with
    ///   an inner range and contained point, while TranslatableSpan carries bounded shiftable
    ///   geometry before the operation. Generated offsets up to unsigned thirty-two-bit maximum
    ///   must construct spans with equal endpoints and empty extent.
    /// State: [proptest-owns-generated-numeric-state]
    /// Concurrency: [property-owns-values-runner-isolation]
    #[test]
    fn span_at_is_empty(x in 0usize..=u32::MAX as usize) {
        let span = Span::at(x);
        prop_assert!(
            span.is_empty(),
            "Span::at({}) should be empty, got start={} end={}",
            x, span.start(), span.end()
        );
    }

    /// `to_range()` produces a `Range<usize>` matching the span's offsets.
    ///
    /// The conversion simply widens `u32` to `usize`.
    /// Guards: Range conversion retains admitted start and end coordinates.
    /// Kind: contract
    /// Not a type: Span admits ordered endpoints. NestedSpans constructs one enclosing range with
    ///   an inner range and contained point, while TranslatableSpan carries bounded shiftable
    ///   geometry before the operation. Generated bounded spans must convert to their exact
    ///   standard-library half-open range endpoints.
    /// State: [proptest-owns-generated-numeric-state]
    /// Concurrency: [property-owns-values-runner-isolation]
    #[test]
    fn span_to_range_matches(span in arb_span()) {
        let range = span.to_range();
        let expected = (span.start())..(span.end());
        prop_assert_eq!(range, expected);
    }

    /// Containment is transitive through offsets: if `a` contains span `b`
    /// and `b` contains offset `c`, then `a` must also contain `c`.
    ///
    /// This is a direct consequence of the interval nesting property.
    /// Guards: Nested containment preserves the carried point through both ranges.
    /// Kind: contract
    /// Not a type: Span admits ordered endpoints. NestedSpans constructs one enclosing range with
    ///   an inner range and contained point, while TranslatableSpan carries bounded shiftable
    ///   geometry before the operation. Every generated enclosing-inner-point geometry must satisfy
    ///   actual range containment and point selection without a conditional skip.
    /// State: [proptest-owns-generated-numeric-state]
    /// Concurrency: [property-owns-values-runner-isolation]
    #[test]
    fn span_contains_transitivity(nested in nested_spans()) {
        prop_assert!(nested.outer.contains_span(nested.inner));
        prop_assert!(nested.inner.contains_offset(nested.point));
        prop_assert!(nested.outer.contains_offset(nested.point));
    }
}
