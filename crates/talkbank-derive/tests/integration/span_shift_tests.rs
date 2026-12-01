// Deliberately shadow primitive names to verify generated paths.
#![allow(clippy::builtin_type_shadow)]

// Integration tests for the SpanShift derive macro.
//
// The macro generates `impl talkbank_model::SpanShift`, which resolves
// because `talkbank-model` is a dev-dependency.

use talkbank_derive::SpanShift;
use talkbank_model::{Span, SpanShift as SpanShiftTrait};

/// `value` with every span starting at or after `offset` moved by `delta`,
/// through the derived consuming map: the test's displacement, not a model
/// operation.
fn moved<T: talkbank_model::SpanShift>(value: T, offset: usize, delta: isize) -> T {
    let mapped = value.try_map_spans(&mut |span: talkbank_model::Span| {
        Ok::<_, std::convert::Infallible>(match span.start() >= offset {
            true => talkbank_model::Span::new(
                span.start().saturating_add_signed(delta),
                span.end().saturating_add_signed(delta),
            ),
            false => span,
        })
    });
    match mapped {
        Ok(value) => value,
        Err(never) => match never {},
    }
}

// ---------------------------------------------------------------------------
// Test types
// ---------------------------------------------------------------------------

/// Simple struct with a single Span field.
#[derive(Debug, Clone, SpanShift)]
struct Located {
    span: Span,
    value: String,
}

/// User const parameters must not become generated argument or pattern names.
#[allow(non_upper_case_globals)]
#[derive(SpanShift)]
struct ConstNames<
    const r#offset: usize,
    const delta: usize,
    const __tb_map: usize,
    const offset_: usize = 0,
    const __tb_left_0: usize = 0,
    const Ok: usize = 0,
> {
    span: Span,
    #[span_shift(skip)]
    payload: ([u8; offset], [u8; delta], [u8; __tb_map]),
}

/// Guards: Const names cannot capture shift and consuming-map arguments.
/// Kind: contract
/// Not a type: Admitted Shift plans retain active field types and hygienic bindings before
///   recursive span movement. Compiled offset delta map binding and Ok collisions must preserve
///   span movement and opaque payload ownership.
/// State: none
/// Concurrency: none
#[test]
fn const_generic_names_do_not_capture_shift_arguments() -> Result<(), Box<dyn std::error::Error>> {
    let mut value = ConstNames::<1, 2, 3> {
        span: Span::new(10, 20),
        payload: ([1], [2; 2], [3; 3]),
    };
    value = moved(value, 10, 5);
    assert_eq!(value.span, Span::new(15, 25));
    let mapped = value
        .try_map_spans(&mut |span| Ok::<_, ()>(Span::new(span.start() + 1, span.end() + 1)))
        .map_err(|error| format!("{error:?}"))?;
    assert_eq!(mapped.span, Span::new(16, 26));
    assert_eq!(mapped.payload, ([1], [2; 2], [3; 3]));
    Ok(())
}

#[allow(non_camel_case_types)]
#[derive(SpanShift)]
struct PreludeNames<Result, FnMut, usize, isize, talkbank_model> {
    span: Span,
    #[span_shift(skip)]
    payload: (Result, FnMut, usize, isize, talkbank_model),
}

/// Guards: Generic names cannot replace generated Result `FnMut` or primitive paths.
/// Kind: contract
/// Not a type: Admitted Shift plans retain active field types and hygienic bindings before
///   recursive span movement. A consumer using five runtime-like generic names must compile and
///   preserve its frozen payload through mapping.
/// State: none
/// Concurrency: none
#[test]
fn generic_names_do_not_capture_generated_type_paths() -> Result<(), Box<dyn std::error::Error>> {
    let mut value = PreludeNames {
        span: Span::new(10, 20),
        payload: (Frozen(Span::new(30, 40)), (), (), (), ()),
    };
    value = moved(value, 10, 5);
    let mapped = value
        .try_map_spans(&mut Ok::<_, ()>)
        .map_err(|error| format!("{error:?}"))?;
    assert_eq!(mapped.span, Span::new(15, 25));
    assert_eq!(mapped.payload.0, Frozen(Span::new(30, 40)));
    Ok(())
}

/// Struct containing Option<Span>.
#[derive(Debug, Clone, SpanShift)]
struct MaybeLocated {
    span: Option<Span>,
}

