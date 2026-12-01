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
pub trait SpanShift {
    /// Consume a value and translate each document span through a checked map.
    /// Failure exposes no partially translated value. Independently owned
    /// diagnostic snippets and fields marked `span_shift(skip)` stay unchanged.
    fn try_map_spans<E>(self, map: &mut impl FnMut(Span) -> Result<Span, E>) -> Result<Self, E>
    where
        Self: Sized;
}

impl SpanShift for Span {
    fn try_map_spans<E>(self, map: &mut impl FnMut(Self) -> Result<Self, E>) -> Result<Self, E> {
        map(self)
    }
}

impl SpanShift for Location {
    fn try_map_spans<E>(self, map: &mut impl FnMut(Span) -> Result<Span, E>) -> Result<Self, E> {
        match self {
            Self::Located(span) => map(span).map(Self::Located),
            Self::Unlocated => Ok(Self::Unlocated),
        }
    }
}

impl SpanShift for ErrorLabel {
    fn try_map_spans<E>(self, map: &mut impl FnMut(Span) -> Result<Span, E>) -> Result<Self, E> {
        Ok(Self {
            span: map(self.span)?,
            ..self
        })
    }
}

impl SpanShift for DiagnosticLocation {
    fn try_map_spans<E>(self, map: &mut impl FnMut(Span) -> Result<Span, E>) -> Result<Self, E> {
        match self {
            Self::Known { span, position } => {
                let mapped = map(span)?;
                Ok(Self::Known {
                    span: mapped,
                    position: if mapped == span { position } else { None },
                })
            }
            Self::Unlocated => Ok(Self::Unlocated),
        }
    }
}

impl SpanShift for ParseError {
    fn try_map_spans<E>(self, map: &mut impl FnMut(Span) -> Result<Span, E>) -> Result<Self, E> {
        Ok(Self {
            location: self.location.try_map_spans(map)?,
            labels: self.labels.try_map_spans(map)?,
            ..self
        })
    }
}

impl SpanShift for String {
    fn try_map_spans<E>(self, map: &mut impl FnMut(Span) -> Result<Span, E>) -> Result<Self, E> {
        let _ = map;
        Ok(self)
    }
}

impl SpanShift for std::sync::Arc<str> {
    fn try_map_spans<E>(self, map: &mut impl FnMut(Span) -> Result<Span, E>) -> Result<Self, E> {
        let _ = map;
        Ok(self)
    }
}

impl SpanShift for smol_str::SmolStr {
    fn try_map_spans<E>(self, map: &mut impl FnMut(Span) -> Result<Span, E>) -> Result<Self, E> {
        let _ = map;
        Ok(self)
    }
}

impl SpanShift for bool {
    fn try_map_spans<E>(self, map: &mut impl FnMut(Span) -> Result<Span, E>) -> Result<Self, E> {
        let _ = map;
        Ok(self)
    }
}

impl SpanShift for u8 {
    fn try_map_spans<E>(self, map: &mut impl FnMut(Span) -> Result<Span, E>) -> Result<Self, E> {
        let _ = map;
        Ok(self)
    }
}

impl SpanShift for u32 {
    fn try_map_spans<E>(self, map: &mut impl FnMut(Span) -> Result<Span, E>) -> Result<Self, E> {
        let _ = map;
        Ok(self)
    }
}

impl SpanShift for u64 {
    fn try_map_spans<E>(self, map: &mut impl FnMut(Span) -> Result<Span, E>) -> Result<Self, E> {
        let _ = map;
        Ok(self)
    }
}

impl SpanShift for std::num::NonZeroUsize {
    fn try_map_spans<E>(self, map: &mut impl FnMut(Span) -> Result<Span, E>) -> Result<Self, E> {
        let _ = map;
        Ok(self)
    }
}

impl SpanShift for usize {
    fn try_map_spans<E>(self, map: &mut impl FnMut(Span) -> Result<Span, E>) -> Result<Self, E> {
        let _ = map;
        Ok(self)
    }
}

impl SpanShift for i32 {
    fn try_map_spans<E>(self, map: &mut impl FnMut(Span) -> Result<Span, E>) -> Result<Self, E> {
        let _ = map;
        Ok(self)
    }
}

impl SpanShift for i64 {
    fn try_map_spans<E>(self, map: &mut impl FnMut(Span) -> Result<Span, E>) -> Result<Self, E> {
        let _ = map;
        Ok(self)
    }
}

impl<T: SpanShift> SpanShift for Option<T> {
    fn try_map_spans<E>(self, map: &mut impl FnMut(Span) -> Result<Span, E>) -> Result<Self, E> {
        self.map(|value| value.try_map_spans(map)).transpose()
    }
}

impl<T: SpanShift> SpanShift for Vec<T> {
    fn try_map_spans<E>(self, map: &mut impl FnMut(Span) -> Result<Span, E>) -> Result<Self, E> {
        self.into_iter()
            .map(|value| value.try_map_spans(map))
            .collect()
    }
}

impl<T: SpanShift, const N: usize> SpanShift for smallvec::SmallVec<[T; N]> {
    fn try_map_spans<E>(self, map: &mut impl FnMut(Span) -> Result<Span, E>) -> Result<Self, E> {
        self.into_iter()
            .map(|value| value.try_map_spans(map))
            .collect()
    }
}

impl<T: SpanShift> SpanShift for Box<T> {
    fn try_map_spans<E>(self, map: &mut impl FnMut(Span) -> Result<Span, E>) -> Result<Self, E> {
        (*self).try_map_spans(map).map(Self::new)
    }
}

impl<K: Eq + std::hash::Hash, V: SpanShift> SpanShift for indexmap::IndexMap<K, V> {
    fn try_map_spans<E>(self, map: &mut impl FnMut(Span) -> Result<Span, E>) -> Result<Self, E> {
        self.into_iter()
            .map(|(key, value)| value.try_map_spans(map).map(|mapped| (key, mapped)))
            .collect()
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
