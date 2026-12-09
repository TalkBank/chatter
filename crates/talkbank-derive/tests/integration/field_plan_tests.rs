//! Native Rust boundary contracts, not canonical CHAT coverage.
// Deliberately shadow primitive names to verify generated paths.
#![allow(clippy::builtin_type_shadow)]

use talkbank_derive::{SemanticEq as Equality, SpanShift as Shift};
use talkbank_model::model::{
    SemanticDiff, SemanticDiffContext, SemanticDiffReport, SemanticEq, SemanticPath,
};
use talkbank_model::{Span, SpanShift};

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

#[derive(Equality)]
struct RawContext {
    value: u32,
    #[semantic_eq(skip)]
    r#location: crate::r#Location,
    #[semantic_eq(skip)]
    fallback: Span,
}

#[derive(Equality)]
enum RawOptionalContext {
    Tuple(u32, #[semantic_eq(skip)] r#Option<r#Span>),
}

/// Guards: Raw identifier spellings preserve preferred diagnostic location selection.
/// Kind: contract
/// Not a type: Admitted Semantic and Shift plans retain hygienic bindings participation and
///   selected diagnostic context. Compiled location and optional Span fields must select the
///   left-side location ahead of fallback spans.
/// State: none
/// Concurrency: none
#[test]
fn raw_context_names_preserve_location_selection() {
    let value = |number| RawContext {
        value: number,
        location: crate::Location::Located(Span::new(10, 12)),
        fallback: Span::new(30, 32),
    };
    let left = value(1);
    let selected = left.semantic_diff(&value(2)).differences()[0].location;
    assert_eq!(selected, crate::Location::Located(Span::new(10, 12)));
    assert_ne!(selected, crate::Location::Located(left.fallback));
    let left = RawOptionalContext::Tuple(1, Some(Span::new(10, 12)));
    let right = RawOptionalContext::Tuple(2, None);
    assert_eq!(
        left.semantic_diff(&right).differences()[0].location,
        crate::Location::Located(Span::new(10, 12))
    );
}

mod macro_shadowing {
    use super::*;

    // A caller's macro must not rewrite generated variant descriptions.
    macro_rules! stringify {
        ($($tokens:tt)*) => {
            "caller macro"
        };
    }

    #[derive(Equality)]
    enum Variants {
        Named { value: u32 },
        Tuple(u32),
        Unit,
    }

