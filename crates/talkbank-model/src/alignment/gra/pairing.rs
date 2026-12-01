//! One borrowed utterance admits MOR/GRA relationships and consumes endpoint resolution.

use super::GraAlignment;
use super::rows::{DependencyRows, GraPrefix, NativeGraRows};
use crate::alignment::{GraHeadRef, GraIndex};
use crate::model::{
    GraTier, GrammaticalRelationType, MorChunk, MorChunkPosition, MorTier, Utterance,
};

/// A missing prerequisite never constructs a tier pairing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum GraPairingUnavailable {
    /// No morphology tier exists.
    #[error("missing %mor tier")]
    Mor,
    /// No grammar tier exists.
    #[error("missing %gra tier")]
    Gra,
    /// This utterance has no attached alignment presentation.
    #[error("alignment metadata missing")]
    Alignments,
    /// Its alignment computation has no MOR/GRA relationship.
    #[error("MOR/GRA alignment missing")]
    Relationship,
}

/// Actual tiers and attached computation borrowed from one unchanged utterance.
pub struct GraPairing<'a> {
    mor: &'a MorTier,
    gra: &'a GraTier,
    alignment: &'a GraAlignment,
    rows: NativeGraRows<'a>,
}

impl Utterance {
    /// Borrow one owner for all MOR/GRA prerequisites and the attached native
    /// rows. Dependency-tree validity is a separate admission.
    ///
    /// # Errors
    /// The required tier or its attached computation is unavailable.
    pub fn gra_pairing(&self) -> Result<GraPairing<'_>, GraPairingUnavailable> {
        let mor = self.mor_tier().ok_or(GraPairingUnavailable::Mor)?;
        let gra = self.gra_tier().ok_or(GraPairingUnavailable::Gra)?;
        let alignment = self
            .alignments()
            .ok_or(GraPairingUnavailable::Alignments)?
            .gra
            .as_ref()
            .ok_or(GraPairingUnavailable::Relationship)?;
        let rows = alignment
            .native_rows()
            .ok_or(GraPairingUnavailable::Relationship)?;
        Ok(GraPairing {
            mor,
            gra,
            alignment,
            rows,
        })
    }
}

/// A chunk membership issued only by this dependency projection.
#[derive(Clone, Copy, Debug)]
pub struct GraNodeId(usize);
impl std::fmt::Display for GraNodeId {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        (self.0 + 1).fmt(out)
    }
}

/// Authored ROOT and an admitted chunk are distinct dependency targets.
#[derive(Clone, Copy, Debug)]
pub enum GraDependencyTarget {
    /// Authored root head zero.
    Root,
    /// A source-owned morphology node.
    Chunk(GraNodeId),
}
impl std::fmt::Display for GraDependencyTarget {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Root => 0.fmt(out),
            Self::Chunk(node) => node.fmt(out),
        }
    }
}

/// Resolved endpoints and the actual authored relation label.
pub struct GraDependency<'a> {
    source: GraNodeId,
    target: GraDependencyTarget,
    relation: &'a GrammaticalRelationType,
}
impl GraDependency<'_> {
    /// Source with membership in the producing node inventory.
    #[must_use]
    pub const fn source(&self) -> GraNodeId {
        self.source
    }
    /// ROOT or a member of the same node inventory.
    #[must_use]
    pub const fn target(&self) -> GraDependencyTarget {
        self.target
    }
    /// Original relation label.
    #[must_use]
    pub const fn relation(&self) -> &GrammaticalRelationType {
        self.relation
    }
}

/// Complete endpoint admission retaining the chunks used for that admission.
pub struct GraDependencies<'a> {
    chunks: Vec<MorChunk<'a>>,
    edges: Vec<GraDependency<'a>>,
}
impl<'a> GraDependencies<'a> {
    /// Original morphology chunks with their admitted identities.
    pub fn nodes(&self) -> impl Iterator<Item = (GraNodeId, MorChunk<'a>)> {
        self.chunks
            .iter()
            .enumerate()
            .map(|(index, chunk)| (GraNodeId(index), *chunk))
    }
    /// Edges whose endpoints have already passed admission.
    #[must_use]
    pub fn edges(&self) -> &[GraDependency<'a>] {
        &self.edges
    }
}

/// A blocked relationship or refused authored head prevents dependency rendering.
#[derive(Debug, thiserror::Error)]
pub enum GraDependencyError {
    /// A blocked alignment has no row for a retained relation.
    #[error("No alignment pair found for %gra relation at index {rel_index}")]
    MissingAlignmentPair {
        /// The relation position.
        rel_index: usize,
    },
    /// An authored head addresses no actual morphology chunk.
    #[error("Invalid %gra head index {head}: no chunk at position {chunk_index}")]
    InvalidHeadIndex {
        /// The authored one-based head.
        head: usize,
        /// Its corresponding chunk position.
        chunk_index: usize,
    },
}

