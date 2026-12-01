//! Computed positional rows retain cardinalities and completed head admission.

use super::types::GraAlignmentPair;
use crate::ParseError;
use crate::alignment::positional::{SourceCount, TargetCount};
use crate::alignment::{GraIndex, MorChunkIndex, SemanticWordIndex1};
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[path = "align.rs"]
mod compute;
pub(crate) use compute::MorChunkInventory;
pub use compute::align_mor_to_gra;

/// Result of aligning `%mor` chunks to `%gra` relations.
///
/// Rows preserve positional correspondence, including mismatch placeholders.
/// Computed rows retain cardinalities and head admission without a pair vector.
/// Imported rows retain their explicit order and values.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, talkbank_derive::SpanShift)]
pub struct GraAlignment {
    /// Alignment pairs (`mor_chunk_index`, `gra_relation_index`).
    /// Indices address the chunk sequence. An absent side records a mismatch.
    #[serde(
        rename = "pairs",
        serialize_with = "serialize_rows",
        deserialize_with = "deserialize_rows"
    )]
    #[schemars(with = "Vec<GraAlignmentPair>")]
    rows: GraRows,
    /// Diagnostics emitted while enforcing MOR/GRA alignment invariants.
    errors: Vec<ParseError>,
}

#[derive(Clone, Debug, talkbank_derive::SpanShift)]
enum GraRows {
    Computed(ComputedGraRows),
    Explicit(Box<ObservedGraRows>),
    Blocked,
}

#[derive(Clone, Debug, talkbank_derive::SpanShift)]
struct ComputedGraRows {
    #[span_shift(skip)]
    counts: GraCardinality,
    #[span_shift(skip)]
    heads: ProjectionHeads,
}

#[derive(Clone, Debug, talkbank_derive::SpanShift)]
struct ObservedGraRows {
    // Pair fields are domain indices and carry no source geometry.
    #[span_shift(skip)]
    pairs: Box<[GraAlignmentPair]>,
    #[span_shift(skip)]
    counts: GraCardinality,
}

#[derive(Clone, Copy, Debug)]
enum ProjectionHeads {
    WithinInventory,
    Outside(SemanticWordIndex1),
}

/// A matched relation prefix whose source and head membership was computed.
/// Only this module's actual alignment producer can issue its cardinality.
pub(super) struct GraPrefix {
    counts: GraCardinality,
}
impl GraPrefix {
    pub(super) fn len(&self) -> usize {
        self.counts.common()
    }
    pub(super) const fn mor_chunks(&self) -> usize {
        self.counts.mor_chunks()
    }
}

/// Projection can receive only a producer's admitted prefix or blocked state.
pub(super) enum DependencyRows {
    Computed(GraPrefix),
    Blocked,
}

/// A pairing can borrow only the native row states of an utterance's alignment.
pub(super) struct NativeGraRows<'a>(NativeGraKind<'a>);

enum NativeGraKind<'a> {
    Computed(&'a ComputedGraRows),
    Blocked,
}

impl NativeGraRows<'_> {
    pub(super) const fn cardinality(&self) -> Option<GraCardinality> {
        match self.0 {
            NativeGraKind::Computed(rows) => Some(rows.counts),
            NativeGraKind::Blocked => None,
        }
    }

    pub(super) fn source_index(&self, index: GraIndex) -> Option<MorChunkIndex> {
        (index.as_usize() < self.cardinality()?.common())
            .then_some(MorChunkIndex::new(index.as_usize()))
    }

    pub(super) fn relation_index(&self, index: MorChunkIndex) -> Option<GraIndex> {
        (index.as_usize() < self.cardinality()?.common()).then_some(GraIndex::new(index.as_usize()))
    }

    pub(super) const fn dependency_rows(
        &self,
    ) -> Result<DependencyRows, super::pairing::GraDependencyError> {
        let NativeGraKind::Computed(rows) = self.0 else {
            return Ok(DependencyRows::Blocked);
        };
        match rows.heads {
            ProjectionHeads::WithinInventory => Ok(DependencyRows::Computed(GraPrefix {
                counts: rows.counts,
            })),
            ProjectionHeads::Outside(head) => {
                Err(super::pairing::GraDependencyError::InvalidHeadIndex {
                    head: head.as_usize(),
                    chunk_index: head.to_chunk_index().as_usize(),
                })
            }
        }
    }
}

impl GraAlignment {
    /// A refused relationship has no fabricated rows or native membership proof.
    pub(crate) fn blocked(error: ParseError) -> Self {
        Self {
            rows: GraRows::Blocked,
            errors: vec![error],
        }
    }