    /// Guards: Caller stringify cannot hijack generated variant mismatch descriptions.
    /// Kind: contract
    /// Not a type: Admitted Semantic and Shift plans retain hygienic bindings participation and
    ///   selected diagnostic context. Three consumer enum shapes must preserve real variant names
    ///   despite an intentionally shadowing macro.
    /// State: none
    /// Concurrency: none
    #[test]
    fn variant_descriptions_do_not_resolve_caller_macros() {
        assert_eq!(stringify!(control), "caller macro");
        let values = [
            (Variants::Named { value: 1 }, "Named"),
            (Variants::Tuple(1), "Tuple"),
            (Variants::Unit, "Unit"),
        ];
        for (left, left_name) in &values {
            for (right, right_name) in &values {
                let report = left.semantic_diff(right);
                if left_name == right_name {
                    assert!(report.is_empty());
                } else {
                    assert_eq!(report.differences().len(), 1);
                    let difference = &report.differences()[0];
                    assert_eq!(difference.left, *left_name);
                    assert_eq!(difference.right, *right_name);
                }
            }
        }
    }
}

#[allow(non_camel_case_types)]
#[derive(Equality)]
struct PrimitiveName<bool> {
    value: u32,
    #[semantic_eq(skip)]
    opaque: bool,
}

/// Guards: A generic parameter named bool cannot capture equality's return type.
/// Kind: contract
/// Not a type: Admitted Semantic and Shift plans retain hygienic bindings participation and
///   selected diagnostic context. The compiled consumer uses an opaque skipped bool parameter while
///   generated comparisons return the Rust primitive.
/// State: none
/// Concurrency: none
#[test]
fn generic_names_do_not_capture_equality_return_type() {
    let value = PrimitiveName {
        value: 1,
        opaque: Frozen,
    };
    assert!(value.semantic_eq(&PrimitiveName {
        value: 1,
        opaque: Frozen
    }));
    assert!(!value.semantic_eq(&PrimitiveName {
        value: 2,
        opaque: Frozen
    }));
    let _ = value.opaque;
}

#[allow(non_upper_case_globals)]
#[derive(Equality, Shift, talkbank_derive::ValidationTagged)]
enum ConstBindings<
    const r#other: usize = 0,
    const other_: usize = 0,
    const path: usize = 0,
    const report: usize = 0,
    const ctx: usize = 0,
    const __prev_location: usize = 0,
    const left_variant: usize = 0,
    const right_variant: usize = 0,
    const __tb_left_0: usize = 0,
    const __tb_right_0: usize = 0,
    const Ok: usize = 0,
> {
    Named {
        value: u32,
        #[semantic_eq(skip)]
        span: Span,
    },
    Tuple(u32, #[semantic_eq(skip)] Span),
}

/// Guards: Const-generic names cannot capture generated traversal bindings or arguments.
/// Kind: contract
/// Not a type: Admitted Semantic and Shift plans retain hygienic bindings participation and
///   selected diagnostic context. Eleven collision-prone names must survive named tuple equality
///   diff shift and consuming-map emission.
/// State: none
/// Concurrency: none
#[test]
fn const_generic_names_cannot_capture_equality_diff_or_field_bindings()
-> Result<(), Box<dyn std::error::Error>> {
    let named = |value| ConstBindings::Named {
        value,
        span: Span::new(10, 20),
    };
    let left: ConstBindings = named(1);
    assert_eq!(
        talkbank_model::model::ValidationTagged::validation_tag(&left),
        talkbank_model::model::ValidationTag::Clean
    );
    assert!(left.semantic_eq(&named(1)));
    assert!(!left.semantic_eq(&named(2)));
    let report = left.semantic_diff(&named(2));
    assert_eq!(report.differences().len(), 1);
    assert_eq!(report.differences()[0].path, "value");
    assert_eq!(
        report.differences()[0].location,
        crate::Location::Located(Span::new(10, 20))
    );

    let mut tuple: ConstBindings = ConstBindings::Tuple(1, Span::new(10, 20));
    assert!(!left.semantic_eq(&tuple));
    assert_eq!(left.semantic_diff(&tuple).differences().len(), 1);
    assert_eq!(
        tuple
            .semantic_diff(&ConstBindings::Tuple(2, Span::new(10, 20)))
            .differences()[0]
            .path,
        "[0]"
    );
    tuple = moved(tuple, 10, 5);
    let mapped = tuple
        .try_map_spans(&mut |span| Ok::<_, ()>(Span::new(span.start() + 1, span.end() + 1)))
        .map_err(|error| format!("{error:?}"))?;
    let ConstBindings::Tuple(value, span) = mapped else {
        return Err("variant changed".into());
    };
    assert_eq!(value, 1);
    assert_eq!(span, Span::new(16, 26));
    Ok(())
}

// Inherent methods must never replace the generated trait's recursive calls.
#[derive(Clone, Equality, Shift)]
struct MethodCollision {
    value: String,
    #[semantic_eq(skip)]
    span: Span,
}

// Deliberate traps: correct generated calls bypass these. Each answers wrongly
// rather than panicking, so selecting one fails the dispatch tests' own
// assertions: equality and diffing invert, and shifting and mapping move the
// span to the empty span at 0.
#[allow(dead_code)] // Reason: reachable only through a dispatch defect.
impl MethodCollision {
    fn semantic_eq(&self, other: &Self) -> bool {
        self.value != other.value
    }

    fn semantic_diff_into(
        &self,
        other: &Self,
        path: &SemanticPath,
        report: &mut SemanticDiffReport,
        _ctx: &mut SemanticDiffContext,
    ) {
        if self.value == other.value {
            report.push(
                path,
                talkbank_model::model::SemanticDiffKind::ValueMismatch,
                self.value.clone(),
                other.value.clone(),
                talkbank_model::Location::Unlocated,
            );
        }
    }

    // Same name and shape as the trait method generated code calls; an
    // unqualified call would select this inherent one first.
    fn shift_spans<E>(
        &mut self,
        map: &mut impl FnMut(Span) -> Result<Span, E>,
        _pass: talkbank_model::SpanShiftPass<'_>,
    ) -> Result<(), E> {
        self.span = map(Span::new(0, 0))?;
        Ok(())
    }
}

#[derive(Equality, Shift)]
struct CollisionStruct {
    payload: MethodCollision,
}

#[derive(Equality, Shift)]
enum CollisionEnum {
    Tuple(MethodCollision),
    Named { payload: MethodCollision },
}

fn collision(value: &str) -> MethodCollision {
    MethodCollision {
        value: value.into(),
        span: Span::new(10, 20),
    }
}

fn collision_variants(value: &str) -> [CollisionEnum; 2] {
    [
        CollisionEnum::Tuple(collision(value)),
        CollisionEnum::Named {
            payload: collision(value),
        },
    ]
}

/// Guards: Generated equality dispatches through the trait despite inherent-name collisions.
/// Kind: contract
/// Not a type: Admitted Semantic and Shift plans retain hygienic bindings participation and
///   selected diagnostic context. Real nested consumer types provide wrong-answer inherent equality
///   methods that correct generated calls must bypass.
/// State: none
/// Concurrency: none
#[test]
fn equality_dispatch_cannot_select_an_inherent_field_method() {
    let left = CollisionStruct {
        payload: collision("left"),
    };
    assert!(left.semantic_eq(&CollisionStruct {
        payload: collision("left")
    }));
    assert!(!left.semantic_eq(&CollisionStruct {
        payload: collision("right")
    }));
    for ((left, same), different) in collision_variants("left")
        .into_iter()
        .zip(collision_variants("left"))
        .zip(collision_variants("right"))
    {
        assert!(left.semantic_eq(&same));
        assert!(!left.semantic_eq(&different));
    }
}

/// Guards: Generated diff dispatches through the trait despite inherent-name collisions.
/// Kind: contract
/// Not a type: Admitted Semantic and Shift plans retain hygienic bindings participation and
///   selected diagnostic context. Real nested consumer types provide silent inherent diff
///   methods and still produce one observed difference.
/// State: none
/// Concurrency: none
#[test]
fn diff_dispatch_cannot_select_an_inherent_field_method() {
    let left = CollisionStruct {
        payload: collision("left"),
    };
    assert!(
        left.semantic_diff(&CollisionStruct {
            payload: collision("left")
        })
        .is_empty()
    );
    assert_eq!(
        left.semantic_diff(&CollisionStruct {
            payload: collision("right")
        })
        .differences()
        .len(),
        1
    );
    for ((left, same), different) in collision_variants("left")
        .into_iter()
        .zip(collision_variants("left"))
        .zip(collision_variants("right"))
    {
        assert!(left.semantic_diff(&same).is_empty());
        assert_eq!(left.semantic_diff(&different).differences().len(), 1);
    }
}

/// Guards: Generated shifting dispatches through the trait despite inherent-name collisions.
/// Kind: contract
/// Not a type: Admitted Semantic and Shift plans retain hygienic bindings participation and
///   selected diagnostic context. Nested named and tuple consumer variants must move spans without
///   selecting inert inherent shift methods.
/// State: none
/// Concurrency: none
#[test]
fn shift_dispatch_cannot_select_an_inherent_field_method() {
    let mut node = CollisionStruct {
        payload: collision("left"),
    };
    node = moved(node, 10, 5);
    assert_eq!(node.payload.span, Span::new(15, 25));
    for mut node in collision_variants("left") {
        node = moved(node, 10, 5);
        let payload = match node {
            CollisionEnum::Tuple(payload) | CollisionEnum::Named { payload } => payload,
        };
        assert_eq!(payload.span, Span::new(15, 25));
    }
}

// This payload deliberately implements neither generated trait.
#[derive(Clone)]
struct Frozen;

#[derive(Clone, Equality, Shift)]
enum Raw {
    Named {
        r#type: u32,
        #[semantic_eq(skip)]
        r#match: Option<Span>,
        #[semantic_eq(skip)]
        #[span_shift(skip)]
        __tb_left_0: Frozen,
    },
    Tuple(
        u32,
        #[semantic_eq(skip)] Span,
        #[semantic_eq(skip)]
        #[span_shift(skip)]
        Frozen,
    ),
    Empty,
}

/// Guards: Raw fields and generator-like names preserve selected diff context and shifts.
/// Kind: contract
/// Not a type: Admitted Semantic and Shift plans retain hygienic bindings participation and
///   selected diagnostic context. Compiled keyword fields and an opaque skipped payload must retain
///   exact paths and source spans.
/// State: none
/// Concurrency: none
#[test]
fn raw_fields_and_generated_name_spellings_preserve_diff_and_shift()
-> Result<(), Box<dyn std::error::Error>> {
    let left = Raw::Named {
        r#type: 1,
        r#match: Some(Span::new(10, 12)),
        __tb_left_0: Frozen,
    };
    let mut right = Raw::Named {
        r#type: 2,
        r#match: Some(Span::new(20, 22)),
        __tb_left_0: Frozen,
    };
    assert!(!left.semantic_eq(&right));
    let report = left.semantic_diff(&right);
    assert_eq!(report.differences().len(), 1);
    assert_eq!(report.differences()[0].path, "r#type");
    assert_eq!(
        report.differences()[0].location,
        crate::Location::Located(Span::new(10, 12))
    );
    right = moved(right, 20, -5);
    match right {
        Raw::Named { r#match, .. } => assert_eq!(r#match, Some(Span::new(15, 17))),
        Raw::Tuple(..) | Raw::Empty => return Err("wrong variant".into()),
    }
    assert!(Raw::Empty.semantic_eq(&Raw::Empty));
    Ok(())
}

/// Guards: Tuple diffs bind skipped left context without traversing opaque payloads.
/// Kind: contract
/// Not a type: Admitted Semantic and Shift plans retain hygienic bindings participation and
///   selected diagnostic context. The consumer tuple's skipped Span must locate the value
///   difference while Frozen needs no semantic or shift trait.
/// State: none
/// Concurrency: none
#[test]
fn tuple_enum_keeps_skipped_context_without_requiring_payload_traits()
-> Result<(), Box<dyn std::error::Error>> {
    let left = Raw::Tuple(1, Span::new(10, 12), Frozen);
    let mut right = Raw::Tuple(2, Span::new(20, 22), Frozen);
    let report = left.semantic_diff(&right);
    assert_eq!(report.differences()[0].path, "[0]");
    assert_eq!(
        report.differences()[0].location,
        crate::Location::Located(Span::new(10, 12))
    );
    right = moved(right, 20, 5);
    match right {
        Raw::Tuple(_, span, _) => assert_eq!(span, Span::new(25, 27)),
        Raw::Named { .. } | Raw::Empty => return Err("wrong variant".into()),
    }
    Ok(())
}

#[derive(Shift)]
enum ParameterNames {
    Named {
        offset: Span,
        delta: Span,
        r#type: Span,
    },
}

/// Guards: Fields named offset and delta cannot capture generated shift arguments.
/// Kind: contract
/// Not a type: Admitted Semantic and Shift plans retain hygienic bindings participation and
///   selected diagnostic context. Three colliding named fields must retain the 10-byte threshold
///   and five-byte displacement.
/// State: none
/// Concurrency: none
#[test]
fn field_names_cannot_shadow_shift_parameters() {
    let mut value = ParameterNames::Named {
        offset: Span::new(1, 3),
        delta: Span::new(10, 12),
        r#type: Span::new(20, 22),
    };
    value = moved(value, 10, 5);
    let ParameterNames::Named {
        offset,
        delta,
        r#type,
    } = value;
    assert_eq!(offset, Span::new(1, 3));
    assert_eq!(delta, Span::new(15, 17));
    assert_eq!(r#type, Span::new(25, 27));
}

#[derive(Equality)]
struct Generic<'a, T = String, const N: usize = 2>
where
    T: SemanticEq + SemanticDiff,
{
    text: &'a str,
    payload: T,
    #[semantic_eq(skip)]
    marker: std::marker::PhantomData<[u8; N]>,
}

#[derive(Shift)]
struct GenericShift<T> {
    values: Vec<T>,
}

/// Guards: Generated implementations preserve user generics and recursive field bounds.
/// Kind: contract
/// Not a type: Admitted Semantic and Shift plans retain hygienic bindings participation and
///   selected diagnostic context. Compiled borrowed defaulted semantic payloads and generic vectors
///   must retain their original where clauses.
/// State: none
/// Concurrency: none
#[test]
fn generics_preserve_lifetimes_defaults_where_clauses_and_recursive_bounds() {
    let left: Generic<'_> = Generic {
        text: "same",
        payload: "left".into(),
        marker: std::marker::PhantomData,
    };
    let right: Generic<'_> = Generic {
        text: "same",
        payload: "right".into(),
        marker: std::marker::PhantomData,
    };
    assert!(!left.semantic_eq(&right));
    assert_eq!(left.semantic_diff(&right).differences()[0].path, "payload");
    let mut shifted = GenericShift {
        values: vec![Span::new(10, 20)],
    };
    shifted = moved(shifted, 10, 5);
    assert_eq!(shifted.values, vec![Span::new(15, 25)]);
}

#[derive(Equality)]
struct Fallback {
    value: u32,
    #[semantic_eq(skip)]
    earlier: Span,
    #[semantic_eq(skip)]
    later: Option<Span>,
}

/// Guards: Named diff context uses the last candidate and preserves optional absence.
/// Kind: policy
/// Not a type: Admitted Semantic and Shift plans retain hygienic bindings participation and
///   selected diagnostic context. The fallback policy must select the later optional span and
///   remain unlocated when it is absent.
/// State: none
/// Concurrency: none
#[test]
fn named_context_keeps_last_candidate_and_absent_option_policy() {
    let make = |value, later| Fallback {
        value,
        earlier: Span::new(1, 3),
        later,
    };
    let left = make(1, Some(Span::new(10, 12)));
    assert_eq!(left.earlier, Span::new(1, 3));
    let right = make(2, Some(Span::new(20, 22)));
    assert_eq!(
        left.semantic_diff(&right).differences()[0].location,
        crate::Location::Located(Span::new(10, 12))
    );
    assert_eq!(
        make(1, None).semantic_diff(&right).differences()[0].location,
        crate::Location::Unlocated
    );
}

#[derive(Equality)]
struct Priority {
    first: u32,
    second: u32,
    third: u32,
    #[semantic_eq(skip)]
    span: Span,
    #[semantic_eq(skip)]
    speaker_span: Span,
}

/// Guards: Truncated diff traversal restores the caller's path and source context.
/// Kind: contract
/// Not a type: Admitted Semantic and Shift plans retain hygienic bindings participation and
///   selected diagnostic context. A one-difference limit must stop nested emission yet leave
///   subsequent caller diagnostics under parent context.
/// State: none
/// Concurrency: none
#[test]
fn truncation_restores_caller_path_and_context_after_selected_span() {
    let left = Priority {
        first: 1,
        second: 2,
        third: 3,
        span: Span::new(10, 12),
        speaker_span: Span::new(20, 22),
    };
    let right = Priority {
        first: 4,
        second: 5,
        third: 6,
        span: Span::new(30, 32),
        speaker_span: Span::new(40, 42),
    };
    let mut path = SemanticPath::new();
    path.push_field("parent");
    let mut ctx = SemanticDiffContext::new();
    ctx.push_location(crate::Location::Located(Span::new(1, 3)));
    let mut report = SemanticDiffReport::new(1);
    left.semantic_diff_into(&right, &mut path, &mut report, &mut ctx);
    assert!(report.is_truncated());
    assert_eq!(report.differences().len(), 1);
    assert_eq!(report.differences()[0].path, "parent.first");
    assert_eq!(
        report.differences()[0].location,
        crate::Location::Located(Span::new(10, 12))
    );
    assert_eq!(
        ctx.current_location(),
        crate::Location::Located(Span::new(1, 3))
    );
    let mut tail = SemanticDiffReport::new(1);
    1u32.semantic_diff_into(&2, &mut path, &mut tail, &mut ctx);
    assert_eq!(tail.differences()[0].path, "parent");
    assert_eq!(
        tail.differences()[0].location,
        crate::Location::Located(Span::new(1, 3))
    );
    assert_eq!(left.speaker_span, Span::new(20, 22));
}

/// Guards: Consuming span mapping dispatches through the trait for all aggregate shapes.
/// Kind: contract
/// Not a type: Admitted Semantic and Shift plans retain hygienic bindings participation and
///   selected diagnostic context. A checked `FragmentSource` must rebase nested spans while bypassing
///   inert inherent mapping methods.
/// State: none
/// Concurrency: none
#[test]
fn consuming_map_dispatch_cannot_select_an_inherent_field_method()
-> Result<(), Box<dyn std::error::Error>> {
    let source = talkbank_model::FragmentSource::new("01234567890123456789", 5)
        .map_err(|error| format!("source: {error:?}"))?;
    let value = source
        .rebase(CollisionStruct {
            payload: collision("payload"),
        })
        .map_err(|error| format!("contained: {error:?}"))?;
    assert_eq!(value.payload.span, Span::new(15, 25));
    for value in collision_variants("payload") {
        let mapped = source
            .rebase(value)
            .map_err(|error| format!("contained: {error:?}"))?;
        let payload = match mapped {
            CollisionEnum::Tuple(value) | CollisionEnum::Named { payload: value } => value,
        };
        assert_eq!(payload.span, Span::new(15, 25));
    }
    Ok(())
}

/// Neither this payload nor its aggregate can be cloned or span-mapped.
#[derive(Debug, PartialEq)]
struct OwnedPayload(String);

#[derive(Debug, Shift)]
struct OwnedSpans<T> {
    first: Span,
    second: Option<Box<Span>>,
    #[span_shift(skip)]
    payload: T,
}

/// Guards: Checked mapping consumes opaque payload ownership and rejects a later invalid span.
/// Kind: contract
/// Not a type: Admitted Semantic and Shift plans retain hygienic bindings participation and
///   selected diagnostic context. Two independently admitted fragment ranges must produce either
///   the complete mapped aggregate or exact rejection without a partial result.
/// State: none
/// Concurrency: none
#[test]
fn checked_mapping_moves_opaque_ownership_and_rejects_later_invalid_spans()
-> Result<(), Box<dyn std::error::Error>> {
    let source = talkbank_model::FragmentSource::new("abcd", 10)
        .map_err(|error| format!("source: {error:?}"))?;
    let make = |end| OwnedSpans {
        first: Span::new(0, 1),
        second: Some(Box::new(Span::new(2, end))),
        payload: OwnedPayload("retained".into()),
    };
    let mapped = source
        .rebase(make(4))
        .map_err(|error| format!("contained spans: {error:?}"))?;
    assert_eq!(mapped.first, Span::new(10, 11));
    assert_eq!(mapped.second.as_deref(), Some(&Span::new(12, 14)));
    assert_eq!(mapped.payload, OwnedPayload("retained".into()));
    let failure = source
        .rebase(make(5))
        .err()
        .ok_or("no partly mapped aggregate")?;
    assert_eq!(
        failure,
        talkbank_model::FragmentRebaseError::OutsideInput {
            span: Span::new(2, 5),
            input: Span::new(0, 4),
        }
    );
    Ok(())
}
