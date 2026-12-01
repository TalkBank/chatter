//! Alignment metadata for tracking tier-to-tier correspondences.
//!
//! This module provides the [`AlignmentSet`] structure which stores pre-computed
//! alignment information between dependent tiers and their source content, plus
//! the alignable units used to derive those mappings.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier>
//! - <https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier>

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::borrow::Cow;
use talkbank_derive::SpanShift;

/// An ordinal index in one tier's alignment inventory.
///
/// The inventory records position membership. Source locations belong to
/// the tier items selected by those positions.
///
/// Reference: <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[talkbank_derive::chat_model(infrastructure)]
pub struct AlignmentUnit {
    /// Index in the alignment sequence (0-indexed).
    pub index: usize,
}

/// The ordered unit values in a single alignment domain.
///
/// Native alignment keeps one count. Explicit wire rows retain their actual
/// order and indices, including repeats.
#[derive(Clone, Debug)]
#[talkbank_derive::chat_model(infrastructure)]
pub struct AlignmentUnitSequence(UnitRows);

#[derive(Clone, Debug)]
enum UnitRows {
    Indexed(usize),
    Observed(Box<[AlignmentUnit]>),
}

impl AlignmentUnitSequence {
    pub(crate) const fn indexed(count: usize) -> Self {
        Self(UnitRows::Indexed(count))
    }

    /// The number of units the sequence exposes.
    #[must_use]
    pub const fn len(&self) -> usize {
        match &self.0 {
            UnitRows::Indexed(count) => *count,
            UnitRows::Observed(rows) => rows.len(),
        }
    }

    /// Whether the sequence contains no units.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Visit units in native ordinal or explicit wire order. Native
    /// positions are materialized individually as the consumer reads them.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = AlignmentUnit> + DoubleEndedIterator + '_ {
        (0..self.len()).map(|position| match &self.0 {
            UnitRows::Indexed(_) => AlignmentUnit { index: position },
            UnitRows::Observed(rows) => rows[position],
        })
    }
}

impl Default for AlignmentUnitSequence {
    fn default() -> Self {
        Self::indexed(0)
    }
}

impl PartialEq for AlignmentUnitSequence {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (UnitRows::Indexed(left), UnitRows::Indexed(right)) => left == right,
            (UnitRows::Indexed(_), UnitRows::Observed(_))
            | (UnitRows::Observed(_), UnitRows::Indexed(_))
            | (UnitRows::Observed(_), UnitRows::Observed(_)) => self.iter().eq(other.iter()),
        }
    }
}

impl Eq for AlignmentUnitSequence {}

impl Serialize for AlignmentUnitSequence {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.iter())
    }
}

impl<'de> Deserialize<'de> for AlignmentUnitSequence {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct UnitSequenceVisitor;

        impl<'de> serde::de::Visitor<'de> for UnitSequenceVisitor {
            type Value = AlignmentUnitSequence;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("an array of alignment unit indices")
            }

            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut input: A,
            ) -> Result<Self::Value, A::Error> {
                let mut count = 0;
                while let Some(row) = input.next_element::<AlignmentUnit>()? {
                    if row.index != count {
                        // Only a non-ordinal row needs owned storage. Retain
                        // the preceding implicit prefix and every observed row.
                        let mut rows: Vec<_> =
                            (0..count).map(|index| AlignmentUnit { index }).collect();
                        rows.push(row);
                        while let Some(row) = input.next_element()? {
                            rows.push(row);
                        }
                        return Ok(AlignmentUnitSequence(UnitRows::Observed(
                            rows.into_boxed_slice(),
                        )));
                    }
                    count += 1;
                }
                Ok(AlignmentUnitSequence::indexed(count))
            }
        }

        deserializer.deserialize_seq(UnitSequenceVisitor)
    }
}

impl JsonSchema for AlignmentUnitSequence {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        Vec::<AlignmentUnit>::schema_name()
    }

    fn schema_id() -> Cow<'static, str> {
        Vec::<AlignmentUnit>::schema_id()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        Vec::<AlignmentUnit>::json_schema(generator)
    }
}

impl crate::SpanShift for AlignmentUnitSequence {
    fn try_map_spans<E>(
        self,
        _map: &mut impl FnMut(crate::Span) -> Result<crate::Span, E>,
    ) -> Result<Self, E> {
        Ok(self)
    }
}

