//! An ordered collection that always holds at least one element.
//!
//! A `Vec<T>` field whose owner "never" builds it empty leaves every reader to
//! check again, and leaves deserialization free to build the empty one. This
//! type moves the emptiness decision to the single place a collection is
//! made: there is no way to hold a [`NonEmptyVec`] with nothing in it, so no
//! consumer asks.

use std::borrow::Cow;
use std::ops::Deref;

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::model::SemanticEq;
use crate::{Span, SpanShift};

/// The refusal of an empty collection where at least one element is required.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("at least one element is required")]
#[talkbank_derive::chat_model(infrastructure)]
pub struct EmptyCollection;

/// A vector with at least one element.
///
/// Read it as a slice: it dereferences to `[T]`, so `iter`, `len` and
/// indexing work unchanged. `first` and `last` are total here and return the
/// element, not an `Option`; `rest` is every element after the first.
/// Nothing it offers can leave it empty. JSON is a plain array; an empty
/// array is refused on input and the schema says `minItems: 1`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[talkbank_derive::chat_model(infrastructure)]
pub struct NonEmptyVec<T>(Vec<T>);

impl<T> NonEmptyVec<T> {
    /// Build from the first element and whatever follows it. The first
    /// element is a separate argument, so this cannot produce an empty value.
    pub fn new(first: T, rest: impl IntoIterator<Item = T>) -> Self {
        let rest = rest.into_iter();
        let mut items = Vec::with_capacity(rest.size_hint().0 + 1);
        items.push(first);
        items.extend(rest);
        Self(items)
    }

    /// Build from a first element with an allocation-capacity hint. The first
    /// element establishes nonemptiness even when the requested capacity is zero.
    pub(crate) fn with_capacity(first: T, capacity: usize) -> Self {
        let mut items = Vec::with_capacity(capacity);
        items.push(first);
        Self(items)
    }

    /// Consume an existing prefix and append the element that guarantees
    /// nonemptiness. Reuses the prefix's allocation when it has room.
    pub(crate) fn with_last(mut prefix: Vec<T>, last: T) -> Self {
        prefix.push(last);
        Self(prefix)
    }

    /// Move this nonempty sequence after an existing prefix.
    pub(crate) fn append_to(self, mut prefix: Vec<T>) -> Self {
        prefix.extend(self.0);
        Self(prefix)
    }

    /// The stored length already has a nonzero proof.
    pub(crate) const fn nonzero_len(&self) -> std::num::NonZeroUsize {
        std::num::NonZeroUsize::MIN.saturating_add(self.0.len() - 1)
    }

    /// Append an element while retaining the collection's nonempty proof.
    pub fn push(&mut self, item: T) {
        self.0.push(item);
    }

    /// The collection rebuilt in order, each element after the first folded
    /// against the last one kept: `step(last, next)` may edit `last` in
    /// place, and returns the element to keep after it, if any. The first
    /// element is always kept and nothing kept is removed, so the result is
    /// nonempty by construction. One pass, one allocation.
    pub(crate) fn coalesce(self, mut step: impl FnMut(&mut T, T) -> Option<T>) -> Self {
        let mut kept = Vec::with_capacity(self.0.len());
        for item in self.0 {
            let after = match kept.last_mut() {
                // Only the first element finds nothing kept.
                None => Some(item),
                Some(last) => step(last, item),
            };
            kept.extend(after);
        }
        Self(kept)
    }

    /// The only element, or the collection back when it holds more than one.
    /// Total, and moves nothing: a one-element vector converts to an array.
    pub(crate) fn into_single(self) -> Result<T, Self> {
        match <[T; 1]>::try_from(self.0) {
            Ok([only]) => Ok(only),
            Err(items) => Err(Self(items)),
        }
    }

