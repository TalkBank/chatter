//! Shared trait for translating a value's document spans.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>

use crate::{DiagnosticLocation, ErrorLabel, Location, ParseError, Span};

/// Translate every document span a value holds through one checked map.
///
/// One operation: fragment rebasing maps each span from fragment-local to
/// document coordinates, and any other movement (an edit-style shift, a
/// test's displacement) is a closure over the same map. Implementations
/// exist for AST nodes, errors, and primitive types (no spans).
///
/// # Two methods, one entry
///
/// Implementations write [`shift_spans`](Self::shift_spans), which changes
/// each span where it lies: nothing is moved or rebuilt, so a whole parsed
/// file is shifted (or, at offset zero, range-checked) without copying it.
/// Callers use [`try_map_spans`](Self::try_map_spans), the one way to start
/// a shift. It owns the value for the whole pass and drops it on failure, so
/// a partially shifted value is never observable. `shift_spans` needs a
/// [`SpanShiftPass`], which only `try_map_spans` can make; an implementation
/// passes the one it was given to its fields.
pub trait SpanShift {
    /// Translate each document span of this value in place, through `map`.
    /// On error some spans may already be translated; the caller holding
    /// `pass` is `try_map_spans`, which then discards the value. Independently
    /// owned diagnostic snippets and fields marked `span_shift(skip)` stay
    /// unchanged.
    fn shift_spans<E>(
        &mut self,
        map: &mut impl FnMut(Span) -> Result<Span, E>,
        pass: SpanShiftPass<'_>,
    ) -> Result<(), E>;

    /// Consume a value and translate each document span through a checked map.
    /// Failure exposes no partially translated value.
    fn try_map_spans<E>(mut self, map: &mut impl FnMut(Span) -> Result<Span, E>) -> Result<Self, E>
    where
        Self: Sized,
    {
        self.shift_spans(map, SpanShiftPass(std::marker::PhantomData))?;
        Ok(self)
    }
}

/// Proof that a shift was started by [`SpanShift::try_map_spans`].
///
/// Its field is private, so no code outside this module can make one, and
/// [`SpanShift::shift_spans`] (which may leave a value half shifted on error)
/// is callable only from inside a pass that will discard such a value. The
/// lifetime brands the token to one pass: it is invariant and never
/// `'static`, so an implementation cannot keep it (in a static, say) to call
/// `shift_spans` later, outside any pass.
///
/// One gap no token closes: a hand-written implementation that discards a
/// field's error (`let _ = field.shift_spans(..)`) and carries on. Every
/// implementation propagates with `?`; the derive cannot do otherwise.
#[derive(Clone, Copy, Debug)]
pub struct SpanShiftPass<'pass>(std::marker::PhantomData<fn(&'pass ()) -> &'pass ()>);

impl SpanShift for Span {
    fn shift_spans<E>(
        &mut self,
        map: &mut impl FnMut(Self) -> Result<Self, E>,
        _pass: SpanShiftPass<'_>,
    ) -> Result<(), E> {
        *self = map(*self)?;
        Ok(())
    }
}

impl SpanShift for Location {
    fn shift_spans<E>(
        &mut self,
        map: &mut impl FnMut(Span) -> Result<Span, E>,
        pass: SpanShiftPass<'_>,
    ) -> Result<(), E> {
        match self {
            Self::Located(span) => span.shift_spans(map, pass),
            Self::Unlocated => Ok(()),
        }
    }
}

impl SpanShift for ErrorLabel {
    fn shift_spans<E>(
        &mut self,
        map: &mut impl FnMut(Span) -> Result<Span, E>,
        pass: SpanShiftPass<'_>,
    ) -> Result<(), E> {
        self.span.shift_spans(map, pass)
    }
}

impl SpanShift for DiagnosticLocation {
    fn shift_spans<E>(
        &mut self,
        map: &mut impl FnMut(Span) -> Result<Span, E>,
        pass: SpanShiftPass<'_>,
    ) -> Result<(), E> {
        match self {
            Self::Known { span, position } => {
                let original = *span;
                span.shift_spans(map, pass)?;
                // A line and column describe the old place; they stay only
                // when the span did not move.
                if *span != original {
                    *position = None;
                }
                Ok(())
            }
            Self::Unlocated => Ok(()),
        }
    }
}