/// Alignable units for each tier/domain pair.
///
/// References:
/// - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
/// - <https://talkbank.org/0info/manuals/CHAT.html#Word_Tier>
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SpanShift, Default)]
#[talkbank_derive::chat_model(infrastructure)]
pub struct AlignmentUnits {
    /// Main-tier units for %mor alignment.
    #[serde(skip_serializing_if = "AlignmentUnitSequence::is_empty", default)]
    pub main_mor: AlignmentUnitSequence,

    /// Main-tier units for %pho/%mod alignment.
    #[serde(skip_serializing_if = "AlignmentUnitSequence::is_empty", default)]
    pub main_pho: AlignmentUnitSequence,

    /// Main-tier units for %sin alignment.
    #[serde(skip_serializing_if = "AlignmentUnitSequence::is_empty", default)]
    pub main_sin: AlignmentUnitSequence,

    /// Main-tier units for %wor alignment.
    #[serde(skip_serializing_if = "AlignmentUnitSequence::is_empty", default)]
    pub main_wor: AlignmentUnitSequence,

    /// %mor tier items.
    #[serde(skip_serializing_if = "AlignmentUnitSequence::is_empty", default)]
    pub mor: AlignmentUnitSequence,

    /// %mor chunk units (for %gra alignment).
    #[serde(skip_serializing_if = "AlignmentUnitSequence::is_empty", default)]
    pub mor_chunks: AlignmentUnitSequence,

    /// %gra relations.
    #[serde(skip_serializing_if = "AlignmentUnitSequence::is_empty", default)]
    pub gra: AlignmentUnitSequence,

    /// %pho items.
    #[serde(skip_serializing_if = "AlignmentUnitSequence::is_empty", default)]
    pub pho: AlignmentUnitSequence,

    /// %wor items (alignable content only).
    #[serde(skip_serializing_if = "AlignmentUnitSequence::is_empty", default)]
    pub wor: AlignmentUnitSequence,

    /// %mod items.
    #[serde(skip_serializing_if = "AlignmentUnitSequence::is_empty", default)]
    pub mod_: AlignmentUnitSequence,

    /// %sin items.
    #[serde(skip_serializing_if = "AlignmentUnitSequence::is_empty", default)]
    pub sin: AlignmentUnitSequence,

    /// %modsyl words.
    #[serde(skip_serializing_if = "AlignmentUnitSequence::is_empty", default)]
    pub modsyl: AlignmentUnitSequence,

    /// %phosyl words.
    #[serde(skip_serializing_if = "AlignmentUnitSequence::is_empty", default)]
    pub phosyl: AlignmentUnitSequence,

    /// %phoaln words.
    #[serde(skip_serializing_if = "AlignmentUnitSequence::is_empty", default)]
    pub phoaln: AlignmentUnitSequence,
}

// Alignment metadata is embedded in every utterance. The fourteen inventories
// keep at most two machine words each on the supported 64-bit targets.
#[cfg(target_pointer_width = "64")]
const _: () = assert!(std::mem::size_of::<AlignmentUnits>() <= 28 * std::mem::size_of::<usize>());

/// Alignment metadata for an utterance's dependent tiers.
///
/// References:
/// - <https://talkbank.org/0info/manuals/CHAT.html#DependentTiers>
/// - <https://talkbank.org/0info/manuals/CHAT.html#Morphological_Tier>
/// - <https://talkbank.org/0info/manuals/CHAT.html#GrammaticalRelations_Tier>
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, SpanShift)]
#[talkbank_derive::chat_model(infrastructure)]
pub struct AlignmentSet {
    /// Alignable unit lists for each tier/domain.
    pub units: AlignmentUnits,

    /// Main → %mor alignment (if %mor tier present).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mor: Option<crate::alignment::MorAlignment>,

    /// %mor → %gra alignment (if both tiers present).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gra: Option<crate::alignment::GraAlignment>,

    /// Main → %pho alignment (if %pho tier present).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pho: Option<crate::alignment::PhoAlignment>,

    /// `%wor` timing sidecar (if `%wor` tier present).
    ///
    /// [`WorTimingSidecar`](crate::alignment::WorTimingSidecar) records
    /// positional placement or its refusal. A count difference or an
    /// unplaced supplied `xxx` remains independent of CHAT validity.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wor_timings: Option<crate::alignment::WorTimingSidecar>,