    /// Replace the collection with `rewrite` of it, in place. The rewrite
    /// receives and returns a nonempty collection, so this one is never
    /// observed empty.
    pub(crate) fn rewrite(&mut self, rewrite: impl FnOnce(Self) -> Self) {
        let taken = Self(std::mem::take(&mut self.0));
        *self = rewrite(taken);
    }

    /// The collection with `map` applied to each element by reference:
    /// nonempty, since this one is.
    pub fn map_ref<U>(&self, map: impl FnMut(&T) -> U) -> NonEmptyVec<U> {
        NonEmptyVec(self.0.iter().map(map).collect())
    }

    /// The collection with `map` applied to each element: nonempty, since
    /// this one is.
    pub fn map<U>(self, map: impl FnMut(T) -> U) -> NonEmptyVec<U> {
        NonEmptyVec(self.0.into_iter().map(map).collect())
    }

    /// Transform every existing member while preserving nonemptiness on success.
    pub fn try_map<U, E>(self, map: impl FnMut(T) -> Result<U, E>) -> Result<NonEmptyVec<U>, E> {
        self.0
            .into_iter()
            .map(map)
            .collect::<Result<Vec<_>, E>>()
            .map(NonEmptyVec)
    }

    /// Transform each member with its original zero-based position.
    pub(crate) fn try_map_indexed<U, E>(
        self,
        mut map: impl FnMut(usize, T) -> Result<U, E>,
    ) -> Result<NonEmptyVec<U>, E> {
        self.0
            .into_iter()
            .enumerate()
            .map(|(index, item)| map(index, item))
            .collect::<Result<Vec<_>, E>>()
            .map(NonEmptyVec)
    }

    /// Build from the first element and a fallible rest, in one allocation.
    /// The first error ends the construction and is returned.
    pub fn try_new<E>(first: T, rest: impl IntoIterator<Item = Result<T, E>>) -> Result<Self, E> {
        let rest = rest.into_iter();
        let mut items = Vec::with_capacity(rest.size_hint().0 + 1);
        items.push(first);
        for item in rest {
            items.push(item?);
        }
        Ok(Self(items))
    }

    /// The first element. Total: there always is one, so this returns the
    /// element itself where a slice returns an `Option`.
    #[must_use]
    pub fn first(&self) -> &T {
        // In bounds by construction: every constructor stores at least one
        // element and nothing removes one.
        &self.0[0]
    }

    /// Every element after the first: empty when there is only one.
    #[must_use]
    pub fn rest(&self) -> &[T] {
        // In bounds by construction, as in `first`: the length is at least one.
        &self.0[1..]
    }

    /// The last element. Total, for the same reason as [`Self::first`].
    #[must_use]
    pub fn last(&self) -> &T {
        &self.0[self.0.len() - 1]
    }

    /// The last element, for editing without changing the length. Total,
    /// for the same reason as [`Self::first`].
    pub fn last_mut(&mut self) -> &mut T {
        let last = self.0.len() - 1;
        &mut self.0[last]
    }

    /// The elements, in order.
    #[must_use]
    pub fn as_slice(&self) -> &[T] {
        &self.0
    }

    /// The elements, for editing in place. The length cannot change.
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        &mut self.0
    }

    /// Give up the proof and return the plain vector.
    #[must_use]
    pub fn into_vec(self) -> Vec<T> {
        self.0
    }
}

impl<T> TryFrom<Vec<T>> for NonEmptyVec<T> {
    type Error = EmptyCollection;

    fn try_from(items: Vec<T>) -> Result<Self, Self::Error> {
        if items.is_empty() {
            Err(EmptyCollection)
        } else {
            Ok(Self(items))
        }
    }
}

impl<T> Deref for NonEmptyVec<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        &self.0
    }
}

