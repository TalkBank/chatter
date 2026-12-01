//! Admit exactly one member without collecting the surrounding sequence.

/// Cardinality admission shared by all single-item fragment projections.
pub(super) struct SingleItem<T>(T);

pub(super) enum ItemCardinalityError {
    Empty,
    Multiple,
}

impl<T> SingleItem<T> {
    pub(super) fn admit(items: impl IntoIterator<Item = T>) -> Result<Self, ItemCardinalityError> {
        let mut items = items.into_iter();
        let Some(item) = items.next() else {
            return Err(ItemCardinalityError::Empty);
        };
        match items.next() {
            None => Ok(Self(item)),
            Some(_) => Err(ItemCardinalityError::Multiple),
        }
    }
    pub(super) fn into_inner(self) -> T {
        self.0
    }
}
