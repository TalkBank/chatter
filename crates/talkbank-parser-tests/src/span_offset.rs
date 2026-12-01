//! Moving a value's document spans by a fixed displacement, for tests that
//! compare a fragment parsed at one offset with the same fragment parsed at
//! another.
//!
//! The model has one span operation, the checked, consuming
//! [`SpanShift::try_map_spans`]. An edit-style shift ("every span at or after
//! `offset` moves by `delta`") is that map with one particular closure, so it
//! lives here, beside the tests that need it, rather than as a second
//! traversal derived into every model type.

use std::convert::Infallible;

use talkbank_model::{Span, SpanShift};

/// `value` with every span starting at or after `offset` moved by `delta`
/// bytes, both ends together, floored at byte zero. A span starting before
/// `offset` is unchanged.
#[must_use]
pub fn shifted<T: SpanShift>(value: T, offset: usize, delta: isize) -> T {
    let moved = value.try_map_spans(&mut |span: Span| {
        Ok::<_, Infallible>(match span.start() >= offset {
            true => Span::new(
                span.start().saturating_add_signed(delta),
                span.end().saturating_add_signed(delta),
            ),
            false => span,
        })
    });
    match moved {
        Ok(value) => value,
        Err(never) => match never {},
    }
}