impl<'a> GraPairing<'a> {
    /// The actual grammar tier retained by this owner.
    #[must_use]
    pub const fn gra(&self) -> &'a GraTier {
        self.gra
    }

    /// The result presentation attached to these exact tiers.
    #[must_use]
    pub const fn alignment(&self) -> &'a GraAlignment {
        self.alignment
    }

    /// Select an actual source and its canonical item host without a chunk buffer.
    #[must_use]
    pub fn source_of(&self, index: GraIndex) -> Option<MorChunkPosition<'a>> {
        let source = self.rows.source_index(index)?;
        self.mor.chunk_positions().nth(source.as_usize())
    }

    /// Read the relation bound to the first chunk of an actual morphology host.
    #[must_use]
    pub fn relation_for_host(
        &self,
        host: crate::alignment::MorItemIndex,
    ) -> Option<&'a crate::model::GrammaticalRelation> {
        let source = self
            .mor
            .semantic_index_of_item_start(host)?
            .to_chunk_index();
        let index = self.rows.relation_index(source)?;
        self.gra.relations().get(index.as_usize())
    }

    /// Resolve every dependency endpoint once and retain the chunk inventory.
    ///
    /// # Errors
    /// A retained relation has blocked alignment or a matched head names a
    /// chunk outside the inventory.
    pub fn into_dependencies(self) -> Result<GraDependencies<'a>, GraDependencyError> {
        match self.rows.dependency_rows()? {
            DependencyRows::Computed(prefix) => Ok(self.computed_dependencies(&prefix)),
            DependencyRows::Blocked => {
                Err(GraDependencyError::MissingAlignmentPair { rel_index: 0 })
            }
        }
    }

    fn computed_dependencies(&self, prefix: &GraPrefix) -> GraDependencies<'a> {
        let chunks = chunk_inventory(self.mor, Some(prefix.mor_chunks()));
        let edges = self
            .gra
            .relations()
            .iter()
            .take(prefix.len())
            .enumerate()
            .map(|(index, relation)| {
                let target = match relation.head() {
                    GraHeadRef::Root => GraDependencyTarget::Root,
                    GraHeadRef::Word(head) => {
                        GraDependencyTarget::Chunk(GraNodeId(head.to_chunk_index().as_usize()))
                    }
                };
                GraDependency {
                    source: GraNodeId(index),
                    target,
                    relation: relation.relation(),
                }
            })
            .collect();
        GraDependencies { chunks, edges }
    }
}

/// One canonical chunk inventory bound to the pairing that selected its rows.
pub struct GraTable<'a> {
    pairing: GraPairing<'a>,
    chunks: Vec<MorChunk<'a>>,
}
/// Actual borrowed display payloads for one alignment row.
pub struct GraTableRow<'a> {
    source: Option<MorChunk<'a>>,
    relation: Option<&'a crate::model::GrammaticalRelation>,
}
impl<'a> GraTableRow<'a> {
    /// The selected morphology chunk, or an unavailable source side.
    #[must_use]
    pub const fn source(&self) -> Option<MorChunk<'a>> {
        self.source
    }
    /// The selected authored relation, or an unavailable target side.
    #[must_use]
    pub const fn relation(&self) -> Option<&'a crate::model::GrammaticalRelation> {
        self.relation
    }
}
impl<'a> GraPairing<'a> {
    /// Materialize the canonical chunk sequence once for all presentation rows.
    #[must_use]
    pub fn into_table(self) -> GraTable<'a> {
        let capacity = self.rows.cardinality().map(|counts| counts.mor_chunks());
        let chunks = chunk_inventory(self.mor, capacity);
        GraTable {
            pairing: self,
            chunks,
        }
    }
}
impl<'a> GraTable<'a> {
    /// Borrow the payloads selected by the attached relationship's actual rows.
    pub fn rows(&self) -> impl Iterator<Item = GraTableRow<'a>> + '_ {
        self.pairing.alignment.pairs().map(|pair| GraTableRow {
            source: pair
                .mor_chunk_index
                .and_then(|index| self.chunks.get(index.as_usize()).copied()),
            relation: pair
                .gra_index
                .and_then(|index| self.pairing.gra.relations().get(index.as_usize())),
        })
    }
    /// Findings retained by the same result as the presented rows.
    #[must_use]
    pub fn errors(&self) -> &[crate::ParseError] {
        self.pairing.alignment.errors()
    }
}

/// A producer-issued capacity reuses its completed count without another MOR walk.
/// A blocked relationship has no completed count and grows from its chunk iterator.
fn chunk_inventory(mor: &MorTier, capacity: Option<usize>) -> Vec<MorChunk<'_>> {
    let mut chunks = match capacity {
        Some(count) => Vec::with_capacity(count),
        None => Vec::new(),
    };
    chunks.extend(mor.chunks());
    chunks
}