    /// Main → %mod alignment (if %mod tier present). Its targets are
    /// positions in the `%mod` tier's own index space.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mod_: Option<crate::alignment::ModAlignment>,

    /// Main → %sin alignment (if %sin tier present).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sin: Option<crate::alignment::SinAlignment>,

    /// Outcomes of the Phon companion relationships (`%modsyl`, `%phosyl`,
    /// `%phoaln`). On the wire its fields sit directly in this object, each
    /// omitted when the utterance has no such companion tier.
    #[serde(flatten)]
    pub phon: crate::alignment::PhonAlignmentOutcomes,
}

impl AlignmentSet {
    /// Check if all tier alignments are error-free.
    ///
    /// `%wor` is intentionally absent from this computation: it is modeled as
    /// a timing sidecar ([`WorTimingSidecar`](crate::alignment::WorTimingSidecar))
    /// rather than a `TierAlignmentResult`, so it has no error stream to check.
    /// The `Drifted` variant is a data state, not a validation failure.
    #[must_use]
    pub fn is_error_free(&self) -> bool {
        let mor_ok = self
            .mor
            .as_ref()
            .is_none_or(crate::MorAlignment::is_error_free);
        let gra_ok = self
            .gra
            .as_ref()
            .is_none_or(crate::GraAlignment::is_error_free);
        let pho_ok = self
            .pho
            .as_ref()
            .is_none_or(crate::PhonologyAlignment::is_error_free);
        let mod_ok = self
            .mod_
            .as_ref()
            .is_none_or(crate::PhonologyAlignment::is_error_free);
        let sin_ok = self
            .sin
            .as_ref()
            .is_none_or(crate::SinAlignment::is_error_free);
        // A refused or blocked Phon relationship is not error-free; only an
        // absent one or a complete binding is.
        mor_ok && gra_ok && pho_ok && mod_ok && sin_ok && self.phon.is_error_free()
    }

    /// Collect the alignment diagnostics that only this cache can report:
    /// those of the main-tier alignments and of `%mor` to `%gra`.
    ///
    /// The Phon relationships contribute nothing here. Every Phon diagnostic,
    /// the count rules 1.4 and 2.5 and the skipped-alignment warning
    /// included, is a finding of the Phon admission that
    /// `Utterance::validate` runs, so validation states it whether or not
    /// alignments were computed, never twice, and never from a cache that an
    /// edit has made stale.
    ///
    /// `%wor` is absent from this collection for the same reason as
    /// [`is_error_free`](Self::is_error_free): it is a timing sidecar with
    /// no error stream. A placement refusal is reported structurally in its
    /// [`WorTimingSidecar`](crate::alignment::WorTimingSidecar).
    pub fn errors(&self) -> impl Iterator<Item = &crate::ParseError> {
        self.mor
            .iter()
            .flat_map(|value| value.errors().iter())
            .chain(self.gra.iter().flat_map(|value| value.errors().iter()))
            .chain(self.pho.iter().flat_map(|value| value.errors().iter()))
            .chain(self.mod_.iter().flat_map(|value| value.errors().iter()))
            .chain(self.sin.iter().flat_map(|value| value.errors().iter()))
    }
}

#[cfg(test)]
mod wire_tests {
    use super::*;

    /// Guards: Alignment inventories keep explicit wire order and repeated indices.
    /// Kind: wire
    /// Not a type: Computed sequences guarantee native ordinals. JSON supplies its
    ///   own order and indices and must retain them through decode and serialization.
    /// State: The exact native and explicit sequences are local to this test.
    /// Concurrency: The values and Serde operations are independent.
    #[test]
    fn explicit_alignment_units_preserve_order_and_duplicates() -> Result<(), serde_json::Error> {
        let canonical = serde_json::json!([{"index": 0}, {"index": 1}, {"index": 2}]);
        let explicit = serde_json::json!([{"index": 0}, {"index": 2}, {"index": 1}, {"index": 2}]);
        let indexed = AlignmentUnitSequence::indexed(3);
        let admitted = serde_json::from_value::<AlignmentUnitSequence>(canonical.clone())?;
        let observed = serde_json::from_value::<AlignmentUnitSequence>(explicit.clone())?;

        assert_eq!(indexed, admitted);
        assert_ne!(indexed, observed);
        assert_eq!(serde_json::to_value(indexed)?, canonical);
        assert_eq!(serde_json::to_value(observed)?, explicit);
        Ok(())
    }
}