impl<'a, T> IntoIterator for &'a NonEmptyVec<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<T> IntoIterator for NonEmptyVec<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<T: Serialize> Serialize for NonEmptyVec<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for NonEmptyVec<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::try_from(Vec::<T>::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

impl<T: JsonSchema> JsonSchema for NonEmptyVec<T> {
    // An array with a length bound, written where it is used: the bound is a
    // property of the field, and a named definition per element type would
    // only add indirection.
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        format!("NonEmptyArray_of_{}", T::schema_name()).into()
    }

    fn schema_id() -> Cow<'static, str> {
        format!("talkbank_model::NonEmptyVec<{}>", T::schema_id()).into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "array",
            "items": generator.subschema_for::<T>(),
            "minItems": 1
        })
    }
}

impl<T: SemanticEq> SemanticEq for NonEmptyVec<T> {
    fn semantic_eq(&self, other: &Self) -> bool {
        self.0.semantic_eq(&other.0)
    }
}

impl<T: SpanShift> SpanShift for NonEmptyVec<T> {
    // Shifting spans in place keeps every element, so the length is unchanged.
    fn shift_spans<E>(
        &mut self,
        map: &mut impl FnMut(Span) -> Result<Span, E>,
        pass: crate::SpanShiftPass<'_>,
    ) -> Result<(), E> {
        self.0.shift_spans(map, pass)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guards: Constructors retain element order, propagate fallible remainder errors and refuse
    ///   empty vectors.
    /// Kind: boundary
    /// Not a type: `NonEmptyVec` privately owns a first element and exposes length-preserving
    ///   mutation only. The structural first-element API prevents empty construction, while
    ///   incoming Vec values and fallible iterators still need admission.
    /// State: none
    /// Concurrency: none
    #[test]
    fn construction_requires_a_first_element() -> Result<(), Box<dyn std::error::Error>> {
        let one = NonEmptyVec::new(1, []);
        assert_eq!(one.as_slice(), [1]);
        let several = NonEmptyVec::new(1, [2, 3]);
        assert_eq!(several.len(), 3);
        assert_eq!(several.first(), &1);
        assert_eq!(several.last(), &3);
        assert_eq!(one.first(), one.last());
        assert_eq!(NonEmptyVec::try_new(1, [Ok::<_, &str>(2), Ok(3)])?, several);
        assert_eq!(NonEmptyVec::try_new(1, [Ok(2), Err("no")]), Err("no"));
        assert_eq!(NonEmptyVec::try_from(vec![4, 5])?.into_vec(), [4, 5]);
        assert_eq!(
            NonEmptyVec::<u8>::try_from(Vec::new()),
            Err(EmptyCollection)
        );
        Ok(())
    }

    /// Guards: Nonempty collections use plain JSON arrays and reject an external empty array.
    /// Kind: wire
    /// Not a type: `NonEmptyVec` privately owns a first element and exposes length-preserving
    ///   mutation only. The private length proof cannot constrain raw arrays before
    ///   deserialization.
    /// State: none
    /// Concurrency: none
    #[test]
    fn json_is_a_plain_array_and_an_empty_array_is_refused()
    -> Result<(), Box<dyn std::error::Error>> {
        let items = NonEmptyVec::new(1, [2]);
        let json = serde_json::to_value(&items)?;
        assert_eq!(json, serde_json::json!([1, 2]));
        assert_eq!(serde_json::from_value::<NonEmptyVec<u8>>(json)?, items);
        assert!(serde_json::from_str::<NonEmptyVec<u8>>("[]").is_err());
        Ok(())
    }

    /// Guards: The collection schema states array type and minItems one.
    /// Kind: wire
    /// Not a type: `NonEmptyVec` privately owns a first element and exposes length-preserving
    ///   mutation only. The compiler does not establish emitted JSON-schema keywords or numeric
    ///   bounds.
    /// State: none
    /// Concurrency: none
    #[test]
    fn the_schema_states_the_length_bound() {
        let schema = schemars::schema_for!(NonEmptyVec<u8>);
        assert_eq!(schema.get("type"), Some(&serde_json::json!("array")));
        assert_eq!(schema.get("minItems"), Some(&serde_json::json!(1)));
    }
}