impl SpanShift for ParseError {
    fn shift_spans<E>(
        &mut self,
        map: &mut impl FnMut(Span) -> Result<Span, E>,
        pass: SpanShiftPass<'_>,
    ) -> Result<(), E> {
        self.location.shift_spans(map, pass)?;
        self.labels.shift_spans(map, pass)
    }
}

/// Implement [`SpanShift`] for types that hold no document span: shifting
/// them does nothing. Listed explicitly, never a default method, so a new
/// model type cannot silently skip its spans.
macro_rules! span_free {
    ($($ty:ty),+ $(,)?) => {
        $(
            impl $crate::SpanShift for $ty {
                fn shift_spans<E>(
                    &mut self,
                    _map: &mut impl FnMut($crate::Span) -> Result<$crate::Span, E>,
                    _pass: $crate::SpanShiftPass<'_>,
                ) -> Result<(), E> {
                    Ok(())
                }
            }
        )+
    };
}
pub(crate) use span_free;

span_free!(
    String,
    std::sync::Arc<str>,
    smol_str::SmolStr,
    bool,
    u8,
    u32,
    u64,
    std::num::NonZeroUsize,
    usize,
    i32,
    i64,
);

impl<T: SpanShift> SpanShift for Option<T> {
    fn shift_spans<E>(
        &mut self,
        map: &mut impl FnMut(Span) -> Result<Span, E>,
        pass: SpanShiftPass<'_>,
    ) -> Result<(), E> {
        match self {
            Some(value) => value.shift_spans(map, pass),
            None => Ok(()),
        }
    }
}

impl<T: SpanShift> SpanShift for Vec<T> {
    fn shift_spans<E>(
        &mut self,
        map: &mut impl FnMut(Span) -> Result<Span, E>,
        pass: SpanShiftPass<'_>,
    ) -> Result<(), E> {
        self.iter_mut()
            .try_for_each(|value| value.shift_spans(map, pass))
    }
}

impl<T: SpanShift, const N: usize> SpanShift for smallvec::SmallVec<[T; N]> {
    fn shift_spans<E>(
        &mut self,
        map: &mut impl FnMut(Span) -> Result<Span, E>,
        pass: SpanShiftPass<'_>,
    ) -> Result<(), E> {
        self.iter_mut()
            .try_for_each(|value| value.shift_spans(map, pass))
    }
}

impl<T: SpanShift> SpanShift for Box<T> {
    fn shift_spans<E>(
        &mut self,
        map: &mut impl FnMut(Span) -> Result<Span, E>,
        pass: SpanShiftPass<'_>,
    ) -> Result<(), E> {
        (**self).shift_spans(map, pass)
    }
}

impl<K: Eq + std::hash::Hash, V: SpanShift> SpanShift for indexmap::IndexMap<K, V> {
    fn shift_spans<E>(
        &mut self,
        map: &mut impl FnMut(Span) -> Result<Span, E>,
        pass: SpanShiftPass<'_>,
    ) -> Result<(), E> {
        self.values_mut()
            .try_for_each(|value| value.shift_spans(map, pass))
    }
}

/// Translate document coordinates without cloning independently owned snippets.
/// Failure is a tool failure, never evidence that the CHAT input is invalid.
pub(super) fn translate_diagnostic<E: std::fmt::Display>(
    error: ParseError,
    map: &mut impl FnMut(Span) -> Result<Span, E>,
) -> ParseError {
    let translated = error
        .location
        .rebased(|span| span)
        .try_map_spans(map)
        .and_then(|location| {
            error
                .labels
                .try_map_spans(map)
                .map(|labels| (location, labels))
        });
    match translated {
        Ok((location, labels)) => ParseError {
            location,
            labels,
            ..error
        },
        Err(failure) => {
            let mut rejected = ParseError::at_location(
                crate::ErrorCode::InternalError,
                DiagnosticLocation::Unlocated,
                format!(
                    "Cannot translate diagnostic {} ({:?}): {failure}",
                    error.code, error.message
                ),
            );
            rejected.context = error.context;
            rejected
        }
    }
}
