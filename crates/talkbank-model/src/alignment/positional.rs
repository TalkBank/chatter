//! Immutable domain-indexed positional correspondence and carried populations.

use super::{AlignmentPair, MainWordIndex, TierAlignmentResult};
use serde::de::{SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{fmt, marker::PhantomData};
use talkbank_derive::SpanShift;

#[derive(Clone, Copy, Debug)]
pub(super) struct SourceCount<I>(usize, PhantomData<fn() -> I>);
#[derive(Clone, Copy, Debug)]
pub(super) struct TargetCount<I>(usize, PhantomData<fn() -> I>);
impl<I> SourceCount<I> {
    pub(super) fn new(count: usize) -> Self {
        Self(count, PhantomData)
    }
    pub(super) const fn get(self) -> usize {
        self.0
    }
}
impl<I> TargetCount<I> {
    pub(super) fn new(count: usize) -> Self {
        Self(count, PhantomData)
    }
    pub(super) const fn get(self) -> usize {
        self.0
    }
}

/// Populated sides of one domain's retained correspondence.
/// Native computation and explicit wire observation retain their own provenance.
#[derive(Clone, Copy, Debug)]
pub(super) struct PositionalCardinality<I> {
    source: SourceCount<I>,
    target: TargetCount<I>,
}
impl<I: Copy> PositionalCardinality<I> {
    /// Number of populated main-tier positions in the retained rows.
    pub(super) const fn main_positions(self) -> usize {
        self.source.get()
    }
    /// Number of populated dependent-tier items in the retained rows.
    pub(super) const fn tier_items(self) -> usize {
        self.target.get()
    }
    fn len(self) -> usize {
        self.main_positions().max(self.tier_items())
    }
    fn common(self) -> usize {
        self.main_positions().min(self.tier_items())
    }
}

/// Only actual producers and wire admission construct these correspondences.
#[derive(Clone, Debug, SpanShift)]
pub(super) enum Correspondence<I> {
    Computed(#[span_shift(skip)] PositionalCardinality<I>),
    ImportedPositional(#[span_shift(skip)] PositionalCardinality<I>),
    Explicit(Box<ObservedRows<I>>),
    Blocked,
}
#[derive(Clone, Debug, SpanShift)]
pub(super) struct ObservedRows<I> {
    pairs: Vec<AlignmentPair<MainWordIndex, I>>,
    #[span_shift(skip)]
    counts: PositionalCardinality<I>,
}
impl<I: Copy + From<usize> + Into<usize> + PartialEq> Correspondence<I> {
    pub(super) const fn computed(source: SourceCount<I>, target: TargetCount<I>) -> Self {
        Self::Computed(PositionalCardinality { source, target })
    }
    pub(super) fn cardinality(&self) -> PositionalCardinality<I> {
        match self {
            Self::Computed(counts) | Self::ImportedPositional(counts) => *counts,
            Self::Explicit(rows) => rows.counts,
            Self::Blocked => PositionalCardinality {
                source: SourceCount::new(0),
                target: TargetCount::new(0),
            },
        }
    }
    pub(super) fn pairs(
        &self,
    ) -> impl ExactSizeIterator<Item = AlignmentPair<MainWordIndex, I>> + '_ {
        super::row_cursor::RowCursor::new(self)
    }

    pub(super) fn pair_at(&self, index: usize) -> Option<AlignmentPair<MainWordIndex, I>> {
        match self {
            Self::Computed(counts) | Self::ImportedPositional(counts) => (index < counts.len())
                .then(|| {
                    AlignmentPair::new(
                        (index < counts.main_positions()).then(|| MainWordIndex::new(index)),
                        (index < counts.tier_items()).then(|| I::from(index)),
                    )
                }),
            Self::Explicit(rows) => rows.pairs.get(index).cloned(),
            Self::Blocked => None,
        }
    }
    pub(super) fn source_for_target(&self, target: I) -> Option<MainWordIndex> {
        match self {
            Self::Computed(counts) | Self::ImportedPositional(counts) => {
                let index = target.into();
                (index < counts.common()).then(|| MainWordIndex::new(index))
            }
            Self::Explicit(rows) => {
                rows.pairs
                    .iter()
                    .find(|pair| pair.target_index == Some(target))?
                    .source_index
            }
            Self::Blocked => None,
        }
    }
    pub(super) fn target_for_source(&self, source: MainWordIndex) -> Option<I> {
        match self {
            Self::Computed(counts) | Self::ImportedPositional(counts) => {
                let index = source.as_usize();
                (index < counts.common()).then(|| I::from(index))
            }
            Self::Explicit(rows) => {
                rows.pairs
                    .iter()
                    .find(|pair| pair.source_index == Some(source))?
                    .target_index
            }
            Self::Blocked => None,
        }
    }
}
impl<I: Copy + From<usize> + Into<usize> + PartialEq> super::row_cursor::RowSource
    for Correspondence<I>
{
    type Pair = AlignmentPair<MainWordIndex, I>;
    fn row_count(&self) -> usize {
        match self {
            Self::Computed(counts) | Self::ImportedPositional(counts) => counts.len(),
            Self::Explicit(rows) => rows.pairs.len(),
            Self::Blocked => 0,
        }
    }
    fn row_at(&self, ordinal: usize) -> Option<Self::Pair> {
        self.pair_at(ordinal)
    }
}
impl<I: Serialize + Copy + From<usize> + Into<usize> + PartialEq> Serialize for Correspondence<I> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.pairs())
    }
}
/// Canonical imported rows form two populated prefixes with at least one
/// side present per row. Until the first exception, ordinal counts retain
/// every row without retaining the individual index values.
struct ImportedPrefix<I>(PositionalCardinality<I>);