    /// Stream domain-indexed rows without materializing computed correspondence.
    pub fn pairs(&self) -> impl ExactSizeIterator<Item = GraAlignmentPair> + '_ {
        self.rows.pairs()
    }

    /// Read producer or once-observed wire populations in constant time.
    #[must_use]
    pub fn cardinality(&self) -> GraCardinality {
        match &self.rows {
            GraRows::Computed(rows) => rows.counts,
            GraRows::Explicit(rows) => rows.counts,
            GraRows::Blocked => GraCardinality {
                mor_chunks: SourceCount::new(0),
                gra_relations: TargetCount::new(0),
            },
        }
    }

    /// Findings owned by this complete producer or decoded wire value.
    #[must_use]
    pub fn errors(&self) -> &[ParseError] {
        &self.errors
    }

    /// Whether the retained diagnostic batch is empty.
    #[must_use]
    pub const fn is_error_free(&self) -> bool {
        self.errors.is_empty()
    }

    pub(super) const fn native_rows(&self) -> Option<NativeGraRows<'_>> {
        match &self.rows {
            GraRows::Computed(rows) => Some(NativeGraRows(NativeGraKind::Computed(rows))),
            GraRows::Explicit(_) => None,
            GraRows::Blocked => Some(NativeGraRows(NativeGraKind::Blocked)),
        }
    }
}

impl PartialEq for GraAlignment {
    fn eq(&self, other: &Self) -> bool {
        self.pairs().eq(other.pairs()) && self.errors == other.errors
    }
}

impl crate::alignment::TierAlignmentResult for GraAlignment {
    type Pair = GraAlignmentPair;
    fn pairs(&self) -> impl ExactSizeIterator<Item = Self::Pair> + '_ {
        self.pairs()
    }
    fn errors(&self) -> &[ParseError] {
        self.errors()
    }
}

fn serialize_rows<S: Serializer>(rows: &GraRows, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(rows.pairs())
}
fn deserialize_rows<'de, D: Deserializer<'de>>(deserializer: D) -> Result<GraRows, D::Error> {
    let pairs = Box::<[GraAlignmentPair]>::deserialize(deserializer)?;
    let counts = GraCardinality::from_rows(&pairs);
    Ok(GraRows::Explicit(Box::new(ObservedGraRows {
        pairs,
        counts,
    })))
}

impl GraRows {
    fn pairs(&self) -> impl ExactSizeIterator<Item = GraAlignmentPair> + '_ {
        crate::alignment::row_cursor::RowCursor::new(self)
    }

    fn pair_at(&self, index: usize) -> Option<GraAlignmentPair> {
        match self {
            Self::Computed(rows) => {
                (index < rows.counts.mor_chunks().max(rows.counts.gra_relations())).then(|| {
                    GraAlignmentPair::from_raw(
                        (index < rows.counts.mor_chunks()).then_some(index),
                        (index < rows.counts.gra_relations()).then_some(index),
                    )
                })
            }
            Self::Explicit(rows) => rows.pairs.get(index).copied(),
            Self::Blocked => None,
        }
    }
}
impl crate::alignment::row_cursor::RowSource for GraRows {
    type Pair = GraAlignmentPair;
    fn row_count(&self) -> usize {
        match self {
            Self::Computed(rows) => rows.counts.mor_chunks().max(rows.counts.gra_relations()),
            Self::Explicit(rows) => rows.pairs.len(),
            Self::Blocked => 0,
        }
    }
    fn row_at(&self, ordinal: usize) -> Option<Self::Pair> {
        self.pair_at(ordinal)
    }
}

/// Actual populations carried by the computed relationship or observed in wire rows.
#[derive(Clone, Copy, Debug)]
pub struct GraCardinality {
    mor_chunks: SourceCount<GraIndex>,
    gra_relations: TargetCount<GraIndex>,
}
impl GraCardinality {
    fn observe(mor_chunks: SourceCount<GraIndex>, gra: &crate::GraTier) -> Self {
        Self {
            mor_chunks,
            gra_relations: TargetCount::new(gra.relation_count()),
        }
    }
    fn from_rows(pairs: &[GraAlignmentPair]) -> Self {
        let (mor, gra) = pairs.iter().fold((0, 0), |(mor, gra), pair| {
            (
                mor + usize::from(pair.mor_chunk_index.is_some()),
                gra + usize::from(pair.gra_index.is_some()),
            )
        });
        Self {
            mor_chunks: SourceCount::new(mor),
            gra_relations: TargetCount::new(gra),
        }
    }
    fn common(self) -> usize {
        self.mor_chunks().min(self.gra_relations())
    }

    /// Number of populated source chunks.
    #[must_use]
    pub const fn mor_chunks(&self) -> usize {
        self.mor_chunks.get()
    }
    /// Number of populated target relations.
    #[must_use]
    pub const fn gra_relations(&self) -> usize {
        self.gra_relations.get()
    }
}
