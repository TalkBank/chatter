//! An utterance's alignments exist only as the completed computation of its
//! own tiers. Model JSON carries them as presentation and they are never read
//! back: import recomputes them.

use crate::model::AlignmentSet;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use talkbank_derive::SpanShift;

// Every aligned utterance holds `Computed`; `Uncomputed` is the transient
// state before alignment, so boxing the set would add an allocation per
// utterance to spare a state that does not last.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, Default, PartialEq, SpanShift)]
pub(super) enum AlignmentMetadata {
    #[default]
    Uncomputed,
    Computed(AlignmentSet),
}
impl AlignmentMetadata {
    pub(super) const fn is_uncomputed(&self) -> bool {
        matches!(self, Self::Uncomputed)
    }
    /// Read the wire's `alignments`, which must still have the published
    /// shape, and keep nothing of it: alignments are recomputed from the
    /// tiers by the validation that follows every import.
    pub(super) fn discard_imported<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Self, D::Error> {
        Option::<AlignmentSet>::deserialize(deserializer)?;
        Ok(Self::Uncomputed)
    }
    pub(super) const fn get(&self) -> Option<&AlignmentSet> {
        match self {
            Self::Uncomputed => None,
            Self::Computed(value) => Some(value),
        }
    }
}
impl Serialize for AlignmentMetadata {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.get().serialize(serializer)
    }
}