struct FirstExplicitRow<I> {
    prefix: PositionalCardinality<I>,
    row: AlignmentPair<MainWordIndex, I>,
}

impl<I: Copy + From<usize> + PartialEq> ImportedPrefix<I> {
    fn admit(mut self, row: AlignmentPair<MainWordIndex, I>) -> Result<Self, FirstExplicitRow<I>> {
        let ordinal = self.0.len();
        let source = self.0.main_positions();
        let target = self.0.tier_items();
        if row.source_index.is_none() && row.target_index.is_none()
            || row
                .source_index
                .is_some_and(|value| source != ordinal || value != MainWordIndex::new(ordinal))
            || row
                .target_index
                .is_some_and(|value| target != ordinal || value != I::from(ordinal))
        {
            return Err(FirstExplicitRow {
                prefix: self.0,
                row,
            });
        }
        self.0.include(&row);
        Ok(self)
    }
}

impl<I: Copy> PositionalCardinality<I> {
    const fn empty() -> Self {
        Self {
            source: SourceCount(0, PhantomData),
            target: TargetCount(0, PhantomData),
        }
    }

    fn include(&mut self, pair: &AlignmentPair<MainWordIndex, I>) {
        self.source =
            SourceCount::new(self.main_positions() + usize::from(pair.source_index.is_some()));
        self.target =
            TargetCount::new(self.tier_items() + usize::from(pair.target_index.is_some()));
    }
}

/// The first irregular wire row consumes a proved prefix and turns it into
/// explicit evidence. Further rows stay explicit and update counts as they
/// arrive.
struct CorrespondenceVisitor<I>(PhantomData<fn() -> I>);

impl<'de, I: Deserialize<'de> + Copy + From<usize> + Into<usize> + PartialEq> Visitor<'de>
    for CorrespondenceVisitor<I>
{
    type Value = Correspondence<I>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a sequence of alignment pairs")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut sequence: A) -> Result<Self::Value, A::Error> {
        let mut prefix = ImportedPrefix(PositionalCardinality::empty());
        while let Some(row) = sequence.next_element()? {
            match prefix.admit(row) {
                Ok(continued) => prefix = continued,
                Err(FirstExplicitRow { prefix, row }) => {
                    let mut counts = prefix;
                    let mut pairs = Vec::with_capacity(prefix.len() + 1);
                    pairs.extend(Correspondence::ImportedPositional(prefix).pairs());
                    counts.include(&row);
                    pairs.push(row);
                    while let Some(row) = sequence.next_element()? {
                        counts.include(&row);
                        pairs.push(row);
                    }
                    return Ok(Correspondence::Explicit(Box::new(ObservedRows {
                        pairs,
                        counts,
                    })));
                }
            }
        }
        Ok(Correspondence::ImportedPositional(prefix.0))
    }
}

impl<'de, I: Deserialize<'de> + Copy + From<usize> + Into<usize> + PartialEq> Deserialize<'de>
    for Correspondence<I>
{
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_seq(CorrespondenceVisitor(PhantomData))
    }
}

mod sealed {
    pub trait Sealed {}
    impl Sealed for super::super::MorAlignment {}
    impl Sealed for super::super::SinAlignment {}
    impl<I: crate::PhonItemIndex> Sealed for super::super::PhonologyAlignment<I> {}
}
/// Model-owned directional correspondence in distinct main and target spaces.
///
/// Computed rows use their admitted shape. Imported lookup selects the first
/// supplied matching row, including an explicit unmatched side.
pub trait MainTierAlignment: TierAlignmentResult + sealed::Sealed {
    /// The dependent tier's own item-index domain.
    type Target: Copy + From<usize> + Into<usize> + PartialEq;
    /// Resolve the retained row for this target's identity.
    fn source_for_target(&self, target: Self::Target) -> Option<MainWordIndex>;
    /// Resolve the retained row for this main position's identity.
    fn target_for_source(&self, source: MainWordIndex) -> Option<Self::Target>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alignment::{ModAlignment, MorAlignment, PhoAlignment, SinAlignment};