/// Struct containing Vec of inner `SpanShift` types.
#[derive(Debug, Clone, SpanShift)]
struct Container {
    items: Vec<Located>,
}

/// Struct with a skipped field.
#[derive(Debug, Clone, SpanShift)]
struct WithSkipped {
    span: Span,
    #[span_shift(skip)]
    frozen_span: Span,
}

/// Intentionally does not implement `SpanShift`: skipped fields are not inputs
/// to recursive span movement, regardless of whether they contain a span.
#[derive(Debug, Clone, PartialEq)]
struct Frozen(Span);

#[derive(SpanShift)]
struct GenericSkipped<T, U> {
    spans: Vec<T>,
    #[span_shift(skip)]
    frozen: U,
}

#[derive(SpanShift)]
enum GenericPositioned<T, U> {
    Tuple(Option<T>, #[span_shift(skip)] U),
    Named {
        span: T,
        #[span_shift(skip)]
        frozen: U,
    },
}

/// Guards: Skipped generic payloads impose no recursive shift requirement.
/// Kind: contract
/// Not a type: Admitted Shift plans retain active field types and hygienic bindings before
///   recursive span movement. Compiled Frozen payloads deliberately lack `SpanShift` while active
///   nested Span fields still move.
/// State: none
/// Concurrency: none
#[test]
fn skipped_generic_payloads_require_no_shift_implementation() {
    let frozen = Frozen(Span::new(30, 40));
    let mut node = GenericSkipped {
        spans: vec![Span::new(10, 20)],
        frozen: frozen.clone(),
    };
    node = moved(node, 10, 5);
    assert_eq!(node.spans, vec![Span::new(15, 25)]);
    assert_eq!(node.frozen, frozen);

    let cases = [
        GenericPositioned::Tuple(Some(Span::new(10, 20)), frozen.clone()),
        GenericPositioned::Named {
            span: Span::new(10, 20),
            frozen: frozen.clone(),
        },
    ];
    for node in &cases.map(|node| moved(node, 10, 5)) {
        match node {
            GenericPositioned::Tuple(span, payload) => {
                assert_eq!(*span, Some(Span::new(15, 25)));
                assert_eq!(*payload, frozen);
            }
            GenericPositioned::Named {
                span,
                frozen: payload,
            } => {
                assert_eq!(*span, Span::new(15, 25));
                assert_eq!(*payload, frozen);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, SpanShift)]
enum Positioned {
    Empty,
    Tuple(Span, #[span_shift(skip)] Frozen),
    Named {
        spans: Vec<Option<Span>>,
        #[span_shift(skip)]
        frozen: Frozen,
    },
}

/// Guards: Every enum shape shifts active spans and preserves skipped fields.
/// Kind: contract
/// Not a type: Admitted Shift plans retain active field types and hygienic bindings before
///   recursive span movement. Actual unit tuple named Option and vector payloads must support
///   forward and inverse movement.
/// State: none
/// Concurrency: none
#[test]
fn enum_shapes_shift_only_owned_positions_and_preserve_skipped_payloads() {
    let frozen = Frozen(Span::new(30, 40));
    let cases = [
        (Positioned::Empty, Positioned::Empty),
        (
            Positioned::Tuple(Span::new(10, 20), frozen.clone()),
            Positioned::Tuple(Span::new(15, 25), frozen.clone()),
        ),
        (
            Positioned::Named {
                spans: vec![None, Some(Span::new(2, 4)), Some(Span::new(10, 20))],
                frozen: frozen.clone(),
            },
            Positioned::Named {
                spans: vec![None, Some(Span::new(2, 4)), Some(Span::new(15, 25))],
                frozen,
            },
        ),
    ];
    for (before, expected) in cases {
        let mut actual = before.clone();
        actual = moved(actual, 10, 5);
        assert_eq!(actual, expected);
        actual = moved(actual, 15, -5);
        assert_eq!(actual, before);
    }
}

// ---------------------------------------------------------------------------
// Task 3: SpanShift tests (8 tests)
// ---------------------------------------------------------------------------

/// Guards: Present optional spans participate in generated movement.
/// Kind: contract
/// Not a type: Admitted Shift plans retain active field types and hygienic bindings before
///   recursive span movement. The generated `MaybeLocated` adapter must move ten-to-twenty by three
///   bytes.
/// State: none
/// Concurrency: none
#[test]
fn option_some_shifts() {
    let mut m = MaybeLocated {
        span: Some(Span::new(10, 20)),
    };
    m = moved(m, 5, 3);
    assert_eq!(
        m.span.as_ref().map(|span| (span.start(), span.end())),
        Some((13, 23))
    );
}

/// Guards: Absent optional spans remain absent through generated movement.
/// Kind: contract
/// Not a type: Admitted Shift plans retain active field types and hygienic bindings before
///   recursive span movement. The generated `MaybeLocated` adapter must traverse None without
///   inventing source positions.
/// State: none
/// Concurrency: none
#[test]
fn option_none_noop() {
    let mut m = MaybeLocated { span: None };
    m = moved(m, 0, 10);
    assert!(m.span.is_none());
}

/// Guards: Vector traversal moves every eligible nested span and preserves earlier ones.
/// Kind: contract
/// Not a type: Admitted Shift plans retain active field types and hygienic bindings before
///   recursive span movement. Three Located elements exercise recursive generated dispatch on both
///   sides of the threshold.
/// State: none
/// Concurrency: none
#[test]
fn vec_recursion_all_elements_shifted() {
    let mut c = Container {
        items: vec![
            Located {
                span: Span::new(10, 20),
                value: "a".into(),
            },
            Located {
                span: Span::new(30, 40),
                value: "b".into(),
            },
            Located {
                span: Span::new(5, 8),
                value: "c".into(),
            },
        ],
    };
    c = moved(c, 10, 7);
    // Items at or after offset 10 get shifted.
    assert_eq!(c.items[0].span.start(), 17);
    assert_eq!(c.items[0].span.end(), 27);
    assert_eq!(c.items[1].span.start(), 37);
    assert_eq!(c.items[1].span.end(), 47);
    // Item before offset 10 is untouched.
    assert_eq!(c.items[2].span.start(), 5);
    assert_eq!(c.items[2].span.end(), 8);
}

/// Guards: Explicitly skipped span fields remain fixed while active spans move.
/// Kind: contract
/// Not a type: Admitted Shift plans retain active field types and hygienic bindings before
///   recursive span movement. The two equal initial spans must diverge according to admitted field
///   participation.
/// State: none
/// Concurrency: none
#[test]
fn skip_field_not_shifted() {
    let mut w = WithSkipped {
        span: Span::new(10, 20),
        frozen_span: Span::new(10, 20),
    };
    w = moved(w, 0, 5);
    // Non-skipped span shifted.
    assert_eq!(w.span.start(), 15);
    assert_eq!(w.span.end(), 25);
    // Skipped span unchanged.
    assert_eq!(w.frozen_span.start(), 10);
    assert_eq!(w.frozen_span.end(), 20);
}
#[derive(talkbank_derive::SpanShift)]
struct RawDeclaration<r#T> {
    value: T,
}

#[derive(talkbank_derive::SpanShift)]
struct RawOccurrence<T> {
    value: r#T,
}

/// Guards: Raw declaration and occurrence names receive the same inferred shift bound.
/// Kind: contract
/// Not a type: Admitted Shift plans retain active field types and hygienic bindings before
///   recursive span movement. Compiled raw T spellings must support both incremental shift and
///   consuming identity mapping.
/// State: none
/// Concurrency: none
#[test]
fn raw_parameter_spellings_share_inferred_bounds() -> Result<(), Box<dyn std::error::Error>> {
    use talkbank_model::SpanShift;
    let mut declaration = RawDeclaration {
        value: talkbank_model::Span::new(10, 12),
    };
    let mut occurrence = RawOccurrence {
        value: talkbank_model::Span::new(10, 12),
    };
    declaration = moved(declaration, 10, 3);
    occurrence = moved(occurrence, 10, 3);
    assert_eq!(declaration.value, talkbank_model::Span::new(13, 15));
    assert_eq!(occurrence.value, declaration.value);
    let mapped = occurrence
        .try_map_spans(&mut |span| Ok::<_, ()>(span))
        .map_err(|error| format!("{error:?}"))?;
    assert_eq!(mapped.value, declaration.value);
    Ok(())
}