    /// Guards: Canonical and explicit positional wire rows retain order, unmatched sides and distinct identity/ordinal queries across four main-tier domains. GRA populations retain repeated and absent supplied sides.
    /// Kind: wire
    /// Not a type: Private native construction carries computed shape. External JSON can supply
    ///   duplicate and reordered identities, so the first matching row can deliberately contain an
    ///   absent endpoint. GRA wire rows can repeat indices or contain absent sides, so retained
    ///   populations count populated rows. A canonical sequence may also have an unmatched tail on
    ///   either side. Those bytes determine lookup policy, counts and output.
    /// State: Pure serde values and local decoded owners. Native parsing and external resources
    ///   are unnecessary for this raw-wire contract.
    /// Concurrency: none.
    #[test]
    fn imported_rows_preserve_first_identity_and_ordinal_queries()
    -> Result<(), Box<dyn std::error::Error>> {
        fn check<A: MainTierAlignment + Serialize + serde::de::DeserializeOwned>(
            wire: &serde_json::Value,
        ) -> Result<(), Box<dyn std::error::Error>> {
            let alignment: A = serde_json::from_value(wire.clone())
                .map_err(|error| format!("explicit wire rows: {error:?}"))?;
            assert_eq!(alignment.pairs().len(), 4);
            assert_eq!(
                alignment.source_for_target(A::Target::from(1)),
                Some(MainWordIndex::new(2))
            );
            assert_eq!(
                alignment
                    .target_for_source(MainWordIndex::new(0))
                    .map(Into::into),
                None
            );
            assert_eq!(
                alignment
                    .target_for_source(MainWordIndex::new(2))
                    .map(Into::into),
                Some(1)
            );
            assert_eq!(serde_json::to_value(&alignment)?, *wire);

            for canonical in [
                serde_json::json!({"pairs": [
                    {"source_index":0,"target_index":0},
                    {"source_index":1,"target_index":null}
                ], "errors":[]}),
                serde_json::json!({"pairs": [
                    {"source_index":0,"target_index":0},
                    {"source_index":null,"target_index":1}
                ], "errors":[]}),
            ] {
                let admitted: A = serde_json::from_value(canonical.clone())?;
                assert_eq!(
                    admitted.source_for_target(A::Target::from(0)),
                    Some(MainWordIndex::new(0))
                );
                assert_eq!(
                    admitted
                        .target_for_source(MainWordIndex::new(0))
                        .map(Into::into),
                    Some(0)
                );
                assert_eq!(admitted.source_for_target(A::Target::from(1)), None);
                assert!(admitted.target_for_source(MainWordIndex::new(1)).is_none());
                assert_eq!(serde_json::to_value(admitted)?, canonical);
            }
            Ok(())
        }
        let wire = serde_json::json!({"pairs": [
            {"source_index":0,"target_index":null},
            {"source_index":2,"target_index":1},
            {"source_index":0,"target_index":2},
            {"source_index":null,"target_index":1}
        ], "errors":[]});
        check::<MorAlignment>(&wire)?;
        check::<PhoAlignment>(&wire)?;
        check::<ModAlignment>(&wire)?;
        check::<SinAlignment>(&wire)?;
        let gra_wire = serde_json::json!({"pairs":[
            {"mor_chunk_index":null,"gra_index":1},
            {"mor_chunk_index":2,"gra_index":1},
            {"mor_chunk_index":2,"gra_index":null},
            {"mor_chunk_index":null,"gra_index":null}
        ],"errors":[]});
        for (wire, expected) in [
            (gra_wire, (2, 2)),
            (serde_json::json!({"pairs":[],"errors":[]}), (0, 0)),
        ] {
            let gra: crate::alignment::GraAlignment = serde_json::from_value(wire.clone())?;
            for _ in 0..3 {
                let counts = gra.cardinality();
                assert_eq!((counts.mor_chunks(), counts.gra_relations()), expected);
            }
            assert_eq!(serde_json::to_value(gra)?, wire);
        }
        let phonology: PhoAlignment = serde_json::from_value(wire)?;
        assert_eq!(phonology.target_of(MainWordIndex::new(2)), None);
        assert_eq!(
            phonology.target_for_source(MainWordIndex::new(2)),
            Some(super::super::PhoItemIndex::new(1))
        );
        Ok(())
    }
}
